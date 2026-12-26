//! DG1000Z User's Guide pp. 2-65 to 2-69. A periodic burst's delay
//! offsets the entire train. Its period is measured between burst starts.
use crate::{
    Channel, Mode, NOISE_RATE_HZ, Run, Shape, State, Trigger,
    timing::{interval_index, reached},
    waveform::fractional_cycle,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BurstKind {
    #[default]
    Finite,
    Infinite,
    Gated,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Idle {
    #[default]
    Center,
    First,
    Top,
    Bottom,
    Point,
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct Burst {
    pub kind: BurstKind,
    pub trigger: Trigger,
    pub falling: bool,
    pub delay_seconds: f64,
    pub idle: Idle,
    pub idle_point: u16,
}

impl Burst {
    pub(crate) fn timing_changed(self, old: Self) -> bool {
        self.kind != old.kind
            || self.trigger != old.trigger
            || self.falling != old.falling
            || self.delay_seconds.to_bits() != old.delay_seconds.to_bits()
    }
}

impl Channel {
    pub(crate) fn minimum_period(&self) -> f64 {
        f64::from(self.burst_cycles) / self.frequency_hz + 1e-6
    }

    pub(crate) fn validate_burst(&self) -> Result<(), &'static str> {
        let b = self.burst;
        if !(0.0..=100.0).contains(&b.delay_seconds) || b.idle_point >= 16_384 {
            return Err("Use a burst delay of 0 to 100 s and an idle point of 0 to 16383");
        }
        if self.mode != Mode::Burst {
            return Ok(());
        }
        match b.kind {
            BurstKind::Gated if b.trigger != Trigger::External || b.delay_seconds != 0. => {
                Err("Gated bursts require an external gate without delay")
            }
            BurstKind::Infinite if b.trigger == Trigger::Internal => {
                Err("Infinite bursts require manual or external triggering")
            }
            BurstKind::Finite if b.trigger == Trigger::Internal => {
                // The front panel limits new internal entries to 500,000.
                // Older TIARA profiles accepted up to 1,000,000 regardless
                // of trigger type. Keep those playable when the period fits.
                if !reached(self.burst_period_seconds, self.minimum_period()) {
                    return Err("Burst period must allow at least 1 µs after the last cycle");
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }

    pub(crate) fn burst_end(&self, run: Run) -> Option<f64> {
        match self.burst.kind {
            BurstKind::Finite => Some(f64::from(self.burst_cycles) / self.frequency_hz),
            BurstKind::Infinite => None,
            BurstKind::Gated => run.finish,
        }
    }

    /// The second value is the local time of the playing carrier.
    pub(crate) fn burst_at(&self, elapsed: f64, run: Run) -> (State, f64) {
        if !run.started(self) {
            return (State::Waiting, 0.);
        }
        let delay = self.burst.delay_seconds;
        if !reached(elapsed, delay) {
            return (State::Delay, 0.);
        }
        let start = if self.burst.trigger == Trigger::Internal {
            let period = self.burst_period_seconds;
            interval_index(elapsed, delay, period).mul_add(period, delay)
        } else {
            delay
        };
        if self
            .burst_end(run)
            .is_some_and(|duration| reached(elapsed, start + duration))
        {
            return (State::Waiting, 0.);
        }
        let state = if run.finish.is_some() {
            State::Finishing
        } else {
            State::Running
        };
        (state, (elapsed - start).max(0.))
    }

    pub(crate) fn idle_value(&self) -> f64 {
        match self.burst.idle {
            Idle::Center => 0.,
            Idle::Top => 1.,
            Idle::Bottom => -1.,
            selection => {
                let index = if selection == Idle::First {
                    0.
                } else {
                    f64::from(self.burst.idle_point)
                };
                let phase = fractional_cycle(self.phase_degrees / 360. + index / 16_384.);
                let elapsed = if self.shape == Shape::Noise {
                    index / NOISE_RATE_HZ
                } else {
                    phase / self.frequency_hz
                };
                self.carrier(elapsed, phase)
            }
        }
    }
}
