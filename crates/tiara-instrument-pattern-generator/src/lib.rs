//! Digital module inspired by the [DG5072 with DG-POD-A](https://www.rigol.com/dam/global/downloads/brochures/en/user-manual/waveform-generators/DG5000_UserGuide_EN.pdf#page=177).
//!
//! Map up to 16 virtual lines to input nets. A clock can use any mapped
//! line. The host owns the output switch and omits the generator on stop.
//! Only the data and timing configuration persist.

use serde::{Deserialize, Serialize};
use tiara_simulation::digital_solver::timing::{PulseLevel, Transition, Waveforms, picoseconds};

const LIMIT: u32 = 1_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Data,
    Clock,
    Counter,
    Low,
    High,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lane {
    pub enabled: bool,
    pub kind: Kind,
    /// Chronological values in the alphabet 0, 1, X and Z.
    pub bits: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Settings {
    pub clock_hz: f64,
    pub length: u32,
    /// Zero repeats continuously until the observation ends.
    pub repeats: u16,
    pub lanes: [Lane; 16],
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            clock_hz: 1e6,
            length: 4,
            repeats: 1,
            lanes: std::array::from_fn(|i| Lane {
                enabled: i < 2,
                kind: Kind::Data,
                bits: match i {
                    0 => "0101",
                    1 => "0011",
                    _ => "0000",
                }
                .into(),
            }),
        }
    }
}

impl Lane {
    fn level(&self, index: usize, step: u32) -> PulseLevel {
        match self.kind {
            Kind::Low => PulseLevel::Low,
            Kind::High | Kind::Clock => PulseLevel::High,
            Kind::Counter => PulseLevel::from(step & (1 << index) != 0),
            Kind::Data => match self.bits.as_bytes()[step as usize] {
                b'0' => PulseLevel::Low,
                b'1' => PulseLevel::High,
                b'X' => PulseLevel::DontCare,
                _ => PulseLevel::HighImpedance,
            },
        }
    }
}

impl Settings {
    /// # Errors
    /// All data words must match the programmed length, even when disabled.
    pub fn validate(&self) -> Result<(), String> {
        if !(0.001..=50e6).contains(&self.clock_hz) || !(1..=4096).contains(&self.length) {
            return Err("Invalid pattern clock or length".into());
        }
        for (i, lane) in self.lanes.iter().enumerate() {
            if lane.bits.len() != self.length as usize
                || !lane
                    .bits
                    .bytes()
                    .all(|c| matches!(c, b'0' | b'1' | b'X' | b'Z'))
            {
                return Err(format!(
                    "D{i} needs exactly {} states from 0, 1, X or Z",
                    self.length
                ));
            }
        }
        Ok(())
    }

    /// Drive active lanes from time zero. After the last complete repetition,
    /// release the outputs to high impedance. Round absolute edge times once
    /// to avoid phase drift when the period spans a fractional number of ticks.
    ///
    /// # Errors
    /// Rejects invalid controls, duplicate drivers, invalid end times and
    /// expansions exceeding one million cycles or one million transitions.
    pub fn waveforms(
        &self,
        nets: [Option<u32>; 16],
        end_seconds: f64,
    ) -> Result<Waveforms, String> {
        self.validate()?;
        let end = picoseconds(end_seconds)?;
        let mut lines = Waveforms::new();
        let mut remaining = LIMIT;
        let periods = if self.repeats == 0 {
            u32::MAX
        } else {
            self.length * u32::from(self.repeats)
        };
        for (index, (&net, lane)) in nets.iter().zip(&self.lanes).enumerate() {
            let Some(net) = net.filter(|_| lane.enabled) else {
                continue;
            };
            let mut edges = Vec::<Transition>::new();
            let mut append = |at_ps, level| -> Result<(), String> {
                if at_ps <= end && edges.last().is_none_or(|last| last.level != level) {
                    remaining = remaining.checked_sub(1).ok_or("Too many pattern edges")?;
                    edges.push(Transition { at_ps, level });
                }
                Ok(())
            };
            for step in 0..=periods {
                let seconds = f64::from(step) / self.clock_hz;
                if seconds > end_seconds + 0.5e-12 {
                    break;
                }
                let at = picoseconds(seconds)?;
                if step == periods {
                    append(at, PulseLevel::HighImpedance)?;
                    break;
                }
                if step >= LIMIT {
                    return Err("Too many pattern cycles".into());
                }
                append(at, lane.level(index, step % self.length))?;
                if lane.kind == Kind::Clock {
                    let falling = (f64::from(step) + 0.5) / self.clock_hz;
                    if falling <= end_seconds + 0.5e-12 {
                        append(picoseconds(falling)?, PulseLevel::Low)?;
                    }
                }
            }
            if lines.insert(net, edges).is_some() {
                return Err(format!("Multiple pattern outputs drive N{net}"));
            }
        }
        Ok(lines)
    }
}

#[cfg(test)]
mod tests;
