//! Exact local line states and delayed waves share the accepted transient timeline.
//! A trial carries its own wave queues, so a failed iteration cannot send an echo.
use super::{
    Circuit, Error, Part, StoredEnergy, TransientHistory, TransientRule, VoltageForest, bound::Mode,
};
use tiara_spice::{Element, LineHistory, LumpedLine, Point, TransmissionLine};
#[path = "dc_solver_line/ports.rs"]
mod ports;

#[derive(Debug, Clone, PartialEq)]
pub struct BoundLine {
    name: String,
    nodes: [String; 4],
    model: LineModel,
    far_label: String,
    transform: Option<Box<ports::Ports>>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LineModel {
    Ideal { impedance: f64, delay: f64 },
    Distributed(tiara_spice::Rlgc),
}

impl BoundLine {
    pub(crate) fn new(name: String, nodes: [String; 4], model: LineModel) -> Self {
        // The extra constraint at a source jump has an internal name.
        let far_label = format!("{name}#far");
        Self {
            name,
            nodes,
            model,
            far_label,
            transform: None,
        }
    }
    fn wave(&self) -> Option<TransmissionLine<'_>> {
        let far = [&*self.nodes[2], &*self.nodes[3]];
        match self.model {
            LineModel::Ideal { impedance, delay } => Some(TransmissionLine {
                far,
                impedance,
                delay,
            }),
            LineModel::Distributed(model) => model.distortionless(far).map(|p| p.0),
        }
    }
    pub(super) fn ports(&self) -> [[&str; 2]; 2] {
        let [a, b, c, d] = self.nodes.each_ref().map(String::as_str);
        [[a, b], [c, d]]
    }

    pub(super) fn lumped(&self) -> Option<LumpedLine> {
        match self.model {
            LineModel::Ideal { .. } => None,
            LineModel::Distributed(model) => model.lumped(),
        }
    }
    pub(crate) fn supports_transient(&self) -> bool {
        self.lumped().is_some() || self.delay().is_some() || self.diffusive()
    }
    fn diffusive(&self) -> bool {
        matches!(self.model,LineModel::Distributed(m) if m.diffusion_time().is_some())
    }
    fn delay(&self) -> Option<f64> {
        self.wave()
            .map(|wave| wave.delay)
            .or_else(|| match self.model {
                LineModel::Distributed(model) => model.dispersive_delay(),
                LineModel::Ideal { .. } => None,
            })
    }
    pub(crate) fn device(&self) -> (&str, &str, &str, Element<'_>) {
        let far = [&*self.nodes[2], &*self.nodes[3]];
        let element = match self.model {
            LineModel::Ideal { impedance, delay } => Element::Line(TransmissionLine {
                far,
                impedance,
                delay,
            }),
            LineModel::Distributed(model) => Element::DistributedLine(far, model),
        };
        (&self.name, &self.nodes[0], &self.nodes[1], element)
    }
}

impl Circuit {
    // Allocate one slot per line after the four charge slots of each BJT.
    pub(super) const fn line_base(&self) -> usize {
        self.parts.len() + 2 * self.jfets.len() + 5 * self.mosfets.len() + 4 * self.bipolars.len()
    }
    pub(super) fn line_storage(&self, key: usize) -> Option<LumpedLine> {
        self.lines.get(key.checked_sub(self.line_base())?)?.lumped()
    }
    pub(super) fn load_lines<'a>(
        &'a self,
        history: &TransientHistory,
        mode: Mode,
        forest: &mut VoltageForest<'a>,
        devices: &mut Vec<(&'a str, &'a str, &'a str, Element<'a>)>,
        offsets: &mut Vec<(&'a str, f64)>,
    ) -> Result<(), Error> {
        for (i, line) in self.lines.iter().enumerate() {
            let key = self.line_base() + i;
            let name = line.name.as_str();
            let local = line.lumped();
            match mode {
                Mode::Step(step) => {
                    if let Some(scale) = local.and_then(LumpedLine::factor) {
                        // Both laws use scale * dx/dt, where x is the port
                        // current for series L and the voltage for shunt C.
                        let (_, carried) = step.capacitor(scale, step.held(history, key));
                        offsets.push((name, -carried));
                    }
                }
                Mode::Edge => {
                    let [[a, b], [c, d]] = line.ports();
                    let held = history.at(key).value;
                    match local {
                        Some(LumpedLine::Series { .. }) => {
                            devices.push((name, a, b, Element::Current(held)));
                            devices.push((&line.far_label, c, d, Element::Current(-held)));
                            continue;
                        }
                        Some(LumpedLine::Shunt { .. }) => {
                            for (label, p, n) in [(name, a, b), (line.far_label.as_str(), c, d)] {
                                if forest.add(p, n, held, name)? {
                                    devices.push((label, p, n, Element::Voltage(held)));
                                }
                            }
                            continue;
                        }
                        _ => {}
                    }
                }
                Mode::Bias => {}
            }
            line.load(devices);
        }
        Ok(())
    }

