//! DG1000Z User's Guide pp. 2-59 to 2-64. Integrate the programmed
//! frequency analytically so phase is independent of solver sampling.
use crate::{
    Channel, Mode, Run, Trigger,
    timing::{interval_index, reached},
    waveform::whole_points,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SweepKind {
    #[default]
    Linear,
    Log,
    Step,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct Sweep {
    pub kind: SweepKind,
    pub points: u16,
    pub start_hold_seconds: f64,
    pub stop_hold_seconds: f64,
    pub return_seconds: f64,
    pub marker_hz: Option<f64>,
    pub trigger: Trigger,
    pub falling: bool,
}

impl Default for Sweep {
    fn default() -> Self {
        Self {
            kind: SweepKind::Linear,
            points: 2,
            start_hold_seconds: 0.,
            stop_hold_seconds: 0.,
            return_seconds: 0.,
            marker_hz: None,
            trigger: Trigger::Internal,
            falling: false,
        }
    }
}

pub struct Scan {
    pub hz: f64,
    pub cycles: f64,
    pub origin: Option<f64>,
}

fn log_ratio(start: f64, stop: f64) -> f64 {
    if stop < start * 0.5 {
        (stop / start).ln()
    } else {
        ((stop - start) / start).ln_1p()
    }
}

impl Channel {
    pub(crate) fn validate_sweep(&self) -> Result<(), &'static str> {
        let s = self.sweep;
        if !(2..=1024).contains(&s.points)
            || [s.start_hold_seconds, s.stop_hold_seconds, s.return_seconds]
                .iter()
                .any(|t| !(0.0..=500.).contains(t))
        {
            return Err("Use 2 to 1024 sweep points and holds and return from 0 to 500 s");
        }
        let start = self.frequency_hz;
        let stop = self.stop_hz;
        if let Some(hz) = s.marker_hz
            && (!(1e-6..=25e6).contains(&hz)
                || self.mode == Mode::Sweep && !(start.min(stop)..=start.max(stop)).contains(&hz))
        {
            return Err("Set a marker between the start and stop frequencies");
        }
        Ok(())
    }

    pub(crate) fn sweep_period(&self) -> f64 {
        self.sweep.start_hold_seconds
            + self.sweep_seconds
            + self.sweep.stop_hold_seconds
            + self.sweep.return_seconds
    }

    pub(crate) fn marker_seconds(&self) -> f64 {
        let start = self.frequency_hz;
        let stop = self.stop_hz;
        let mark = self.sweep.marker_hz.unwrap_or_else(|| start.midpoint(stop));
        let position = if (stop - start).abs() == 0. {
            0.5
        } else if self.sweep.kind == SweepKind::Log {
            log_ratio(start, mark) / log_ratio(start, stop)
        } else {
            (mark - start) / (stop - start)
        };
        let fraction = if self.sweep.kind == SweepKind::Step {
            let count = f64::from(self.sweep.points);
            // At a tie, mark the later of the two neighboring dwells.
            whole_points(position.mul_add(count - 1., 0.5)) / count
        } else {
            position
        };
        fraction.mul_add(self.sweep_seconds, self.sweep.start_hold_seconds)
    }

    /// Frequency and the integral in cycles, excluding any holds.
    fn forward(&self, elapsed: f64, origin: f64) -> (f64, f64) {
        let t = (elapsed - origin).max(0.);
        let first = self.frequency_hz;
        let last = self.stop_hz;
        let fraction = t / self.sweep_seconds;
        match self.sweep.kind {
            SweepKind::Log => {
                let rate = log_ratio(first, last) / self.sweep_seconds;
                if rate == 0. {
                    return (first, first * t);
                }
                let growth = t * rate;
                (first * growth.exp(), first * growth.exp_m1() / rate)
            }
            SweepKind::Linear => {
                let hz = (last - first).mul_add(fraction, first);
                (hz, t * first.midpoint(hz))
            }
            SweepKind::Step => {
                let count = f64::from(self.sweep.points);
                let dwell = self.sweep_seconds / count;
                let i = interval_index(elapsed, origin, dwell).min(count - 1.);
                let spacing = (last - first) / (count - 1.);
                let hz = if i >= count - 1. {
                    last
                } else {
                    i.mul_add(spacing, first)
                };
                let prior = i * dwell;
                // Sum complete dwell intervals as an arithmetic progression.
                let mean = (0.5 * (i - 1.)).mul_add(spacing, first);
                (
                    hz,
                    prior.mul_add(mean, (elapsed - i.mul_add(dwell, origin)).max(0.) * hz),
                )
            }
        }
    }

    fn forward_cycles(&self) -> f64 {
        let first = self.frequency_hz;
        let last = self.stop_hz;
        let mean = if self.sweep.kind == SweepKind::Log && (last - first).abs() > 0. {
            (last - first) / log_ratio(first, last)
        } else {
            first.midpoint(last)
        };
        mean * self.sweep_seconds
    }

    fn period_cycles(&self) -> f64 {
        let s = self.sweep;
        let start = self.frequency_hz;
        let stop = self.stop_hz;
        let forward = start.mul_add(s.start_hold_seconds, self.forward_cycles());
        let held = stop.mul_add(s.stop_hold_seconds, forward);
        start.midpoint(stop).mul_add(s.return_seconds, held)
    }

    fn within_period(&self, t: f64, origin: f64) -> (f64, f64) {
        let s = self.sweep;
        let start = self.frequency_hz;
        let stop = self.stop_hz;
        let scan = origin + s.start_hold_seconds;
        if !reached(t, scan) {
            return (start, start * (t - origin).max(0.));
        }
        let end = scan + self.sweep_seconds;
        if !reached(t, end) {
            let (hz, cycles) = self.forward(t, scan);
            return (hz, start.mul_add(s.start_hold_seconds, cycles));
        }
        let forward = start.mul_add(s.start_hold_seconds, self.forward_cycles());
        let back = end + s.stop_hold_seconds;
        if !reached(t, back) || s.return_seconds == 0. {
            return (stop, stop.mul_add(t - end, forward));
        }
        // The guide specifies the return duration without a separate shape.
        // Use a continuous linear glide back to the start.
        let held = stop.mul_add(s.stop_hold_seconds, forward);
        let returning = (t - back).max(0.);
        let hz = (start - stop).mul_add(returning / s.return_seconds, stop);
        (hz, stop.midpoint(hz).mul_add(returning, held))
    }

    pub(crate) fn scan(&self, elapsed: f64, run: Run) -> Scan {
        let period = self.sweep_period();
        if !run.started(self) {
            return Scan {
                hz: self.frequency_hz,
                cycles: elapsed * self.frequency_hz,
                origin: None,
            };
        }
        if self.sweep.trigger != Trigger::Internal && reached(elapsed, period) {
            return Scan {
                hz: self.frequency_hz,
                cycles: (elapsed - period).mul_add(self.frequency_hz, self.period_cycles()),
                origin: None,
            };
        }
        let repeats = interval_index(elapsed, 0., period);
        let origin = repeats * period;
        let (hz, part) = self.within_period(elapsed, origin);
        let cycles = if repeats == 0. {
            part
        } else {
            repeats.mul_add(self.period_cycles(), part)
        };
        Scan {
            hz,
            cycles,
            origin: Some(origin),
        }
    }
}
