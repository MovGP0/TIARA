use super::{Kind, PulseLevel, Transition, Trigger, level, symbol};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

type Inputs<'a> = [&'a [Transition]; 16];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Comparison {
    Less,
    Greater,
    Inside,
    Outside,
}

/// Times use the same integer picosecond clock as digital events.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct Timing {
    pub falling: bool,
    pub second: usize,
    pub second_falling: bool,
    pub comparison: Comparison,
    pub lower_ps: u64,
    pub upper_ps: u64,
    pub count: u32,
}

impl Default for Timing {
    fn default() -> Self {
        Self {
            falling: false,
            second: 1,
            second_falling: false,
            comparison: Comparison::Greater,
            lower_ps: 100_000,
            upper_ps: 500_000,
            count: 2,
        }
    }
}

impl Timing {
    const fn accepts(self, width: u64) -> bool {
        match self.comparison {
            Comparison::Less => width < self.lower_ps,
            Comparison::Greater => width > self.lower_ps,
            Comparison::Inside => width > self.lower_ps && width < self.upper_ps,
            Comparison::Outside => width < self.lower_ps || width > self.upper_ps,
        }
    }
}

const fn known(v: PulseLevel) -> bool {
    matches!(v, PulseLevel::Low | PulseLevel::High)
}
fn slope(prev: PulseLevel, next: PulseLevel, falling: bool) -> bool {
    prev == PulseLevel::from(falling) && next == PulseLevel::from(!falling)
}
fn input<'a>(inputs: &Inputs<'a>, lane: usize) -> Result<&'a [Transition], String> {
    let edges = inputs[lane];
    if edges.is_empty() {
        return Err(format!("Connect and enable trigger input D{lane}"));
    }
    Ok(edges)
}

impl Trigger {
    pub(super) fn validate_timing(&self) -> Result<(), String> {
        let t = self.timing;
        if t.second >= 16
            || t.count == 0
            || t.count > 65535
            || !(1..=tiara_simulation::instrument::LAST_TICK).contains(&t.lower_ps)
            || !(1..=tiara_simulation::instrument::LAST_TICK).contains(&t.upper_ps)
        {
            return Err("Invalid trigger lane, time or edge count".into());
        }
        if matches!(self.kind, Kind::Pulse | Kind::Duration | Kind::Delay)
            && matches!(t.comparison, Comparison::Inside | Comparison::Outside)
            && t.lower_ps >= t.upper_ps
        {
            return Err("Upper trigger limit must exceed the lower limit".into());
        }
        if matches!(
            self.kind,
            Kind::Setup | Kind::Hold | Kind::SetupHold | Kind::Delay
        ) && self.source == t.second
        {
            return Err("Select two distinct logic inputs".into());
        }
        Ok(())
    }

    pub(super) fn find(
        &self,
        inputs: &Inputs<'_>,
        first: u64,
        last: u64,
    ) -> Result<Option<u64>, String> {
        let t = self.timing;
        let range = first..=last;
        match self.kind {
            Kind::Auto => Ok(None),
            Kind::Pattern | Kind::PatternEdge | Kind::Duration => {
                self.pattern_time(inputs, first, last)
            }
            Kind::Delay | Kind::Setup | Kind::Hold | Kind::SetupHold => {
                let a = input(inputs, self.source)?;
                let b = input(inputs, t.second)?;
                Ok(self.paired(a, b, first, last))
            }
            _ => {
                let edges = input(inputs, self.source)?;
                let mut previous = known(edges[0].level).then_some(0);
                let mut count = 0_u32;
                for (i, pair) in edges.windows(2).enumerate() {
                    let [a, b] = [pair[0], pair[1]];
                    if !known(a.level) || !known(b.level) {
                        previous = None;
                        count = 0;
                        continue;
                    }
                    let falling = match self.kind {
                        Kind::Rising => false,
                        Kind::Falling => true,
                        _ => t.falling,
                    };
                    if !slope(a.level, b.level, falling) {
                        continue;
                    }
                    let tick = b.at_ps;
                    let hit = match self.kind {
                        Kind::Rising | Kind::Falling => Some(tick),
                        Kind::Pulse => edges
                            .get(i + 2)
                            .filter(|end| end.level == a.level && t.accepts(end.at_ps - tick))
                            .map(|end| end.at_ps),
                        Kind::Timeout => {
                            let deadline = tick + t.lower_ps;
                            // Unknown levels break continuity. An edge exactly at the deadline is on time.
                            let next = edges[i + 2..]
                                .iter()
                                .find(|e| !known(e.level) || e.level == b.level);
                            next.is_none_or(|e| e.at_ps > deadline).then_some(deadline)
                        }
                        Kind::NthEdge => {
                            if previous.is_some_and(|prev| tick - prev >= t.lower_ps) {
                                count = 1;
                            } else if count > 0 {
                                count = count.saturating_add(1);
                            }
                            previous = Some(tick);
                            (count == t.count).then_some(tick)
                        }
                        _ => None,
                    };
                    if let Some(at) = hit.filter(|at| range.contains(at)) {
                        return Ok(Some(at));
                    }
                }
                Ok(None)
            }
        }
    }

