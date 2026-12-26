//! Per-input display memory for settled load samples (DL3000 User Guide,
//! pp. 2-74–2-78). It never requests ticks or controls the recorder.
use super::{Load, Reading, Settings, State, program::Kind};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::sync::Arc;
use tiara_simulation::instrument::dc_time::{LAST_TICK, picoseconds};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Mode {
    Roll,
    Fast,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Quantity {
    Current,
    Voltage,
    Resistance,
    Power,
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct View {
    pub mode: Mode,
    pub seconds: f64,
    pub quantity: Quantity,
}

impl Default for View {
    fn default() -> Self {
        Self {
            mode: Mode::Roll,
            seconds: 8.,
            quantity: Quantity::Current,
        }
    }
}

fn continuous(settings: &Settings) -> bool {
    settings.dynamic && settings.program.kind == Kind::Continuous
}

impl View {
    fn validate(self, settings: &Settings) -> Result<(), String> {
        if continuous(settings) && matches!(self.quantity, Quantity::Resistance | Quantity::Power) {
            return Err("Continuous waveforms display current or voltage.".into());
        }
        match self.mode {
            Mode::Fast if !continuous(settings) => {
                Err("Fast display needs continuous dynamic CC.".into())
            }
            Mode::Fast
                if ![
                    0.0001, 0.0002, 0.0005, 0.001, 0.002, 0.005, 0.01, 0.02, 0.05, 0.1,
                ]
                .contains(&self.seconds) =>
            {
                Err("Choose a Fast time setting from 0.1 to 100 ms.".into())
            }
            Mode::Roll if !(8.0..=288_000.0).contains(&self.seconds) => {
                Err("Choose a Roll time from 8 seconds to 80 hours.".into())
            }
            _ => Ok(()),
        }
    }

    fn span(self) -> u64 {
        // All validated Roll and Fast windows fit the DC clock.
        picoseconds(self.seconds).unwrap_or(LAST_TICK)
    }
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum Control {
    Enabled(bool),
    Paused(bool),
    View(View),
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Sample {
    #[serde(serialize_with = "tiara_simulation::instrument::dc_time::serialize")]
    pub at_ps: u64,
    pub volts: f64,
    pub amperes: f64,
    /// Break the trace instead of interpolating over a pause or outage.
    pub gap: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Panel {
    pub enabled: bool,
    pub paused: bool,
    #[serde(flatten)]
    pub view: View,
    pub samples: Vec<Sample>,
}

#[derive(Debug, Clone, Default)]
pub(super) struct Waveform {
    // No allocation when disabled. Solver snapshots share frozen traces.
    history: Option<Arc<VecDeque<Sample>>>,
    view: View,
    paused: bool,
    gap: bool,
    tripped: bool,
}

impl Load {
    #[must_use]
    pub fn waveform(&self) -> Panel {
        self.waveform.panel()
    }

    /// # Errors
    /// The display must be on before pausing and the selected mode and
    /// quantity must be available for the current load configuration.
    pub fn display(&mut self, control: Control) -> Result<(), String> {
        self.waveform.control(control, &self.settings)
    }
}

impl Waveform {
    fn control(&mut self, control: Control, settings: &Settings) -> Result<(), String> {
        match control {
            Control::Enabled(true) => {
                self.history.get_or_insert_with(Arc::default);
            }
            Control::Enabled(false) => {
                *self = Self {
                    view: self.view,
                    ..Self::default()
                }
            }
            Control::Paused(paused) => {
                if self.history.is_none() {
                    return Err("Open the waveform display first.".into());
                }
                self.paused = paused;
            }
            Control::View(view) => {
                view.validate(settings)?;
                self.view = view;
            }
        }
        Ok(())
    }

    pub(super) fn reconfigure(&mut self, settings: &Settings) {
        if !continuous(settings) && self.view.mode == Mode::Fast {
            self.view.mode = Mode::Roll;
            self.view.seconds = 8.;
        }
        if continuous(settings)
            && matches!(self.view.quantity, Quantity::Resistance | Quantity::Power)
        {
            self.view.quantity = Quantity::Current;
        }
    }

    pub(super) fn observe(&mut self, tick: u64, reading: Reading) {
        let Some(history) = &mut self.history else {
            return;
        };
        if self.paused || matches!(reading.state, State::Off | State::Open | State::Waiting) {
            self.gap = true;
            return;
        }
        let tripped = reading.state == State::Tripped;
        if self.tripped && tripped {
            return;
        }
        if history.back().is_some_and(|s| s.at_ps == tick) {
            return;
        }
        let samples = Arc::make_mut(history);
        if samples.back().is_some_and(|s| s.at_ps > tick) {
            samples.clear();
        }
        let start = tick.saturating_sub(self.view.span());
        while samples.front().is_some_and(|s| s.at_ps < start) {
            samples.pop_front();
        }
        samples.push_back(Sample {
            at_ps: tick,
            volts: reading.volts,
            amperes: reading.amperes,
            gap: !samples.is_empty() && (self.gap || self.tripped),
        });
        self.tripped = tripped;
        self.gap = false;
        if samples.len() > LIMIT {
            compress(samples);
        }
    }

    fn panel(&self) -> Panel {
        let mut panel = Panel {
            enabled: self.history.is_some(),
            paused: self.paused,
            view: self.view,
            samples: Vec::new(),
        };
        if let Some(points) = &self.history
            && let Some(last) = points.back()
        {
            let start = last.at_ps.saturating_sub(self.view.span());
            panel
                .samples
                .extend(points.iter().skip_while(|s| s.at_ps < start).copied());
        }
        panel
    }
}

const LIMIT: usize = 1024;

/// Keep the first, last and both extremes of all four display quantities
/// per time bucket. Dense roll traces cannot erase an isolated spike. The
/// recent tail remains at full transient resolution until the next reduction.
fn compress(history: &mut VecDeque<Sample>) {
    let points = history.make_contiguous();
    let width = (points[points.len() - 1].at_ps - points[0].at_ps).div_ceil(64);
    let mut reduced = VecDeque::with_capacity(LIMIT);
    let mut gap = false;
    for bucket in points.chunk_by(|a, b| a.at_ps / width == b.at_ps / width) {
        let mut extremes = [(f64::INFINITY, 0, f64::NEG_INFINITY, 0); 4];
        for (i, p) in bucket.iter().enumerate() {
            let data = [p.volts, p.amperes, p.volts * p.amperes, p.volts / p.amperes];
            for (bounds, value) in extremes.iter_mut().zip(data) {
                if value.is_finite() {
                    if value < bounds.0 {
                        (bounds.0, bounds.1) = (value, i);
                    }
                    if value > bounds.2 {
                        (bounds.2, bounds.3) = (value, i);
                    }
                }
            }
        }
        for (i, p) in bucket.iter().enumerate() {
            gap |= p.gap;
            if i == 0 || i + 1 == bucket.len() || extremes.iter().any(|e| i == e.1 || i == e.3) {
                reduced.push_back(Sample { gap, ..*p });
                gap = false;
            }
        }
    }
    *history = reduced;
}

#[cfg(test)]
mod tests;
