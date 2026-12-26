//! Frequency mask events are evaluated once per half-overlapping FFT frame.
//! The masks have independent transition histories. Boundary contact counts
//! as inside, and a frame may fire either enabled mask.
use super::{Band, Row, spectrum::Plan};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Criterion {
    Inside,
    Outside,
    Enter,
    Leave,
    EnterLeave,
    LeaveEnter,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Mask {
    pub start_hz: f64,
    pub stop_hz: f64,
    pub upper: Option<[f64; 2]>,
    pub lower: Option<[f64; 2]>,
    pub criterion: Criterion,
}

impl Mask {
    pub(super) fn validate(&self, band: Band) -> Result<(), String> {
        let visible = band.first_hz..=band.last_hz;
        if !visible.contains(&self.start_hz)
            || !visible.contains(&self.stop_hz)
            || self.stop_hz < self.start_hz
            || (0..=band.fft_size / 2).all(|bin| !self.contains(f64::from(bin) * band.bin_hz))
        {
            return Err(
                "Choose mask limits containing an FFT bin inside the displayed band.".into(),
            );
        }
        if self.upper.is_none() && self.lower.is_none() {
            return Err("Enable at least one frequency mask.".into());
        }
        for [start, stop] in [self.upper, self.lower].into_iter().flatten() {
            if [start, stop].into_iter().any(|v| !v.is_finite() || v < 0.0)
                || (self.start_hz >= self.stop_hz && (start - stop).abs() > 0.0)
            {
                return Err(
                    "Use nonnegative RMS limits and one level at a single frequency.".into(),
                );
            }
        }
        if let (Some(upper), Some(lower)) = (self.upper, self.lower)
            && (lower[0] >= upper[0] || lower[1] >= upper[1])
        {
            return Err("The lower mask must stay below the upper mask.".into());
        }
        Ok(())
    }

    fn contains(&self, hz: f64) -> bool {
        (self.start_hz..=self.stop_hz).contains(&hz)
    }

    fn contact(&self, band: Band, row: &Row, levels: [f64; 2], upper: bool) -> bool {
        let first = (band.first_hz / band.bin_hz).round();
        (0_u32..).zip(&row.rms_volts).any(|(i, &v)| {
            let hz = (first + f64::from(i)) * band.bin_hz;
            if !self.contains(hz) {
                return false;
            }
            let width = self.stop_hz - self.start_hz;
            let position = if width > 0.0 {
                (hz - self.start_hz) / width
            } else {
                0.0
            };
            let limit = (levels[1] - levels[0]).mul_add(position, levels[0]);
            if upper { v >= limit } else { v <= limit }
        })
    }
}

#[derive(Debug, Clone, Default)]
struct Detector {
    previous: Option<bool>,
    current: Option<bool>,
}

impl Detector {
    fn accepts(&mut self, inside: bool, criterion: Criterion) -> bool {
        let enter = self.current == Some(false) && inside;
        let leave = self.current == Some(true) && !inside;
        let accepted = match criterion {
            Criterion::Inside => inside,
            Criterion::Outside => !inside,
            Criterion::Enter => enter,
            Criterion::Leave => leave,
            Criterion::EnterLeave => leave && self.previous == Some(false),
            Criterion::LeaveEnter => enter && self.previous == Some(true),
        };
        if self.current != Some(inside) {
            self.previous = self.current;
            self.current = Some(inside);
        }
        accepted
    }
}

#[derive(Debug, Clone, Default)]
pub struct Scanner {
    pending: Vec<f64>,
    upper: Detector,
    lower: Detector,
}

impl Scanner {
    pub fn scan(
        &mut self,
        plan: &Plan,
        mask: &Mask,
        first: u64,
        samples: &[f64],
    ) -> Result<Option<(u64, Vec<f64>)>, String> {
        let size = plan.band.fft_size as usize;
        let origin = first - self.pending.len() as u64 * plan.step;
        self.pending.extend_from_slice(samples);
        let mut offset = 0;
        while let Some(block) = self.pending.get(offset..offset + size) {
            let start_ps = origin + offset as u64 * plan.step;
            let row = plan.row(block, start_ps + (size / 2) as u64 * plan.step)?;
            let upper = mask.upper.is_some_and(|levels| {
                self.upper
                    .accepts(mask.contact(plan.band, &row, levels, true), mask.criterion)
            });
            let lower = mask.lower.is_some_and(|levels| {
                self.lower
                    .accepts(mask.contact(plan.band, &row, levels, false), mask.criterion)
            });
            if upper || lower {
                let samples = block.to_vec();
                *self = Self::default();
                return Ok(Some((start_ps, samples)));
            }
            offset += size / 2;
        }
        self.pending.drain(..offset);
        Ok(None)
    }
}
