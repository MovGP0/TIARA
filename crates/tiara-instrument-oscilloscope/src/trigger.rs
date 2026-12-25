//! Trigger comparators operate on the sampled voltage stream, independently
//! of the display buffers and the timebase's overlapping acquisition windows.

use crate::{Bus, BusMatch, Slope, Trigger, decode::DecoderState};
use serde::{Deserialize, Serialize};

mod analog;
mod video;
pub use video::{VideoStandard, VideoSync};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TriggerCoupling {
    #[default]
    Dc,
    Ac,
    LowReject,
    HighReject,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PatternBit {
    Ignore,
    High,
    Low,
    Rising,
    Falling,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WindowEvent {
    Enter,
    Exit,
    Dwell,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "test", rename_all = "camelCase", deny_unknown_fields)]
pub enum Timing {
    Less { upper: f64 },
    Greater { lower: f64 },
    Inside { lower: f64, upper: f64 },
    Outside { lower: f64, upper: f64 },
}

impl Timing {
    fn validate(self, resolution: f64) -> Result<(), String> {
        let (lo, hi) = match self {
            Self::Less { upper } => (upper, upper),
            Self::Greater { lower } => (lower, lower),
            Self::Inside { lower, upper } | Self::Outside { lower, upper } => {
                if lower >= upper {
                    return Err("The lower trigger time must be below the upper time".into());
                }
                (lower, upper)
            }
        };
        check_time(lo, resolution)?;
        check_time(hi, resolution)
    }

    fn accepts(self, elapsed_ps: f64) -> bool {
        match self {
            Self::Less { upper } => elapsed_ps < ps(upper),
            Self::Greater { lower } => elapsed_ps > ps(lower),
            Self::Inside { lower, upper } => elapsed_ps > ps(lower) && elapsed_ps < ps(upper),
            Self::Outside { lower, upper } => elapsed_ps < ps(lower) || elapsed_ps > ps(upper),
        }
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum Condition {
    #[default]
    Edge,
    Pulse {
        timing: Timing,
    },
    Slope {
        low: f64,
        high: f64,
        timing: Timing,
    },
    Pattern {
        bits: [PatternBit; 4],
        levels: [f64; 4],
        timing: Option<Timing>,
    },
    Timeout {
        seconds: f64,
    },
    Runt {
        low: f64,
        high: f64,
        timing: Option<Timing>,
    },
    Window {
        low: f64,
        high: f64,
        event: WindowEvent,
        seconds: f64,
    },
    Delay {
        other: usize,
        level: f64,
        edge: Slope,
        timing: Timing,
    },
    SetupHold {
        data: usize,
        level: f64,
        setup: Option<f64>,
        hold: Option<f64>,
    },
    Nth {
        idle: f64,
        count: u32,
    },
    Video {
        standard: VideoStandard,
        rate: u16,
        sync: VideoSync,
        line: u16,
    },
    Bus {
        bus: Bus,
        on: BusMatch,
    },
}

fn ps(seconds: f64) -> f64 {
    (seconds * 1e12).round()
}

fn check_time(seconds: f64, resolution: f64) -> Result<(), String> {
    if !(1e-12..=10.0).contains(&seconds) || ps(seconds) < resolution {
        return Err("Trigger interval must be between one sample and 10 s. Use a faster timebase for short events.".into());
    }
    Ok(())
}

impl Trigger {
    pub(crate) fn validate(&self) -> Result<(), String> {
        if self.source >= 4
            || !self.level_volts.is_finite()
            || !(8e-9..=10.0).contains(&self.holdoff_seconds)
        {
            return Err(
                "Select a trigger source, a finite level and holdoff from 8 ns to 10 s".into(),
            );
        }
        self.check_resolution(1.0)
    }

    fn check_resolution(&self, dt: f64) -> Result<(), String> {
        use Condition::{
            Bus, Delay, Edge, Nth, Pattern, Pulse, Runt, SetupHold, Slope as Ramp, Timeout, Video,
            Window,
        };
        match self.condition {
            Ramp { low, high, .. } | Runt { low, high, .. } | Window { low, high, .. }
                if !low.is_finite() || !high.is_finite() || low >= high =>
            {
                return Err("Enter ordered lower and upper trigger levels".into());
            }
            Delay { other, level, .. }
            | SetupHold {
                data: other, level, ..
            } if !level.is_finite() || other >= 4 || other == self.source => {
                return Err("Choose two distinct trigger channels and finite levels".into());
            }
            _ => {}
        }
        match self.condition {
            Edge
            | Runt { timing: None, .. }
            | Window {
                event: WindowEvent::Enter | WindowEvent::Exit,
                ..
            } => {}
            Pulse { timing }
            | Ramp { timing, .. }
            | Runt {
                timing: Some(timing),
                ..
            }
            | Delay { timing, .. } => timing.validate(dt)?,
            Pattern {
                bits,
                levels,
                timing,
            } => {
                let edges = bits
                    .iter()
                    .filter(|b| matches!(b, PatternBit::Rising | PatternBit::Falling))
                    .count();
                if bits.iter().all(|b| *b == PatternBit::Ignore)
                    || !levels.into_iter().all(f64::is_finite)
                    || edges > usize::from(timing.is_none())
                {
                    return Err("Specify a pattern with finite levels and at most one edge. Duration mode requires levels only.".into());
                }
                if let Some(timing) = timing {
                    timing.validate(dt)?;
                }
            }
            Timeout { seconds }
            | Window {
                event: WindowEvent::Dwell,
                seconds,
                ..
            } => check_time(seconds, dt)?,
            SetupHold { setup, hold, .. } => {
                if setup.is_none() && hold.is_none() {
                    return Err("Specify setup, hold or both".into());
                }
                for limit in [setup, hold].into_iter().flatten() {
                    check_time(limit, dt)?;
                }
            }
            Nth { idle, count } => {
                check_time(idle, dt)?;
                if count == 0 {
                    return Err("Edge count must be positive".into());
                }
            }
            Video {
                standard,
                rate,
                sync,
                line,
            } => standard.validate(rate, sync, line, dt)?,
            Bus { bus, on } => bus.validate(on, dt)?,
        }
        Ok(())
    }

    #[must_use]
    pub fn connected(&self, active: [bool; 4]) -> bool {
        if self.validate().is_err() {
            return false;
        }
        match self.condition {
            Condition::Pattern { bits, .. } => bits
                .into_iter()
                .zip(active)
                .all(|(bit, a)| bit == PatternBit::Ignore || a),
            Condition::Delay { other, .. } | Condition::SetupHold { data: other, .. } => {
                active[self.source] && active[other]
            }
            Condition::Bus { bus, on } => {
                bus.connected(active) && (on != BusMatch::Observe || active[self.source])
            }
            _ => active[self.source],
        }
    }
}

impl Slope {
    pub(crate) fn crossing(self, before: f64, after: f64, level: f64) -> Option<f64> {
        let rise = before < level && level <= after;
        let fall = before > level && level >= after;
        ((rise && self != Self::Falling) || (fall && self != Self::Rising)).then(|| {
            let width = after - before;
            if width.is_finite() {
                (level - before) / width
            } else {
                level.mul_add(0.5, -before * 0.5) / after.mul_add(0.5, -before * 0.5)
            }
        })
    }

    const fn reverse(self) -> Self {
        match self {
            Self::Rising => Self::Falling,
            Self::Falling => Self::Rising,
            Self::Either => Self::Either,
        }
    }
}

#[derive(Debug, Default, Clone)]
pub struct TriggerState {
    seen: Option<u64>,
    accepted: Option<f64>,
    filtered: Option<[f64; 4]>,
    baseline: f64,
    analog: analog::State,
    decoder: DecoderState,
    decoded: Vec<(u64, crate::Decoded)>,
}

impl TriggerState {
    // All times are in picoseconds. Only scan through the last sample with
    // sufficient post-trigger data. Unscanned rows remain in Scope history.
    #[allow(clippy::cast_precision_loss)]
    pub(crate) fn find_all(
        &mut self,
        trigger: &Trigger,
        rows: &[[f64; 4]],
        active: [bool; 4],
        last: u64,
        step: u64,
        (index, count): (usize, usize),
    ) -> Result<Vec<(usize, f64)>, String> {
        let mut events = Vec::new();
        if rows.len() <= count || !trigger.connected(active) {
            return Ok(events);
        }
        let dt = step as f64;
        trigger.check_resolution(dt)?;
        let first = last - (rows.len() - 1) as u64 * step;
        self.decoded.retain(|(tick, _)| *tick >= first);
        let scan_end = rows.len() - count + index;
        for (i, &sample) in rows[..scan_end].iter().enumerate() {
            let tick = first + i as u64 * step;
            if self.seen.is_some_and(|t| t >= tick) {
                continue;
            }
            if self.seen.is_some_and(|t| t + step != tick) {
                *self = Self::default();
            }
            let now = tick as f64;
            let filtered = self.condition_sample(trigger, sample, dt);
            let previous = self.filtered.replace(filtered);
            self.seen = Some(tick);
            let Some(prior) = previous else {
                self.analog.start = now;
                continue;
            };
            let edge = match trigger.condition {
                Condition::Bus { bus, on } => {
                    let event = self.decoder.step(bus, &prior, &filtered, now, dt);
                    let matched = event.as_ref().is_some_and(|e| on.matches(e));
                    if let Some(record) = event
                        && !matches!(bus, Bus::Parallel { .. })
                    {
                        self.decoded.push((tick, record));
                    }
                    if on == BusMatch::Observe {
                        self.analog.event(trigger, &prior, &filtered, now, dt)
                    } else {
                        matched.then_some(now)
                    }
                }
                _ => self.analog.event(trigger, &prior, &filtered, now, dt),
            };
            if let Some(time) = edge
                && i >= index
                && self
                    .accepted
                    .is_none_or(|t| time - t >= ps(trigger.holdoff_seconds))
            {
                events.push((i - index, ((time - (now - dt)) / dt).clamp(0.0, 1.0)));
                self.accepted = Some(time);
            }
        }
        Ok(events)
    }

    // Keep frames which started in an earlier batch, even when their first
    // bit falls outside the visible window. Finish only the unscanned tail
    // on a copy, so post-trigger display data cannot affect the next sweep.
    #[allow(clippy::cast_precision_loss)]
    pub(crate) fn decode(
        &self,
        trigger: &Trigger,
        rows: &[[f64; 4]],
        active: [bool; 4],
        start: u64,
        step: u64,
    ) -> Result<Vec<crate::Decoded>, String> {
        let Condition::Bus { bus, .. } = trigger.condition else {
            return Ok(Vec::new());
        };
        if self.seen.is_none() || matches!(bus, Bus::Parallel { .. }) {
            return trigger.decode(rows, active, start, step);
        }
        let end = start + rows.len() as u64 * step;
        let mut events: Vec<_> = self
            .decoded
            .iter()
            .filter(|(tick, _)| (start..end).contains(tick))
            .map(|(_, record)| record.clone())
            .collect();
        let mut decoder = self.decoder.clone();
        let mut prior = self.filtered.unwrap_or_default();
        for (i, &sample) in rows.iter().enumerate() {
            let tick = start + i as u64 * step;
            if self.seen.is_some_and(|seen| tick <= seen) {
                continue;
            }
            let mut row = sample;
            if trigger.noise_reject {
                for (value, last) in row.iter_mut().zip(prior) {
                    *value = (*value - last).mul_add(0.25, last);
                }
            }
            if let Some(event) = decoder.step(bus, &prior, &row, tick as f64, step as f64) {
                events.push(event);
            }
            prior = row;
        }
        Ok(events)
    }

    // One-pole RC approximation with exact exponential decay at the sample
    // interval. Only the comparator path is filtered. Digital simulation cannot
    // suppress aliases already introduced by the selected sampling rate.
    fn condition_sample(&mut self, trig: &Trigger, mut sample: [f64; 4], dt: f64) -> [f64; 4] {
        let alpha = |cutoff: f64| -(-std::f64::consts::TAU * cutoff * dt * 1e-12).exp_m1();
        if matches!(trig.condition, Condition::Edge) && trig.coupling != TriggerCoupling::Dc {
            let value = &mut sample[trig.source];
            let cutoff = match trig.coupling {
                TriggerCoupling::Ac => 10.0,
                TriggerCoupling::LowReject => 75e3,
                _ => 75e6,
            };
            if self.filtered.is_none() {
                self.baseline = *value;
            }
            self.baseline = (*value - self.baseline).mul_add(alpha(cutoff), self.baseline);
            *value = if trig.coupling == TriggerCoupling::HighReject {
                self.baseline
            } else {
                *value - self.baseline
            };
        }
        if trig.noise_reject
            && let Some(previous) = self.filtered
        {
            for (v, last) in sample.iter_mut().zip(previous) {
                *v = (*v - last).mul_add(0.25, last);
            }
        }
        sample
    }
}

#[cfg(test)]
mod tests;
