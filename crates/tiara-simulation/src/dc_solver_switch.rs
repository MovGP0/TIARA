//! Editor switch bindings survive expansion and reordering of companion devices.
use super::{
    Circuit, Error, MAX_TRANSIENT_STEPS, Part, Table, TransientHistory, integrate,
    transient_step_limit,
};
use spicesharp::{Element, Switch, SwitchControl, SwitchModel};

#[derive(Clone, Debug, PartialEq)]
pub struct BoundSwitch {
    name: String,
    pins: Vec<String>,
    sensor: Option<(String, usize)>,
    model: SwitchModel,
    initially_on: bool,
}

impl BoundSwitch {
    pub(crate) fn new(
        words: &[String],
        sensor: Option<&(String, usize)>,
        model: SwitchModel,
        initially_on: bool,
    ) -> Self {
        Self {
            name: words[0].clone(),
            pins: words[1..].to_vec(),
            sensor: sensor.cloned(),
            model,
            initially_on,
        }
    }

    pub(super) fn matches(&self, name: &str) -> bool {
        self.name == name
    }
    pub(super) fn pins(&self) -> &[String] {
        &self.pins
    }

    pub(crate) fn device<'a>(
        &'a self,
        branch: Option<&'a str>,
    ) -> (&'a str, &'a str, &'a str, Element<'a>) {
        let control = if let Some((name, _)) = &self.sensor {
            SwitchControl::Current(branch.unwrap_or(name))
        } else {
            SwitchControl::Voltage(&self.pins[2], &self.pins[3])
        };
        (
            &self.name,
            &self.pins[0],
            &self.pins[1],
            Element::Switch(Switch {
                control,
                model: self.model,
                initially_on: self.initially_on,
            }),
        )
    }
}

impl Circuit {
    pub(super) fn load_switches<'a>(
        &'a self,
        parts: &[Part],
        labels: &'a [String],
        devices: &mut Vec<(&'a str, &'a str, &'a str, Element<'a>)>,
    ) -> Result<(), Error> {
        if self.switches.is_empty() {
            return Ok(());
        }
        // Voltage sources retain their relative order even when companion
        // expansion shifts the numeric labels. A held capacitor follows them.
        let sources: Vec<_> = parts
            .iter()
            .zip(labels)
            .filter_map(|(part, label)| {
                matches!(part, Part::Voltage { .. }).then_some(label.as_str())
            })
            .collect();
        for sw in &self.switches {
            let branch = if let Some((name, index)) = &sw.sensor {
                Some(*sources.get(*index).ok_or_else(|| {
                    Error::Unreadable(format!("Missing sensing voltage source {name}."))
                })?)
            } else {
                None
            };
            devices.push(sw.device(branch));
        }
        Ok(())
    }
}

/// A topology change is a discontinuity. Localize the first detected
/// crossing before integrating charge through the new resistance. Every
/// probe starts from the same accepted history, including hysteresis.
pub(super) fn advance(
    circuit: &Circuit,
    history: &mut TransientHistory,
    at: f64,
    end: f64,
    steps: &mut u32,
    cancelled: &impl Fn() -> bool,
) -> Result<(f64, Table), Error> {
    let mut trial = history.clone();
    let table = integrate(circuit, &mut trial, at, end)?;
    if trial.switches == history.switches {
        *history = trial;
        return Ok((end, table));
    }
    let mut reserve = || {
        if cancelled() {
            return Err(Error::Cancelled);
        }
        if *steps >= MAX_TRANSIENT_STEPS {
            return Err(transient_step_limit());
        }
        *steps += 1;
        Ok(())
    };
    let mut left = at;
    let mut right = end;
    let mut before = history.clone();
    // Bound the timing uncertainty to one part per million of the step.
    for _ in 0..20 {
        if right - left <= 64. * f64::EPSILON * end {
            break;
        }
        let mid = left.midpoint(right);
        reserve()?;
        trial.clone_from(history);
        integrate(circuit, &mut trial, at, mid)?;
        if trial.switches == history.switches {
            left = mid;
            before.clone_from(&trial);
        } else {
            right = mid;
        }
    }
    reserve()?;
    before.restart();
    // The bisected pre-switch solution is the left limit to within the
    // event tolerance. Send both sides of the jump through every line.
    before.waves.hold_until(right)?;
    let crossing = integrate(circuit, &mut before, left, right)?;
    before.restart();
    *history = before;
    Ok((right, crossing))
}