    pub(super) fn remember_lines(
        &self,
        history: &mut TransientHistory,
        mode: Mode,
        point: &Point<'_, f64>,
    ) -> Result<(), Error> {
        if matches!(mode, Mode::Edge) {
            return Ok(());
        }
        for (i, line) in self.lines.iter().enumerate() {
            let Some(local) = line.lumped() else { continue };
            let Some((value, conjugate)) =
                local.state(point, &line.name, line.nodes.each_ref().map(String::as_str))?
            else {
                continue;
            };
            let key = self.line_base() + i;
            if matches!(history.rule, TransientRule::Gear(_)) && matches!(mode, Mode::Step(_)) {
                history.gear.record_value(key, history.at(key).value);
            }
            history.held.insert(key, StoredEnergy { value, conjugate });
        }
        Ok(())
    }

    fn wave_lines(&self) -> impl Iterator<Item = (&BoundLine, TransmissionLine<'_>)> {
        self.lines
            .iter()
            .filter_map(|line| Some((line, line.wave()?)))
    }
    // With only memoryless loads and constant plateaus a real wavefront
    // changes the left/right values at the same instant. LineHistory
    // already detects these jumps. Propagating every unrelated corner to
    // every mode would schedule sums of delays even on silent conductors.
    fn wave_schedule(&self) -> WaveSchedule {
        use crate::independent_source::Waveform;
        if self.lines.iter().any(|line| line.transform.is_some())
            && self
                .lines
                .iter()
                .all(|line| matches!(line.model, LineModel::Ideal { .. }))
            && !self.has_nonlinear_models()
            && self.parts.iter().all(|part| {
                matches!(
                    part,
                    Part::Resistor { .. } | Part::Voltage { .. } | Part::Current { .. }
                )
            })
            && self.drives.iter().all(|(_, wave)| match wave {
                Waveform::TwoLevels { .. } => true,
                Waveform::Periodic(pulse) => pulse.steps_only(),
                _ => false,
            })
        {
            WaveSchedule::JumpsOnly
        } else {
            WaveSchedule::AllCorners
        }
    }
    pub(super) fn line_limit(&self, limit: Option<f64>) -> Option<f64> {
        self.lines
            .iter()
            .filter_map(BoundLine::delay)
            .chain(limit)
            .reduce(f64::min)
    }
    pub(super) fn line_start_jump(&self) -> Result<bool, Error> {
        if !self.lines.is_empty() {
            for (i, wave) in &self.drives {
                let value = match self.parts[*i] {
                    Part::Voltage { volts, .. } => volts,
                    Part::Current { amps, .. } => amps,
                    _ => continue,
                };
                if wave.checked_at(0., true)?.to_bits() != value.to_bits() {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }
}
#[derive(Clone, Copy, Debug, Default)]
enum Diffusion {
    #[default]
    Absent,
    Independent,
    CoupledStorage,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum WaveEvent {
    #[default]
    Smooth,
    Corner,
    Jump,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum WaveSchedule {
    #[default]
    AllCorners,
    JumpsOnly,
}

#[derive(Clone, Debug, Default)]
pub(super) struct Waves {
    time: f64,
    event: WaveEvent,
    schedule: WaveSchedule,
    local_storage: bool,
    diffusion: Diffusion,
    pub(super) singular: bool,
    pub(super) switch_crossing: bool,
    queues: Vec<LineHistory>,
    dispersion: Option<tiara_spice::DispersiveHistory>,
}

fn coincident(a: f64, b: f64) -> bool {
    (a - b).abs() <= 8. * f64::EPSILON * a.abs().max(b.abs())
}
impl Waves {
    pub(super) fn new(circuit: &Circuit) -> Result<Self, Error> {
        let queues = circuit
            .wave_lines()
            .map(|(_, wave)| LineHistory::new(wave.delay, [0.; 2]))
            .collect::<Result<_, _>>()?;
        let local_storage = circuit
            .lines
            .iter()
            .any(|line| line.lumped().and_then(LumpedLine::factor).is_some());
        Ok(Self {
            schedule: circuit.wave_schedule(),
            local_storage,
            diffusion: if !circuit.lines.iter().any(BoundLine::diffusive) {
                Diffusion::Absent
            } else if local_storage
                || circuit
                    .diode_models
                    .values()
                    .any(|(_, model)| model.stores_charge())
                || circuit
                    .parts
                    .iter()
                    .any(|part| matches!(part, Part::Capacitor { .. } | Part::Inductor { .. }))
            {
                Diffusion::CoupledStorage
            } else {
                Diffusion::Independent
            },
            queues,
            ..Self::default()
        })
    }
    pub(super) fn startup_limit(&self, step: f64) -> f64 {
        if matches!(self.diffusion, Diffusion::CoupledStorage)
            && let Some(h) = &self.dispersion
        {
            h.startup_limit(step)
        } else {
            step
        }
    }

    // Let StepSpan keep its compensated uniform grid outside startup.
    // During startup use the next real report or edge, not the artificial
    // step ceiling, as the endpoint to refine towards.
    pub(super) fn startup_boundary(&self, end: f64, maximum: Option<f64>) -> Result<f64, Error> {
        if let Some(step) = maximum
            && let Some(history) = &self.dispersion
            && self.startup_limit(step) < step
        {
            return Ok(history.startup_boundary(end, step)?.0);
        }
        Ok(end)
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
        if let Some(history) = &self.dispersion {
            let (stop, _, edge) = history.boundary(bound);
            jump = edge || (jump && stop >= bound);
            bound = stop;
        }
        (bound, jump)
    }
    // A report rounded just beyond a launch or arrival observes its right limit.
    // Keep the clock at the actual event. A one-ulp integration
    // step would magnify charge roundoff into a spurious current.
    pub(super) fn report_at_jump(&self, circuit: &Circuit, report: f64) -> bool {
        self.event == WaveEvent::Jump
            && !self.singular
            && self.time < report
            && report - self.time <= 4. * f64::EPSILON * report
            && self.dispersion.as_ref().is_some_and(|h| {
                let (stop, corner, _) = h.boundary(report);
                stop >= report && !corner
            })
            && !self
                .queues
                .iter()
                .any(|q| q.next_event(self.time).is_some_and(|(t, _)| t <= report))
            && !circuit
                .drives
                .iter()
                .any(|(_, w)| w.next_breakpoint(self.time).is_some_and(|t| t <= report))
    }

    // A report time and a flight time are computed independently. Look
    // only as far as the first rounded jump, never across another event.
    pub(super) fn report_arrival(&self, circuit: &Circuit, at: f64) -> Option<f64> {
        let h = self.dispersion.as_ref()?;
        if self.event != WaveEvent::Smooth || at <= 0. {
            return None;
        }
        let ceiling = 4.0_f64.mul_add(f64::EPSILON * at, at);
        let arrival = h.isolated_jump(ceiling - at)?;
        if arrival <= at
            || self
                .queues
                .iter()
                .any(|q| q.next_event(at).is_some_and(|(t, _)| t <= ceiling))
            || circuit
                .drives
                .iter()
                .any(|(_, w)| w.next_breakpoint(at).is_some_and(|t| t <= ceiling))
        {
            return None;
        }
        Some(arrival)
    }
    pub(super) fn hold_until(&mut self, time: f64) -> Result<(), Error> {
        if let Some(history) = &mut self.dispersion {
            history.hold_until(time)?;
        }
        for q in &mut self.queues {
            q.hold_until(time)?;
        }
        Ok(())
    }
    pub(super) fn prepare(&mut self, circuit: &Circuit, at: f64, next: f64) {
        if self.queues.is_empty() && !self.local_storage && self.dispersion.is_none() {
            return;
        }
        self.singular = false;
        self.time = next;
        // The flight limit already places a sample at a continuous arrival.
        // Reissuing it as a source event would restart every storage element.
        let boundary = self.dispersion.as_ref().map(|h| h.boundary(next));
        self.event = if boundary.is_some_and(|(_, _, jump)| jump)
            || circuit
                .drives
                .iter()
                .any(|(_, w)| w.next_jump(at).is_some_and(|t| t <= next))
        {
            WaveEvent::Jump
        } else if circuit
            .drives
            .iter()
            .any(|(_, w)| w.next_breakpoint(at).is_some_and(|t| coincident(t, next)))
            || self
                .queues
                .iter()
                .any(|q| q.next_event(at).is_some_and(|(t, _)| coincident(t, next)))
        {
            WaveEvent::Corner
        } else {
            WaveEvent::Smooth
        };
    }
    pub(super) const fn restart_derivatives(&self) -> bool {
        (self.local_storage || self.dispersion.is_some())
            && !matches!(self.event, WaveEvent::Smooth)
    }
    pub(super) fn initialize(
        &mut self,
        model: &tiara_spice::Circuit<'_>,
        point: &Point<'_, f64>,
    ) -> Result<(), Error> {
        self.dispersion = model.dispersive_history(Some(point))?;
        Ok(())
    }
    pub(super) fn bind<'a>(
        &mut self,
        circuit: &Circuit,
        model: tiara_spice::Circuit<'a>,
        mode: Mode,
    ) -> Result<tiara_spice::Circuit<'a>, Error> {
        if matches!(mode, Mode::Bias) {
            return Ok(model);
        }
        // With UIC the first solve holds the specified storage at time zero.
        if self.dispersion.is_none() && self.time == 0. && matches!(mode, Mode::Edge) {
            self.dispersion = model.dispersive_history(None)?;
        }
        let model = if let Some(h) = &self.dispersion {
            if let Mode::Step(step) = mode
                && let super::StepHistory::Gear(gear) = step.history
                && self.diffusive()
            {
                model.with_dispersive_gear_inputs(h, self.time, gear)?
            } else {
                model.with_dispersive_inputs(h, self.time)?
            }
        } else {
            model
        };
        self.incident(circuit, model, mode)
    }

    fn incident<'a>(
        &self,
        circuit: &Circuit,
        model: tiara_spice::Circuit<'a>,
        mode: Mode,
    ) -> Result<tiara_spice::Circuit<'a>, Error> {
        if self.queues.is_empty() {
            return Ok(model);
        }
        let inputs = circuit
            .wave_lines()
            .zip(&self.queues)
            .map(|((line, _), q)| {
                let waves = q.incoming(self.time, matches!(mode, Mode::Edge))?;
                Ok((line.name.as_str(), waves))
            })
            .collect::<Result<Vec<_>, tiara_spice::Error>>()?;
        Ok(model.with_line_inputs(inputs)?)
    }
    pub(super) const fn diffusive(&self) -> bool {
        !matches!(self.diffusion, Diffusion::Absent)
    }

    // Dynamic diodes have already been replaced with their held junction
    // and lead resistance. Switch memory is returned even at singular drives.
    // Transistors need separate state handling at a jump.
    pub(super) const fn can_launch(&self, circuit: &Circuit) -> bool {
        self.diffusive()
            && circuit.bipolars.is_empty()
            && circuit.mosfets.is_empty()
            && circuit.jfets.is_empty()
    }

    pub(super) fn launch<'a>(
        &mut self,
        circuit: &Circuit,
        mut model: tiara_spice::Circuit<'a>,
        switches: &mut Option<tiara_spice::SwitchStates>,
    ) -> Result<Option<Point<'a, f64>>, Error> {
        if let Some(previous) = switches.as_ref() {
            model.restore_switches(previous)?;
        }
        if self.dispersion.is_none() && self.time == 0. {
            self.dispersion = model.dispersive_history(None)?;
        }
        let model = self.incident(circuit, model, Mode::Edge)?;
        let h = self.dispersion.as_mut().ok_or(Error::DoesNotSettle)?;
        let response = h.launch_with_sample(model, &[])?;
        if self.queues.len() != response.waves.len() {
            return Err(Error::DoesNotSettle);
        }
        for (q, (_, waves)) in self.queues.iter_mut().zip(response.waves) {
            q.record(self.time, waves, true)?;
        }
        self.singular = response.point.is_none();
        if !circuit.switches.is_empty() {
            *switches = Some(response.switches);
        }
        Ok(response.point)
    }

    pub(super) fn accept(
        &mut self,
        circuit: &Circuit,
        point: &Point<'_, f64>,
        mode: Mode,
    ) -> Result<(), Error> {
        if !matches!(mode, Mode::Bias)
            && let Some(h) = &mut self.dispersion
        {
            h.accept(point, self.event != WaveEvent::Smooth)?;
        }
        for ((line, wave), q) in circuit.wave_lines().zip(&mut self.queues) {
            let waves = point.outgoing_waves(&line.name, [&line.nodes[0], &line.nodes[1]], wave)?;
            if matches!(mode, Mode::Bias) {
                *q = LineHistory::new(wave.delay, waves)?;
            }
            q.record(
                self.time,
                waves,
                self.schedule == WaveSchedule::AllCorners
                    && (self.event != WaveEvent::Smooth || self.time == 0.),
            )?;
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
        c.lines.push(BoundLine::new(
            "T1".into(),
            ["a", "0", "b", "0"].map(String::from),
            LineModel::Ideal {
                impedance: 50.,
                delay: 1e-9,
            },
        ));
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
