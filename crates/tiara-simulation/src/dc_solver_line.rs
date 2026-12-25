//! Ideal and distortionless two-port lines share the accepted transient timeline.
//! A trial carries its own wave queues, so a failed iteration cannot send an echo.
use super::{Circuit, Error, Part, bound::Mode};
use spicesharp::{Element, LineHistory, Point, TransmissionLine};

#[derive(Debug, Clone, PartialEq)]
pub struct BoundLine {
    pub name: String,
    pub nodes: [String; 4],
    pub impedance: f64,
    pub delay: f64,
    // Preserve the distributed device for the bias solve and every wave
    // arrival. The scheduler only needs its delay and wave impedance.
    pub distributed: Option<spicesharp::Rlgc>,
}
impl BoundLine {
    pub(super) const fn pins(&self) -> &[String] {
        &self.nodes
    }
    fn model(&self) -> TransmissionLine<'_> {
        TransmissionLine {
            far: [&self.nodes[2], &self.nodes[3]],
            impedance: self.impedance,
            delay: self.delay,
        }
    }
    pub(crate) fn device(&self) -> (&str, &str, &str, Element<'_>) {
        (
            &self.name,
            &self.nodes[0],
            &self.nodes[1],
            self.distributed.map_or_else(
                || Element::Line(self.model()),
                |model| Element::DistributedLine([&self.nodes[2], &self.nodes[3]], model),
            ),
        )
    }
}

impl Circuit {
    pub(super) fn line_limit(&self, limit: Option<f64>) -> Option<f64> {
        self.lines
            .iter()
            .map(|line| line.delay)
            .chain(limit)
            .reduce(f64::min)
    }
    pub(super) fn line_start_jump(&self) -> bool {
        !self.lines.is_empty()
            && self.drives.iter().any(|(i, wave)| {
                let value = match self.parts[*i] {
                    Part::Voltage { volts, .. } => volts,
                    Part::Current { amps, .. } => amps,
                    _ => return false,
                };
                wave.at(0.).to_bits() != value.to_bits()
            })
    }
}
#[derive(Clone, Debug, Default)]
pub(super) struct Waves {
    time: f64,
    corner: bool,
    queues: Vec<LineHistory>,
}

fn coincident(a: f64, b: f64) -> bool {
    (a - b).abs() <= 8. * f64::EPSILON * a.abs().max(b.abs())
}
impl Waves {
    pub(super) fn new(circuit: &Circuit) -> Result<Self, Error> {
        let queues = circuit
            .lines
            .iter()
            .map(|l| LineHistory::new(l.delay, [0.; 2]))
            .collect::<Result<_, _>>()?;
        Ok(Self {
            queues,
            ..Self::default()
        })
    }
    pub(super) fn limit(&self, at: f64, mut bound: f64, mut jump: bool) -> (f64, bool) {
        for (next, edge) in self.queues.iter().filter_map(|q| q.next_event(at)) {
            if coincident(next, bound) {
                jump |= edge;
            } else if next < bound {
                bound = next;
                jump = edge;
            }
        }
        (bound, jump)
    }
    pub(super) fn hold_until(&mut self, time: f64) -> Result<(), Error> {
        for q in &mut self.queues {
            q.hold_until(time)?;
        }
        Ok(())
    }
    pub(super) fn prepare(&mut self, circuit: &Circuit, at: f64, next: f64) {
        if self.queues.is_empty() {
            return;
        }
        self.time = next;
        self.corner = circuit
            .drives
            .iter()
            .any(|(_, w)| w.next_breakpoint(at).is_some_and(|t| coincident(t, next)))
            || self
                .queues
                .iter()
                .any(|q| q.next_event(at).is_some_and(|(t, _)| coincident(t, next)));
    }
    pub(super) fn bind<'a>(
        &self,
        circuit: &Circuit,
        model: spicesharp::Circuit<'a>,
        mode: Mode,
    ) -> Result<spicesharp::Circuit<'a>, Error> {
        if self.queues.is_empty() || matches!(mode, Mode::Bias) {
            return Ok(model);
        }
        let inputs = circuit
            .lines
            .iter()
            .zip(&self.queues)
            .map(|(line, q)| {
                let waves = q.incoming(self.time, matches!(mode, Mode::Edge))?;
                Ok((line.name.as_str(), waves))
            })
            .collect::<Result<Vec<_>, spicesharp::Error>>()?;
        Ok(model.with_line_inputs(inputs)?)
    }
    pub(super) fn accept(
        &mut self,
        circuit: &Circuit,
        point: &Point<'_, f64>,
        mode: Mode,
    ) -> Result<(), Error> {
        for (line, q) in circuit.lines.iter().zip(&mut self.queues) {
            let waves =
                point.outgoing_waves(&line.name, [&line.nodes[0], &line.nodes[1]], line.model())?;
            if matches!(mode, Mode::Bias) {
                *q = LineHistory::new(line.delay, waves)?;
            }
            q.record(self.time, waves, self.corner || self.time == 0.)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dc_solver::{TransientRule, read_cards, transient_start, transient_step};
    use crate::spice_netlist::TransientInitialState;

    #[test]
    fn exact_round_trips_survive_hidden_steps() {
        let mut c = read_cards(&[
            "V1 in 0 DC 0.7 PULSE(0.7 1.7 1e-9 0 0 15e-9 40e-9)".into(),
            "R1 in a 25".into(),
            "R2 b 0 150".into(),
        ])
        .unwrap_or_else(|e| panic!("{e:?}"));
        c.lines.push(BoundLine {
            name: "T1".into(),
            nodes: ["a", "0", "b", "0"].map(String::from),
            impedance: 50.,
            delay: 1e-9,
            distributed: None,
        });
        for step in [0.3e-9, 1e-9, 10e-9] {
            let (mut h, _) = transient_start(
                &c,
                TransientInitialState::OperatingPoint,
                TransientRule::BackwardEuler,
            )
            .unwrap_or_else(|e| panic!("{e:?}"));
            let mut steps = 0;
            let mut at = 0.;
            for (ns, want) in [
                (0.8, 0.6),
                (1.9, 0.6),
                (2., 1.6),
                (3.8, 1.6),
                (4., 0.6 + 5. / 6.),
                (6.5, 0.6 + 31. / 36.),
            ] {
                let next = ns * 1e-9;
                let table = transient_step(&c, &mut h, at, next, Some(step), &mut steps)
                    .unwrap_or_else(|e| panic!("{ns} {e:?}"));
                let val = table.column("V(b)").unwrap_or_default()[0];
                assert!(
                    (val - want).abs() < 1e-11,
                    "{ns} ns {val} vs {want}, step {step}"
                );
                at = next;
            }
        }
    }
}
