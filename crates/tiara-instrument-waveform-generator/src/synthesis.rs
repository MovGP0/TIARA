//! DG1000Z User's Guide pp. 2-30–2-34 and 5-1. The simulated noise
//! source holds a bounded uniform sample rather than modeling analog filters.
use serde::{Deserialize, Serialize};
use std::f64::consts::TAU;

/// Two samples per cycle at the nominal 25 MHz noise bandwidth.
pub const NOISE_RATE_HZ: f64 = 50e6;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Selection {
    Even,
    Odd,
    All,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Harmonic {
    pub enabled: bool,
    pub amplitude_vpp: f64,
    pub phase_degrees: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Harmonics {
    pub selection: Selection,
    /// Orders 2 through 8. The fundamental always uses the channel controls.
    pub orders: [Harmonic; 7],
}

impl Default for Harmonics {
    fn default() -> Self {
        Self {
            selection: Selection::Even,
            orders: std::array::from_fn(|i| Harmonic {
                enabled: i == 0,
                amplitude_vpp: 0.1,
                phase_degrees: 0.,
            }),
        }
    }
}

impl Harmonics {
    pub(crate) fn active(&self) -> impl Iterator<Item = (f64, Harmonic)> {
        (2_u8..=8).zip(self.orders).filter_map(|(order, harmonic)| {
            let selected = match self.selection {
                Selection::Even => order % 2 == 0,
                Selection::Odd => order % 2 == 1,
                Selection::All => true,
                Selection::Custom => harmonic.enabled,
            };
            (selected && harmonic.amplitude_vpp > 0.).then_some((f64::from(order), harmonic))
        })
    }

    pub(crate) fn validate(&self, frequency: Option<f64>) -> Result<(), &'static str> {
        if self.orders.iter().any(|h| {
            !(0.0..=20.).contains(&h.amplitude_vpp) || !(-360.0..=360.).contains(&h.phase_degrees)
        }) {
            return Err("Use 0–20 Vpp and −360° to 360° for each harmonic");
        }
        if let Some(hz) = frequency
            && self.active().any(|(order, _)| order * hz > 25e6)
        {
            return Err("An active harmonic exceeds the 25 MHz output limit");
        }
        Ok(())
    }

    /// The start phase shifts the entire signal. Each harmonic's own phase
    /// is an additional offset from that time-shifted fundamental.
    pub(crate) fn signal(&self, phase: f64, fundamental_hz: f64, gain: f64) -> f64 {
        self.active()
            .map(|(order, harmonic)| {
                let limit = if fundamental_hz * order > 10e6 {
                    5.
                } else {
                    10.
                };
                let peak = (harmonic.amplitude_vpp * gain / 2.).min(limit);
                let radians = (order * TAU).mul_add(phase, harmonic.phase_degrees.to_radians());
                peak * radians.sin()
            })
            .sum()
    }
}

// SplitMix64's mixing function, indexed by sample. A solver retry or a
// random-access preview must never consume the next sample in the stream.
pub const fn noise(seed: u32, index: u64) -> f64 {
    let n = index
        .wrapping_mul(0x9e37_79b9_7f4a_7c15)
        .wrapping_add(seed as u64);
    let z = (n ^ (n >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    let z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    let sample = ((z ^ (z >> 31)) >> 32) as u32;
    sample as f64 / (u32::MAX as f64 / 2.) - 1.
}
