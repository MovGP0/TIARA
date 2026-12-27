//! Non-loading reciprocal counter on a dedicated differential probe.
//!
//! The DG1000Z guide, pp. 2-70–2-73 and 5-5, gives the controls, gate
//! presets, sensitivity endpoints and suppression bandwidth. The simulator
//! uses interpolated input crossings and the acquisition clock exclusively.
//! No generator setting or output clock supplies an expected frequency.
mod gate;
mod types;

use crate::LAST_TICK;
use gate::Gate;
use std::collections::VecDeque;
use std::f64::consts::TAU;
pub use types::*;

const PRESETS: [u64; 6] = [
    1_310_000_000,
    10_480_000_000,
    166_700_000_000,
    1_342_000_000_000,
    10_730_000_000_000,
    100_000_000_000_000,
];

#[derive(Debug, Clone, Default)]
struct Statistics {
    count: u64,
    mean: f64,
    sum_squares: f64,
    min: f64,
    max: f64,
    history: VecDeque<f64>,
}

// Even one result per millisecond at LAST_TICK fits exactly in binary64.
#[allow(clippy::cast_precision_loss)]
impl Statistics {
    fn record(&mut self, value: f64) {
        if self.count == 0 {
            self.min = value;
            self.max = value;
        }
        self.min = self.min.min(value);
        self.max = self.max.max(value);
        self.count += 1;
        let delta = value - self.mean;
        self.mean += delta / self.count as f64;
        self.sum_squares = delta.mul_add(value - self.mean, self.sum_squares);
        if self.history.len() == 128 {
            self.history.pop_front();
        }
        self.history.push_back(value);
    }

    fn panel(&self) -> Option<CounterStatistics> {
        (self.count != 0).then(|| CounterStatistics {
            count: self.count,
            min: self.min,
            max: self.max,
            mean: self.mean,
            deviation: (self.sum_squares.max(0.) / self.count as f64).sqrt(),
            history: self.history.iter().copied().collect(),
        })
    }
}

/// One live measurement session. Feed accepted samples in circuit time
/// order. Solver retries and samples received while stopped do no work.
#[derive(Debug, Clone)]
pub struct Counter {
    settings: CounterSettings,
    connected: bool,
    state: CounterState,
    gate_ps: u64,
    start: Option<u64>,
    last: Option<(u64, f64)>,
    gate: Gate,
    reading: Option<CounterReading>,
    at_ps: Option<u64>,
    statistics: Statistics,
}

impl Default for Counter {
    fn default() -> Self {
        Self {
            settings: CounterSettings::default(),
            connected: false,
            state: CounterState::Off,
            gate_ps: PRESETS[0],
            start: None,
            last: None,
            gate: Gate::default(),
            reading: None,
            at_ps: None,
            statistics: Statistics::default(),
        }
    }
}

impl Counter {
    /// Applying unchanged preferences leaves a partly acquired gate intact.
    ///
    /// # Errors
    /// Invalid trigger or gate settings leave all observations untouched.
    pub fn configure(&mut self, settings: CounterSettings) -> Result<(), String> {
        settings.validate()?;
        let old = self.settings;
        self.settings = settings;
        if settings.input_changed(old) {
            self.reset_measurements();
        } else if settings.measure != old.measure || settings.statistics != old.statistics {
            self.statistics = Statistics::default();
        }
        Ok(())
    }

    /// A wiring change disarms the counter and discards results from old leads.
    pub fn connect(&mut self, connected: bool) {
        if self.connected != connected {
            self.connected = connected;
            self.state = CounterState::Off;
            self.reset_measurements();
        }
    }

    fn discard_gate(&mut self) {
        self.start = None;
        self.last = None;
        self.gate.reset();
    }

    fn reset_measurements(&mut self) {
        self.discard_gate();
        self.gate_ps = self.settings.initial_gate();
        self.at_ps = None;
        self.reading = None;
        self.statistics = Statistics::default();
    }

    /// Run measures continuously. Single completes the current gate then
    /// stops. Stop holds the last observation, and Off resets the session.
    ///
    /// # Errors
    /// Run and Single require a connected probe. Clear requires statistics.
    pub fn control(&mut self, action: CounterControl) -> Result<(), String> {
        match action {
            CounterControl::Run | CounterControl::Single => {
                if !self.connected {
                    return Err("Connect the counter input before starting".into());
                }
                self.state = if action == CounterControl::Run {
                    CounterState::Run
                } else {
                    CounterState::Single
                };
            }
            CounterControl::Stop => {
                self.discard_gate();
                self.state = CounterState::Stop;
            }
            CounterControl::Off => {
                self.reset_measurements();
                self.state = CounterState::Off;
            }
            CounterControl::Clear => {
                if !self.settings.statistics {
                    return Err("Enable counter statistics before clearing".into());
                }
                self.statistics = Statistics::default();
            }
        }
        Ok(())
    }