    fn pattern_time(
        &self,
        inputs: &Inputs<'_>,
        first: u64,
        last: u64,
    ) -> Result<Option<u64>, String> {
        let edge = self.kind == Kind::PatternEdge;
        let mut required = Vec::new();
        for (i, c) in self.pattern.chars().enumerate() {
            if c != '-' && !(edge && i == self.source) {
                required.push((c, input(inputs, i)?));
            }
        }
        let matches = |at| {
            required
                .iter()
                .all(|&(c, edges)| symbol(level(edges, at)) == c)
        };
        if edge {
            return Ok(input(inputs, self.source)?
                .windows(2)
                .find(|p| {
                    let t = p[1].at_ps;
                    (first..=last).contains(&t)
                        && slope(p[0].level, p[1].level, self.timing.falling)
                        && matches(t)
                })
                .map(|p| p[1].at_ps));
        }
        if self.kind == Kind::Pattern && matches(first) {
            return Ok(Some(first));
        }
        let ticks = required
            .iter()
            .flat_map(|(_, edges)| edges.iter().map(|e| e.at_ps))
            .filter(|&t| t <= last)
            .collect::<BTreeSet<_>>();
        let mut start = None;
        for tick in ticks {
            if matches(tick) {
                if self.kind == Kind::Pattern && tick >= first {
                    return Ok(Some(tick));
                }
                start.get_or_insert(tick);
            } else if let Some(from) = start.take()
                && self.kind == Kind::Duration
                && tick >= first
                && self.timing.accepts(tick - from)
            {
                return Ok(Some(tick));
            }
        }
        Ok(None)
    }

    fn paired(&self, a: &[Transition], b: &[Transition], first: u64, last: u64) -> Option<u64> {
        let t = self.timing;
        // For delay, pair the latest A edge with the next B edge.
        // For setup/hold, A is the clock and either data edge can violate the limit.
        let (reference, other, falling) = if self.kind == Kind::Delay {
            (b, a, t.second_falling)
        } else {
            (a, b, t.falling)
        };
        let mut after = 0;
        for pair in reference.windows(2) {
            let tick = pair[1].at_ps;
            if tick > last {
                break;
            }
            if !known(pair[1].level) {
                after = tick;
                continue;
            }
            if !slope(pair[0].level, pair[1].level, falling) {
                continue;
            }
            let n = other.partition_point(|edge| edge.at_ps <= tick);
            let current = other[n - 1];
            let prev = n.checked_sub(2).map(|i| other[i]);
            let delta = tick - current.at_ps;
            let changed = known(current.level)
                && prev.is_some_and(|p| known(p.level) && p.level != current.level);
            if self.kind == Kind::Delay {
                let input_edge = other[..n]
                    .windows(2)
                    .rev()
                    .take_while(|p| p[1].at_ps >= after && known(p[1].level))
                    .find(|p| slope(p[0].level, p[1].level, t.falling));
                let matched = input_edge.is_some_and(|p| t.accepts(tick - p[1].at_ps));
                after = tick + 1;
                if tick >= first && matched {
                    return Some(tick);
                }
            } else if tick >= first && known(current.level) {
                let setup = changed && delta < t.lower_ps;
                let hold = (changed && delta == 0)
                    || other.get(n).is_some_and(|e| {
                        known(e.level) && e.level != current.level && e.at_ps - tick < t.upper_ps
                    });
                if (self.kind != Kind::Hold && setup) || (self.kind != Kind::Setup && hold) {
                    return Some(tick);
                }
            }
        }
        None
    }
}
