//! Triggered playback on the acquisition clock. Sampling never consumes an
//! event, so the solver may replay part of a run after rejecting a step.
use crate::{BurstKind, Channel, Generator, Mode, Shape, Track, waveform::whole_points};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Trigger {
    #[default]
    Internal,
    Manual,
    External,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum State {
    Off,
    Waiting,
    Delay,
    Running,
    Finishing,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Timing {
    pub state: State,
    pub external_high: bool,
    pub frequency_hz: Option<f64>,
    pub marker_high: bool,
    pub marker_seconds: Option<f64>,
}

#[derive(Debug, Clone, Copy)]
pub struct Run {
    pub external_high: bool,
    pub triggered: bool,
    /// Elapsed time of the last full cycle when a gate has closed.
    pub finish: Option<f64>,
}

impl Run {
    pub const RESET: Self = Self {
        external_high: false,
        triggered: false,
        finish: None,
    };

    /// Preview the result of a trigger with a gate held active.
    pub const PREVIEW: Self = Self {
        triggered: true,
        ..Self::RESET
    };

    pub const fn started(self, wave: &Channel) -> bool {
        self.triggered
            || match wave.mode {
                Mode::Burst if matches!(wave.burst.kind, BurstKind::Gated) => {
                    self.external_high != wave.burst.falling || self.finish.is_some()
                }
                Mode::Burst => matches!(wave.burst.trigger, Trigger::Internal),
                Mode::Sweep => matches!(wave.sweep.trigger, Trigger::Internal),
                _ => true,
            }
    }
}

impl Channel {
    const fn trigger_source(&self) -> Trigger {
        match self.mode {
            Mode::Sweep => self.sweep.trigger,
            Mode::Burst => self.burst.trigger,
            _ => Trigger::Internal,
        }
    }

    fn timing(&self, elapsed: f64, run: Run, enabled: bool) -> Timing {
        let marker_seconds = (self.mode == Mode::Sweep).then(|| self.marker_seconds());
        let mut status = Timing {
            state: State::Off,
            frequency_hz: None,
            external_high: run.external_high,
            marker_high: false,
            marker_seconds,
        };
        if !enabled {
            return status;
        }
        status.state = State::Running;
        status.frequency_hz = self.fundamental_hz();
        match self.mode {
            Mode::Sweep => {
                let scan = self.scan(elapsed, run);
                status.frequency_hz = Some(scan.hz);
                if let Some(origin) = scan.origin {
                    status.marker_high =
                        marker_seconds.is_some_and(|mark| !reached(elapsed, origin + mark));
                } else {
                    status.state = State::Waiting;
                }
            }
            Mode::Burst => {
                status.state = self.burst_at(elapsed, run).0;
                if matches!(status.state, State::Waiting | State::Delay) {
                    status.frequency_hz = None;
                }
            }
            _ => {}
        }
        status
    }
}

impl Generator {
    /// Output state and marker level at a sample on the current timeline.
    #[must_use]
    pub fn timing(&self, at_ps: u64) -> [Timing; 2] {
        std::array::from_fn(|i| self.channel_timing(i, at_ps))
    }

    #[allow(clippy::cast_precision_loss)]
    fn elapsed(&self, channel: usize, at_ps: u64) -> f64 {
        at_ps.saturating_sub(self.origins[channel]) as f64 / 1e12
    }

    fn channel_timing(&self, i: usize, at_ps: u64) -> Timing {
        self.settings.channels[i].timing(self.elapsed(i, at_ps), self.runs[i], self.enabled[i])
    }

    fn waiting(&self, i: usize, at_ps: u64) -> bool {
        self.settings.channels[i]
            .timing(self.elapsed(i, at_ps), self.runs[i], true)
            .state
            == State::Waiting
    }

    fn check_trigger(&self, channel: usize, at_ps: u64, source: Trigger) -> Result<(), String> {
        self.check_time(at_ps)?;
        let wave = self
            .settings
            .channels
            .get(channel)
            .ok_or("Unknown generator channel")?;
        if self.settings.track != Track::Off && channel != 0 {
            return Err("Use the CH1 trigger controls while tracking".into());
        }
        if !(self.enabled[channel] || self.settings.track != Track::Off && self.enabled[1]) {
            return Err("Turn on the generator output before triggering".into());
        }
        if wave.trigger_source() != source {
            return Err("Select the corresponding trigger source first".into());
        }
        Ok(())
    }

    /// Issue one manual trigger to an armed output.
    ///
    /// # Errors
    /// Refuses stale timestamps, invalid channels, disabled outputs, other
    /// trigger sources and overlapping runs.
    pub fn trigger(&mut self, channel: usize, at_ps: u64) -> Result<(), String> {
        self.check_trigger(channel, at_ps, Trigger::Manual)?;
        if !self.waiting(channel, at_ps) {
            return Err("Wait for the current sweep or burst to finish".into());
        }
        self.runs[channel].triggered = true;
        self.origins[channel] = at_ps;
        self.follow_run();
        self.last_change = at_ps;
        Ok(())
    }

    /// Change the simulated TTL line. Edges during a scan or triggered burst
    /// change the pin but are never queued. A gate is level-sensitive.
    ///
    /// # Errors
    /// Requires a valid timestamp and an enabled external-trigger channel.
    pub fn set_external(&mut self, channel: usize, high: bool, at_ps: u64) -> Result<(), String> {
        self.check_trigger(channel, at_ps, Trigger::External)?;
        let wave = &self.settings.channels[channel];
        if self.runs[channel].external_high != high {
            let waiting = self.waiting(channel, at_ps);
            let burst = wave.mode == Mode::Burst;
            let falling = if burst {
                wave.burst.falling
            } else {
                wave.sweep.falling
            };
            if burst && wave.burst.kind == BurstKind::Gated {
                if high != falling {
                    // Reopening during the final cycle keeps phase continuous.
                    if waiting {
                        self.origins[channel] = at_ps;
                    }
                    self.runs[channel].finish = None;
                } else if wave.shape != Shape::Noise {
                    let cycles = self.elapsed(channel, at_ps) * wave.frequency_hz;
                    let count = -whole_points(-cycles);
                    self.runs[channel].finish = Some(count / wave.frequency_hz);
                }
            } else if high != falling && waiting {
                self.origins[channel] = at_ps;
                self.runs[channel].triggered = true;
            }
            self.runs[channel].external_high = high;
            self.follow_run();
        }
        self.last_change = at_ps;
        Ok(())
    }
}

// Seconds rounded from ticks and sums of programmed times can differ by
// an ulp at a boundary. Avoid extending the old state by an extra tick.
pub fn reached(t: f64, boundary: f64) -> bool {
    t >= boundary || boundary - t <= (2. * f64::EPSILON * boundary.abs()).min(0.5e-12)
}

/// Test the nearest candidate in the original time coordinates. Dividing
/// the difference first loses significant digits after long holds.
pub fn interval_index(t: f64, origin: f64, period: f64) -> f64 {
    let nearest = ((t - origin) / period).round();
    if nearest <= 0. {
        0.
    } else if reached(t, nearest.mul_add(period, origin)) {
        nearest
    } else {
        nearest - 1.
    }
}
