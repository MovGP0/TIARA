use super::{Mode, ProgramState, Runtime, SLEW, Settings, State, picoseconds, ramp};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum End {
    Hold,
    Off,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Step {
    pub value: f64,
    pub dwell_seconds: f64,
    pub slew_amperes_per_second: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct List {
    pub steps: Vec<Step>,
    /// None means continuous cycling.
    pub cycles: Option<u32>,
    pub end: End,
}

impl List {
    pub(super) fn validate(&self, settings: &Settings) -> Result<(), String> {
        if !(2..=512).contains(&self.steps.len())
            || self.cycles.is_some_and(|n| !(1..=99_999).contains(&n))
        {
            return Err("Choose 2–512 steps and 1–99999 cycles or continuous.".into());
        }
        let mut previous = (self.cycles != Some(1)).then(|| self.steps[self.steps.len() - 1].value);
        for (i, step) in self.steps.iter().enumerate() {
            step.validate(settings, previous)
                .map_err(|why| format!("List step {}: {why}", i + 1))?;
            previous = Some(step.value);
        }
        Ok(())
    }

    fn period(&self) -> Result<u64, String> {
        // At most 512 * 3600 s in picoseconds fits u64. Never multiply
        // this period by the cycle count, which could exceed that range.
        self.steps
            .iter()
            .map(|s| picoseconds(s.dwell_seconds))
            .sum()
    }
}

impl Step {
    fn validate(self, settings: &Settings, previous: Option<f64>) -> Result<(), String> {
        settings.range.validate(settings.mode, self.value)?;
        if !(0.00005..=3600.).contains(&self.dwell_seconds) {
            return Err("Dwell must be between 50 µs and 3600 s.".into());
        }
        match (settings.mode, self.slew_amperes_per_second) {
            (Mode::Cc, Some(rate)) if SLEW.contains(&rate) => {
                if let Some(from) = previous
                    && picoseconds((self.value - from).abs() / rate)?
                        > picoseconds(self.dwell_seconds)?
                {
                    return Err("Increase dwell to accommodate current slew.".into());
                }
            }
            (Mode::Cc, _) => return Err("CC slew must be between 1000 and 2500000 A/s.".into()),
            (_, Some(_)) => return Err("Only CC steps have a slew rate.".into()),
            (_, None) => {}
        }
        Ok(())
    }
}

impl Runtime {
    pub(super) fn list_point(
        &mut self,
        list: &List,
        tick: u64,
        elapsed: u64,
    ) -> Result<bool, String> {
        let period = list.period()?;
        let completed = elapsed / period;
        let mut phase = elapsed % period;
        let final_value = list.steps[list.steps.len() - 1].value;
        if let Some(cycles) = list.cycles
            && completed >= u64::from(cycles)
        {
            self.origin = None;
            self.panel = ProgramState {
                state: State::Holding,
                step: Some(list.steps.len()),
                cycle: Some(u64::from(cycles)),
                level: None,
                value: Some(final_value),
            };
            return Ok(list.end == End::Hold);
        }

        // Step 1 is already applied when armed. At a cycle boundary its
        // incoming CC slew starts from the preceding cycle's final value.
        let mut from = if completed == 0 {
            list.steps[0].value
        } else {
            final_value
        };
        for (index, step) in list.steps.iter().enumerate() {
            let dwell = picoseconds(step.dwell_seconds)?;
            if phase < dwell {
                let mut next = dwell;
                let mut value = step.value;
                if let Some(rate) = step.slew_amperes_per_second {
                    let duration = picoseconds((value - from).abs() / rate)?;
                    if phase < duration {
                        value = ramp(from, value, phase, duration);
                        next = duration;
                    }
                }
                self.schedule(tick, next - phase)?;
                self.panel = ProgramState {
                    state: State::Running,
                    step: Some(index + 1),
                    cycle: Some(completed + 1),
                    level: None,
                    value: Some(value),
                };
                return Ok(true);
            }
            from = step.value;
            phase -= dwell;
        }
        Err("Missing load list step.".into())
    }
}
