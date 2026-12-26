use crate::{LIMIT, PulseLevel, Settings, waveform::Cycle};
use serde::{Deserialize, Serialize};
use tiara_simulation::digital_solver::timing::{Transition, Waveforms, picoseconds};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Trigger {
    Internal,
    Manual,
    External,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum Schedule {
    Auto { interval_seconds: f64 },
    Burst { source: Trigger },
}

impl Default for Schedule {
    fn default() -> Self {
        Self::Auto {
            interval_seconds: 0.0,
        }
    }
}

impl Schedule {
    pub(super) fn validate(self) -> Result<(), String> {
        if let Self::Auto { interval_seconds } = self
            && !(0.0..=30.0).contains(&interval_seconds)
        {
            return Err("Pattern interval must be between 0 and 30 seconds".into());
        }
        Ok(())
    }
}

fn append(
    edges: &mut Vec<Transition>,
    time: f64,
    level: PulseLevel,
    end: f64,
    remaining: &mut u32,
) -> Result<(), String> {
    if time <= end + 0.5e-12 && edges.last().is_none_or(|last| last.level != level) {
        let at_ps = picoseconds(time)?;
        if at_ps <= picoseconds(end)? {
            *remaining = remaining
                .checked_sub(1)
                .ok_or("Pattern exceeds 1,000,000 simulated edges")?;
            edges.push(Transition { at_ps, level });
        }
    }
    Ok(())
}

impl Settings {
    fn duration(&self) -> f64 {
        f64::from(self.protocol.ticks(self)) / (4.0 * self.clock_hz)
    }

    /// Validate an event on this device's simulation timeline.
    ///
    /// # Errors
    /// Refuses unarmed sources, overlapping or out-of-order bursts and invalid times.
    pub fn check_event(
        &self,
        source: Trigger,
        previous: Option<f64>,
        seconds: f64,
    ) -> Result<(), String> {
        self.validate()?;
        self.check_timing(source, previous, seconds)
    }

    fn check_timing(
        &self,
        source: Trigger,
        previous: Option<f64>,
        seconds: f64,
    ) -> Result<(), String> {
        if source == Trigger::Internal || self.schedule != (Schedule::Burst { source }) {
            return Err("Arm the matching manual or external trigger first".into());
        }
        let at = picoseconds(seconds)?;
        if let Some(last) = previous
            && at < picoseconds(last + self.duration())?
        {
            return Err("Trigger overlaps the previous burst or precedes it".into());
        }
        Ok(())
    }

    /// Generate data-only connections with no manual or external events.
    ///
    /// # Errors
    /// Refuses invalid settings or an excessive timeline.
    pub fn waveforms(
        &self,
        nets: [Option<u32>; 16],
        end_seconds: f64,
    ) -> Result<Waveforms, String> {
        self.scheduled(
            std::array::from_fn(|i| nets.get(i).copied().flatten()),
            end_seconds,
            &[],
        )
    }

    /// Drive connected lanes from a fresh cycle at each accepted start.
    /// External events are simulated times, never read from a physical pin.
    ///
    /// # Errors
    /// Rejects invalid controls, wiring conflicts, invalid times, overlapping
    /// triggers and expansions exceeding one million cycles or edges.
    pub fn scheduled(
        &self,
        nets: [Option<u32>; 18],
        end_seconds: f64,
        events: &[f64],
    ) -> Result<Waveforms, String> {
        self.scheduled_window(nets, 0, end_seconds, events)
    }

    /// Drive only the visible interval of a continuing acquisition. Each lane
    /// starts with the level held at the first requested picosecond.
    ///
    /// # Errors
    /// Rejects invalid windows and the same conditions as [`Self::scheduled`].
    pub fn scheduled_window(
        &self,
        nets: [Option<u32>; 18],
        start_ps: u64,
        end_seconds: f64,
        events: &[f64],
    ) -> Result<Waveforms, String> {
        self.validate()?;
        if start_ps > picoseconds(end_seconds)? {
            return Err("Pattern window ends before it starts".into());
        }
        let mut lines = Waveforms::new();
        let mut remaining = LIMIT;
        let (count, interval) = match self.schedule {
            Schedule::Auto { interval_seconds } if events.is_empty() => (
                if self.repeats == 0 {
                    tiara_simulation::instrument::LAST_TICK
                } else {
                    u64::from(self.repeats)
                },
                interval_seconds,
            ),
            Schedule::Burst {
                source: Trigger::Internal,
            } if events.is_empty() => (1, 0.0),
            Schedule::Burst { source } => {
                let mut previous = None;
                for &at in events {
                    self.check_timing(source, previous, at)?;
                    previous = Some(at);
                }
                (
                    u64::try_from(events.len()).map_err(|why| why.to_string())?,
                    0.0,
                )
            }
            Schedule::Auto { .. } => return Err("Auto mode does not accept trigger events".into()),
        };
        let cycle = Cycle::build(self);
        let duration = self.duration();
        let ticks = self.protocol.ticks(self);
        // The simulation clock and all cycle counts are bounded by 2^53−1.
        #[allow(clippy::cast_precision_loss)]
        let start = |i: u64| {
            usize::try_from(i)
                .ok()
                .and_then(|n| events.get(n))
                .copied()
                .unwrap_or(i as f64 * (duration + interval))
        };
        let first = first_cycle(start_ps, count, start);
        for (index, net) in nets.into_iter().enumerate() {
            let Some(net) = net.filter(|_| self.drives(index)) else {
                continue;
            };
            let track = &cycle.0[index];
            let mut edges = Vec::new();
            let mut emit = |at, level| append(&mut edges, at, level, end_seconds, &mut remaining);
            let mut idle = Some(0.0);
            for i in first..count {
                let base = start(i);
                if base > end_seconds + 0.5e-12 {
                    break;
                }
                if i - first >= u64::from((4 * LIMIT).div_ceil(ticks)) {
                    return Err("Pattern exceeds 1,000,000 simulated cycles".into());
                }
                if let Some(at) = idle.take()
                    && (picoseconds(at)? < picoseconds(base)?
                        || track.edges.first().is_none_or(|e| e.0 > 0))
                {
                    emit(at, track.idle)?;
                }
                for &(tick, level) in &track.edges {
                    let at = base + f64::from(tick) / (4.0 * self.clock_hz);
                    if at > end_seconds + 0.5e-12 {
                        break;
                    }
                    emit(at, level)?;
                }
                idle = Some(base + duration);
            }
            if let Some(at) = idle {
                emit(at, track.idle)?;
            }
            if start_ps > 0 {
                let held = edges.partition_point(|edge| edge.at_ps <= start_ps);
                edges.drain(..held.saturating_sub(1));
                if let Some(edge) = edges.first_mut() {
                    edge.at_ps = start_ps;
                }
            }
            if lines.insert(net, edges).is_some() {
                return Err(format!("Multiple pattern outputs drive N{net}"));
            }
        }
        Ok(lines)
    }
}

fn first_cycle(start_ps: u64, count: u64, start: impl Fn(u64) -> f64) -> u64 {
    if start_ps == 0 {
        return 0;
    }
    let (mut lo, mut hi) = (0, count);
    while lo < hi {
        let mid = lo.midpoint(hi);
        if picoseconds(start(mid)).is_ok_and(|at| at <= start_ps) {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    lo.saturating_sub(1)
}
