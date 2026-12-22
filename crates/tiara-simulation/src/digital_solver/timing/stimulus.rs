//! A pulse driver keeps its source points and schedules only its next change.
use super::{PulseLevel, Signal, Transition};
use tiara_circuit::schematic_file::digital::Clock;

// FUN_01539f10 starts the odd phase at the start time, the even phase
// after duty/frequency and restores the final state at the stop time.
// Generate one edge at a time. Even a short trace can be taken from a
// clock whose stored stop time is 100 million seconds.
struct ClockEdges {
    clock: Clock,
    half_cycle: u32,
    stop: Option<u64>,
}

impl ClockEdges {
    fn next(&mut self, now: u64, held: PulseLevel) -> Result<Option<Transition>, String> {
        let c = self.clock;
        if self.stop.is_some_and(|stop| now >= stop) {
            return Ok(None);
        }
        loop {
            if self.half_cycle > 0 && c.odd == c.even {
                break;
            }
            // The scheduler limits each run to a million changes. Round
            // absolute event times once, never a repeated period.
            let first = self.half_cycle.is_multiple_of(2);
            let cycle = f64::from(self.half_cycle / 2);
            let phase = if first { cycle } else { cycle + c.duty };
            let seconds = c.start_seconds + phase / c.frequency_hz;
            let Ok(at_ps) = super::picoseconds(seconds) else {
                break;
            };
            if self.stop.is_some_and(|stop| at_ps >= stop) {
                break;
            }
            if at_ps <= now {
                return Err("Clock edges overlap at picosecond precision".into());
            }
            self.half_cycle += 1;
            let level = if first { c.odd } else { c.even };
            if level != held {
                return Ok(Some(Transition { at_ps, level }));
            }
        }
        Ok(self
            .stop
            .filter(|_| c.after != held)
            .map(|at_ps| Transition {
                at_ps,
                level: c.after,
            }))
    }
}

struct Cycle {
    last: u64,
    period: u64,
    phases: Vec<Transition>,
    manual_start: Option<u64>,
}

impl Cycle {
    fn new(edges: &[Transition], row: u32) -> Result<Self, String> {
        let start = row as usize - 1;
        let first = edges
            .get(start)
            .ok_or("Repeat from must refer to an existing row.")?;
        let last = edges[edges.len() - 1].at_ps;
        let period = last - first.at_ps;
        if period == 0 {
            return Err("Repeat from must precede the final time at picosecond precision.".into());
        }
        let mut phases: Vec<Transition> = Vec::new();
        for edge in &edges[start..edges.len() - 1] {
            let at_ps = edge.at_ps - first.at_ps;
            if let Some(prior) = phases.last_mut() {
                if prior.at_ps == at_ps {
                    prior.level = edge.level;
                    continue;
                }
                if prior.level == edge.level {
                    continue;
                }
            }
            phases.push(Transition {
                at_ps,
                level: edge.level,
            });
        }
        Ok(Self {
            last,
            period,
            phases,
            manual_start: None,
        })
    }

    // FUN_00de9350 and FUN_00de94b0 use the original last level at exactly
    // the final time. Only later samples wrap. Work in integer ticks so the
    // phase does not drift, even when many cycles have elapsed.
    fn next(&self, current: Transition) -> Option<Transition> {
        if current.at_ps < self.last {
            return None;
        }
        let tick = current.at_ps.checked_add(1)?;
        let phase = (tick - self.last) % self.period;
        let next = self.phases.partition_point(|edge| edge.at_ps <= phase);
        let held = self.phases[next - 1].level;
        let (at_ps, level) = if held != current.level {
            (tick, held)
        } else if let Some(edge) = self.phases.get(next) {
            (tick.checked_add(edge.at_ps - phase)?, edge.level)
        } else {
            // Equal levels across the cycle boundary make the first visible
            // change the second phase. A constant cycle has no future event.
            let index = usize::from(self.phases[0].level == held);
            let edge = self.phases.get(index)?;
            let wrap = tick.checked_add(self.period - phase)?;
            (wrap.checked_add(edge.at_ps)?, edge.level)
        };
        if self.manual_start.is_some_and(|start| at_ps >= start) {
            return None;
        }
        Some(Transition { at_ps, level })
    }
}

