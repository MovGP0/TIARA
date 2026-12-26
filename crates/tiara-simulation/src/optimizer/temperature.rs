//! Find a nominal resistor value that meets a voltage goal at a local
//! design temperature using the editable SPICE compiler's TC1/TEMP model.
use super::{Found, Goal, Netlist};
use crate::editable_netlist::{Program, compile};
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Debug, Clone, Copy)]
pub struct Settings {
    pub celsius: f64,
    pub ppm: f64,
    pub lower: f64,
    pub upper: f64,
}

impl Settings {
    /// # Errors
    /// Refuses unphysical temperatures and invalid component ranges.
    pub fn validate(self) -> Result<(), String> {
        if !self.celsius.is_finite() || self.celsius <= -273.15 {
            return Err("The resistor temperature must be above absolute zero.".into());
        }
        let factor = (self.ppm * 1e-6).mul_add(self.celsius - 27.0, 1.0);
        if self.ppm == 0.0 || !factor.is_finite() || factor <= 0.0 {
            return Err(
                "Enter a nonzero TC1 that gives positive resistance at the design temperature."
                    .into(),
            );
        }
        if !(self.lower > 0.0 && self.upper > self.lower && (self.upper * factor).is_finite()) {
            return Err("Use positive, increasing finite resistance bounds.".into());
        }
        Ok(())
    }
}

/// Search at most 64 bisections. Only the chosen resistor receives a
/// local temperature override. All other components keep their models.
///
/// # Errors
/// Names cancellation, non-resistor controls, invalid cards, failed bias
/// points, unreachable goals and bounds that cannot satisfy the tolerance.
pub fn optimise(
    netlist: &Netlist,
    control: &str,
    goal: &Goal,
    settings: Settings,
    cancelled: &AtomicBool,
) -> Result<Found, String> {
    settings.validate()?;
    if !goal.value.is_finite() {
        return Err("Use a finite voltage goal.".into());
    }
    if !netlist.wanting.is_empty() {
        return Err(netlist.wanting.join("\n"));
    }
    let mut matching = netlist.lines.iter().enumerate().filter(|(_, line)| {
        line.split_whitespace()
            .next()
            .is_some_and(|name| name.eq_ignore_ascii_case(control))
    });
    let (index, card) = matching.next().ok_or("Missing resistor control.")?;
    let fields = card.split_whitespace().collect::<Vec<_>>();
    let [name, from, to, _] = fields.as_slice() else {
        return Err(format!("Use a plain resistor for control {control}."));
    };
    if !name.starts_with(['R', 'r']) || matching.next().is_some() {
        return Err(format!(
            "Select one uniquely named resistor instead of {control}."
        ));
    }
    let trial = |value: f64| -> Result<Found, String> {
        if cancelled.load(Ordering::Acquire) {
            return Err("Temperature optimization cancelled.".into());
        }
        let mut lines = netlist.lines.clone();
        lines[index] = format!(
            "{name} {from} {to} {value:e} TC1={:e} TEMP={:e}",
            settings.ppm * 1e-6,
            settings.celsius
        );
        let deck = format!("Temperature optimization\n{}\n.op\n.end", lines.join("\n"));
        let nodes = compile(&deck)
            .and_then(Program::dc_nodal_voltages)
            .map_err(|why| why.message)?;
        let reached = nodes
            .iter()
            .find(|row| row.node == goal.node)
            .map(|row| row.volts)
            .filter(|volts| volts.is_finite())
            .ok_or_else(|| format!("Could not solve V({}).", goal.node))?;
        Ok(Found { value, reached })
    };
    let mut low = trial(settings.lower)?;
    let mut high = trial(settings.upper)?;
    let accurate =
        |sample: &Found| (sample.reached - goal.value).abs() <= 1e-9 * goal.value.abs().max(1.0);
    if (low.reached - high.reached).abs()
        <= f64::EPSILON * low.reached.abs().max(high.reached.abs())
    {
        return Err("The control has no effect on the target voltage.".into());
    }
    if accurate(&low) {
        return Ok(low);
    }
    if accurate(&high) {
        return Ok(high);
    }
    if (low.reached < goal.value) == (high.reached < goal.value) {
        return Err(format!(
            "The voltage goal is outside the endpoint responses of {} V and {} V.",
            low.reached, high.reached
        ));
    }
    for _ in 0..64 {
        let mid = trial(low.value.midpoint(high.value))?;
        if accurate(&mid) {
            return Ok(mid);
        }
        if (mid.reached < goal.value) == (low.reached < goal.value) {
            low = mid;
        } else {
            high = mid;
        }
    }
    Err("Temperature optimization did not reach the voltage tolerance.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn temperature_optimizer_searches_nominal_resistance_and_checks_physical_bounds() {
        let deck = Netlist {
            lines: vec![
                "V1 in 0 10".into(),
                "R1 in out 1k".into(),
                "R2 out 0 1k".into(),
            ],
            ..Netlist::default()
        };
        let goal = Goal {
            node: "out".into(),
            value: 2.5,
        };
        let settings = Settings {
            lower: 1e3,
            upper: 4e3,
            ppm: 1e3,
            celsius: 127.0,
        };
        let cancel = AtomicBool::new(false);
        for celsius in [-23.0, 27.0, 127.0] {
            let answer = optimise(
                &deck,
                "R1",
                &goal,
                Settings {
                    celsius,
                    ..settings
                },
                &cancel,
            )
            .unwrap();
            let hot = 1000.0 * (10.0 / goal.value - 1.0);
            let factor = 0.001_f64.mul_add(celsius - 27.0, 1.0);
            assert!((answer.value - hot / factor).abs() < 1e-4);
            assert!((answer.reached - goal.value).abs() < 3e-9);
        }
        assert!(optimise(&deck, "V1", &goal, settings, &cancel).is_err());
        assert!(
            optimise(
                &deck,
                "R1",
                &goal,
                Settings {
                    upper: 1100.0,
                    ..settings
                },
                &cancel
            )
            .is_err()
        );
        assert!(
            Settings {
                celsius: -300.0,
                ..settings
            }
            .validate()
            .is_err()
        );
        assert!(
            Settings {
                ppm: -20000.0,
                ..settings
            }
            .validate()
            .is_err()
        );
        cancel.store(true, Ordering::Release);
        assert!(
            optimise(&deck, "R1", &goal, settings, &cancel)
                .unwrap_err()
                .contains("cancelled")
        );
    }
}