    #[must_use]
    pub const fn enabled(&self) -> bool {
        !matches!(self.state, CounterState::Off)
    }

    #[must_use]
    pub const fn active(&self) -> bool {
        self.connected && matches!(self.state, CounterState::Run | CounterState::Single)
    }

    #[must_use]
    pub const fn gate_ps(&self) -> u64 {
        self.gate_ps
    }

    #[must_use]
    pub fn panel(&self) -> CounterPanel {
        CounterPanel {
            state: self.state,
            connected: self.connected,
            gate_seconds: seconds(self.gate_ps),
            reading: self.reading,
            at_ps: self.at_ps,
            statistics: self.statistics.panel(),
        }
    }

    /// Use the shortest preset covering four complete periods. A gate
    /// with too few crossings tries the next longer preset on the next run.
    fn adjust_gate(&mut self) {
        if self.settings.gate_seconds.is_none() {
            self.gate_ps = PRESETS
                .into_iter()
                .find(|&ps| {
                    self.reading.map_or(ps > self.gate_ps, |value| {
                        seconds(ps) >= 4. * value.period_seconds
                    })
                })
                .unwrap_or(PRESETS[5]);
        }
    }

    fn finish(&mut self, end: u64, reading: Option<CounterReading>) {
        self.reading = reading;
        self.at_ps = Some(end);
        if self.settings.statistics
            && let Some(value) = self.reading
        {
            self.statistics.record(value.value(self.settings.measure));
        }
        self.adjust_gate();
        self.gate.reset();
        if self.state == CounterState::Single {
            self.state = CounterState::Stop;
            self.discard_gate();
        }
    }

    fn boundary(&mut self, start: u64, prior: u64, previous: f64, at_ps: u64, filtered: f64) {
        // Only an automatic single shot can extend the current gate. Each
        // extension chooses a strictly longer preset, keeping this loop bounded.
        loop {
            let end = start + self.gate_ps;
            if at_ps < end {
                return;
            }
            let sparse = at_ps - end >= self.gate_ps;
            let fraction = seconds(end - prior) / seconds(at_ps - prior);
            let crossing = fraction.mul_add(filtered - previous, previous);
            let reading = if sparse {
                None
            } else {
                self.gate.sample(self.gate_ps, crossing, self.settings);
                self.gate.reading(self.settings)
            };
            if self.state == CounterState::Single
                && self.settings.gate_seconds.is_none()
                && reading.is_none()
                && self.gate_ps < PRESETS[5]
            {
                self.gate_ps = PRESETS
                    .into_iter()
                    .find(|&ps| ps > self.gate_ps)
                    .unwrap_or(PRESETS[5]);
                continue;
            }
            self.finish(end, reading);
            if !self.active() {
                return;
            }
            // A sparse acquisition can skip entire gates, especially when
            // automatic sizing just reduced the interval. Discard gaps in O(1).
            let skipped = (at_ps - end) / self.gate_ps;
            let boundary = end + skipped * self.gate_ps;
            self.start = Some(boundary);
            if skipped > 0 {
                self.at_ps = Some(boundary);
                self.reading = None;
            } else if !sparse {
                self.gate.sample(0, crossing, self.settings);
            }
            return;
        }
    }

    /// Observe one differential voltage without adding any circuit element.
    /// Split straddling sample intervals at integer gate deadlines so
    /// non-divisible sample spacing cannot shift subsequent measurements.
    pub fn sample(&mut self, at_ps: u64, volts: f64) {
        if !self.active() || at_ps > LAST_TICK || self.last.is_some_and(|(last, _)| at_ps <= last) {
            return;
        }
        if !volts.is_finite() {
            self.discard_gate();
            self.reading = None;
            self.at_ps = None;
            return;
        }
        let start = *self.start.get_or_insert(at_ps);
        let Some((prior, previous)) = self.last else {
            self.gate.sample(0, volts, self.settings);
            self.last = Some((at_ps, volts));
            return;
        };
        let dt = seconds(at_ps - prior);
        let filtered = if self.settings.hf_suppression {
            let alpha = -(-TAU * 250_000. * dt).exp_m1();
            alpha.mul_add(volts - previous, previous)
        } else {
            volts
        };
        self.boundary(start, prior, previous, at_ps, filtered);
        if !self.active() {
            return;
        }
        let local = at_ps - self.start.unwrap_or(at_ps);
        if local > 0 || self.gate.empty() {
            self.gate.sample(local, filtered, self.settings);
        }
        self.last = Some((at_ps, filtered));
    }
}

#[allow(clippy::cast_precision_loss)]
fn seconds(ps: u64) -> f64 {
    ps as f64 / 1e12
}