pub(super) struct Driver {
    pub net: u32,
    pub level: PulseLevel,
    pub can_release: bool,
    stimulus: Stimulus,
}

enum Stimulus {
    Sequence {
        pending: std::vec::IntoIter<Transition>,
        cycle: Option<Cycle>,
    },
    Clock(ClockEdges),
}

impl Driver {
    pub fn clock(net: u32, clock: Clock) -> Result<Self, String> {
        let start = super::picoseconds(clock.start_seconds).ok();
        let stop = super::picoseconds(clock.stop_seconds).ok();
        if start.is_some() && start == stop {
            return Err("Clock duration is below picosecond resolution".into());
        }
        if clock.odd != clock.even && clock.duty.min(1.0 - clock.duty) / clock.frequency_hz < 1e-12
        {
            return Err("Clock phase is shorter than one picosecond".into());
        }
        let started = start == Some(0);
        let level = if started { clock.odd } else { clock.before };
        Ok(Self {
            net,
            level,
            can_release: [level, clock.odd, clock.even, clock.after]
                .contains(&PulseLevel::HighImpedance),
            stimulus: Stimulus::Clock(ClockEdges {
                clock,
                half_cycle: u32::from(started),
                stop,
            }),
        })
    }

    pub fn new(
        mut signal: Signal,
        repeat_from: u32,
        manual: Option<&[Transition]>,
    ) -> Result<Self, String> {
        let net = signal.net;
        let edges = &mut signal.edges;
        if edges.is_empty() {
            return Err(format!("N{net} has no digital stimulus"));
        }
        if edges[0].at_ps != 0 {
            return Err(format!("N{net} has an undefined initial state"));
        }
        if let Some(pair) = edges.windows(2).find(|pair| pair[0].at_ps >= pair[1].at_ps) {
            return Err(format!(
                "N{net} has unordered or simultaneous source values at {} ps",
                pair[1].at_ps
            ));
        }
        let can_release = edges
            .iter()
            .any(|edge| edge.level == PulseLevel::HighImpedance);
        let mut cycle = (repeat_from != 0)
            .then(|| Cycle::new(edges, repeat_from))
            .transpose()?;
        if let Some(edits) = manual {
            let first = edits
                .first()
                .ok_or_else(|| format!("N{net} has an empty manual stimulus"))?;
            if edits
                .iter()
                .any(|edge| edge.at_ps > super::schematic::LAST_TICK)
                || edits.windows(2).any(|pair| pair[0].at_ps >= pair[1].at_ps)
            {
                return Err(format!("N{net} has invalid manual stimulus times"));
            }
            if let Some(clock) = &mut cycle {
                clock.manual_start = Some(first.at_ps);
            }
            edges.retain(|edge| edge.at_ps < first.at_ps);
            edges.extend_from_slice(edits);
        }
        let mut pending = signal.edges.into_iter();
        let initial = pending.next().ok_or("Missing initial stimulus")?;
        Ok(Self {
            net,
            level: initial.level,
            can_release,
            stimulus: Stimulus::Sequence { pending, cycle },
        })
    }

    pub fn next_change(&mut self, at_ps: u64) -> Result<Option<Transition>, String> {
        let (pending, cycle) = match &mut self.stimulus {
            Stimulus::Clock(clock) => return clock.next(at_ps, self.level),
            Stimulus::Sequence { pending, cycle } => (pending, cycle),
        };
        let mut current = Transition {
            at_ps,
            level: self.level,
        };
        loop {
            if let Some(edge) = cycle.as_ref().and_then(|cycle| cycle.next(current)) {
                return Ok(Some(edge));
            }
            let Some(edge) = pending.next() else {
                return Ok(None);
            };
            if edge.level != current.level {
                return Ok(Some(edge));
            }
            // Even a redundant last point establishes the repetition boundary.
            current = edge;
        }
    }
}
