use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::Settings;

const BYTES: u32 = 262_144;

/// Sparse 16-bit words addressed by word index. Byte zero holds D0–D7.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Memory {
    #[serde(deserialize_with = "read_words")]
    pub words: BTreeMap<u32, u16>,
    pub offset: u32,
    pub count: u32,
}

// Internally tagged IPC actions buffer JSON keys as strings. Parse addresses
// explicitly so direct preference loads and action payloads agree.
fn read_words<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<BTreeMap<u32, u16>, D::Error> {
    let words = BTreeMap::<String, u16>::deserialize(deserializer)?;
    words
        .into_iter()
        .map(|(key, value)| {
            let address = key.parse::<u32>().map_err(serde::de::Error::custom)?;
            if address.to_string() != key {
                return Err(serde::de::Error::custom("Invalid pattern word address"));
            }
            Ok((address, value))
        })
        .collect()
}

impl Default for Memory {
    fn default() -> Self {
        Self {
            words: BTreeMap::new(),
            offset: 0,
            count: 2,
        }
    }
}

impl Memory {
    fn validate(&self, maximum: u32) -> Result<(), String> {
        if self
            .words
            .keys()
            .next_back()
            .is_some_and(|&index| index >= BYTES / 2)
        {
            return Err("Word address must be in 0–131071".into());
        }
        if self.offset >= BYTES || self.count == 0 || self.count > BYTES - self.offset {
            return Err("Choose a nonempty range within 262144 bytes of pattern memory".into());
        }
        if self.count > maximum {
            return Err(format!("This output accepts at most {maximum} bytes"));
        }
        Ok(())
    }

    pub(super) fn byte(&self, index: u32) -> u8 {
        if index >= self.count {
            return 0; // Padding for the last SPI frame or parallel word.
        }
        let address = self.offset + index;
        self.word(address / 2).to_le_bytes()[(address % 2) as usize]
    }

    pub(super) fn word(&self, index: u32) -> u16 {
        self.words.get(&index).copied().unwrap_or_default()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Parity {
    None,
    Odd,
    Even,
    Fixed0,
    Fixed1,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum Protocol {
    #[default]
    Lanes,
    Rs232 {
        tx: u8,
        data_bits: u8,
        parity: Parity,
        stop_halves: u8,
    },
    Spi {
        clock: u8,
        data: u8,
        cs: u8,
        cpol: bool,
        cpha: bool,
        cs_high: bool,
        lsb_first: bool,
        frame_bytes: u8,
    },
    I2c {
        clock: u8,
        data: u8,
        address: Option<u8>,
        read: bool,
    },
    Parallel {
        clock: u8,
        phase: u16,
        msb_first: bool,
        mask: Option<u8>,
        tri_state: u16,
    },
}

fn distinct(lanes: &[u8]) -> Result<(), String> {
    if lanes
        .iter()
        .enumerate()
        .any(|(i, n)| *n >= 16 || lanes[..i].contains(n))
    {
        return Err("Choose distinct data lines from D0 through D15".into());
    }
    Ok(())
}

impl Protocol {
    pub(super) fn validate(self, hz: f64, memory: &Memory) -> Result<(), String> {
        let (min, max, bytes) = match self {
            Self::Lanes => (0.001, 50e6, BYTES),
            Self::Rs232 {
                tx,
                data_bits,
                stop_halves,
                ..
            } => {
                distinct(&[tx])?;
                if !(5..=8).contains(&data_bits) || !(2..=4).contains(&stop_halves) {
                    return Err("RS232 needs 5–8 data bits and 1, 1.5 or 2 stop bits".into());
                }
                (1., 60e6, 35_840)
            }
            Self::Spi {
                clock,
                data,
                cs,
                frame_bytes,
                ..
            } => {
                distinct(&[clock, data, cs])?;
                if !(1..=3).contains(&frame_bytes) || u32::from(frame_bytes) > memory.count {
                    return Err("SPI needs 1–3 bytes per frame within the output length".into());
                }
                (1., 60e6, 40_960)
            }
            Self::I2c {
                clock,
                data,
                address,
                read,
            } => {
                distinct(&[clock, data])?;
                if address.is_some_and(|a| a > 127) || (read && address.is_none()) {
                    return Err("Use a 7-bit I²C address for addressed reads or writes".into());
                }
                (1., 15e6, 10_240)
            }
            Self::Parallel {
                clock,
                phase,
                mask,
                tri_state,
                ..
            } => {
                if clock > 1 || !matches!(phase, 0 | 90 | 180 | 270) {
                    return Err("Select C0 or C1 and a quarter-cycle phase".into());
                }
                if mask.is_some_and(|lane| lane >= 16) || (mask.is_none() && tri_state != 0) {
                    return Err("Select a mask channel from D0 through D15".into());
                }
                (1., 100e6, 131_072)
            }
        };
        if !(min..=max).contains(&hz) {
            return Err(format!("Set a rate between {min} and {max} Hz"));
        }
        memory.validate(bytes)
    }

    pub(super) fn ticks(self, settings: &Settings) -> u32 {
        let count = settings.memory.count;
        match self {
            Self::Lanes => settings.length * 4,
            Self::Rs232 {
                data_bits,
                parity,
                stop_halves,
                ..
            } => {
                let bits = 1 + u32::from(data_bits) + u32::from(parity != Parity::None);
                4 + count * (4 * bits + u32::from(stop_halves) * 2)
            }
            Self::Spi { frame_bytes, .. } => {
                let n = u32::from(frame_bytes);
                count.div_ceil(n) * (n * 32 + 8)
            }
            Self::I2c { address, .. } => 8 + (count + u32::from(address.is_some())) * 36,
            Self::Parallel { .. } => count.div_ceil(2) * 4,
        }
    }
}

impl Settings {
    /// D0–D15 use indexes 0–15. C0 and C1 use 16 and 17.
    #[must_use]
    pub fn drives(&self, index: usize) -> bool {
        match self.protocol {
            Protocol::Rs232 { tx, .. } => index == usize::from(tx),
            Protocol::Spi {
                clock, data, cs, ..
            } => [clock, data, cs].map(usize::from).contains(&index),
            Protocol::I2c { clock, data, .. } => [clock, data].map(usize::from).contains(&index),
            Protocol::Parallel { clock, .. } if index >= 16 => index == 16 + usize::from(clock),
            _ => self.lanes.get(index).is_some_and(|lane| lane.enabled),
        }
    }
}
