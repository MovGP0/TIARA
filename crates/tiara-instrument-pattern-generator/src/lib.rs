//! Digital module inspired by the [DG5072 with DG-POD-A](https://www.rigol.com/dam/global/downloads/brochures/en/user-manual/waveform-generators/DG5000_UserGuide_EN.pdf#page=177).
//!
//! Map 16 data lines and two parallel clocks to editable input nets.
//! The host owns the output switch and omits the generator on stop.
//! Only the data and timing configuration persist.

use serde::{Deserialize, Serialize};
use tiara_simulation::digital_solver::timing::PulseLevel;

mod pod;
mod program;
mod schedule;
mod waveform;
pub use pod::{Bank, Pod};
pub use program::{Memory, Parity, Protocol};
pub use schedule::{Schedule, Trigger};

const LIMIT: u32 = 1_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Data,
    Clock,
    Counter,
    Low,
    High,
    Alternating,
    Prbs8,
    Prbs16,
    Prbs32,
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
    #[serde(default)]
    pub memory: Memory,
    #[serde(default)]
    pub protocol: Protocol,
    #[serde(default)]
    pub schedule: Schedule,
    #[serde(default)]
    pub pod: Pod,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            clock_hz: 1e6,
            length: 4,
            repeats: 1,
            memory: Memory::default(),
            protocol: Protocol::Lanes,
            schedule: Schedule::default(),
            pod: Pod::default(),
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
    fn level(&self, index: usize, step: u32, state: &mut u32) -> PulseLevel {
        match self.kind {
            Kind::Low => PulseLevel::Low,
            Kind::High | Kind::Clock => PulseLevel::High,
            Kind::Counter => PulseLevel::from(step & (1 << index) != 0),
            Kind::Alternating => PulseLevel::from(step % 2 == 1),
            Kind::Prbs8 => shift(state, 8, 0x71),
            Kind::Prbs16 => shift(state, 16, 0x6801),
            Kind::Prbs32 => shift(state, 32, 0x0040_0007),
            Kind::Data => match self.bits.as_bytes()[step as usize] {
                b'0' => PulseLevel::Low,
                b'1' => PulseLevel::High,
                b'X' => PulseLevel::DontCare,
                _ => PulseLevel::HighImpedance,
            },
        }
    }
}

// Fibonacci sequence, low bit first. Restart from register value one at
// each pattern boundary. The instrument guide leaves these choices open.
fn shift(state: &mut u32, stages: u32, taps: u32) -> PulseLevel {
    let bit = *state & 1;
    let feedback = (*state & taps).count_ones() & 1;
    *state = (*state >> 1) | (feedback << (stages - 1));
    PulseLevel::from(bit != 0)
}

impl Settings {
    /// # Errors
    /// All data words must match the programmed length, even when disabled.
    pub fn validate(&self) -> Result<(), String> {
        self.protocol.validate(self.clock_hz, &self.memory)?;
        self.schedule.validate()?;
        self.pod.validate()?;
        if !(1..=4096).contains(&self.length) {
            return Err("Pattern length must be 1–4096 steps".into());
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
}

#[cfg(test)]
mod tests;
