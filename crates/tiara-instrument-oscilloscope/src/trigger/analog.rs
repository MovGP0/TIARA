use super::{Condition, PatternBit, Slope, Timing, Trigger, WindowEvent, ps, video};

#[derive(Debug, Default, Clone)]
pub(super) struct State {
    pub(super) start: f64,
    began: Option<f64>,
    last_clock: Option<f64>,
    edges: u32,
    pattern_fired: bool,
    video: video::Sync,
}

#[derive(Clone, Copy)]
struct Segment {
    before: f64,
    after: f64,
    now: f64,
    dt: f64,
}

impl Segment {
    fn at(self, slope: Slope, level: f64) -> Option<f64> {
        slope
            .crossing(self.before, self.after, level)
            .map(|ratio| ratio.mul_add(self.dt, self.now - self.dt))
    }
    const fn direction(self) -> Slope {
        if self.after > self.before {
            Slope::Rising
        } else {
            Slope::Falling
        }
    }
}

impl State {
    pub(super) fn event(
        &mut self,
        trigger: &Trigger,
        prior: &[f64; 4],
        row: &[f64; 4],
        now: f64,
        dt: f64,
    ) -> Option<f64> {
        let signal = |index: usize| Segment {
            before: prior[index],
            after: row[index],
            now,
            dt,
        };
        let source = signal(trigger.source);
        let direction = trigger.slope;
        let level = trigger.level_volts;
        let edge = source.at(direction, level);
        match trigger.condition {
            Condition::Edge | Condition::Bus { .. } => edge,
            Condition::Pulse { timing } => {
                if let Some(t) = edge {
                    self.began = Some(t);
                }
                self.finish(source.at(direction.reverse(), level)?, Some(timing))
            }
            Condition::Slope { low, high, timing }
            | Condition::Runt {
                low,
                high,
                timing: Some(timing),
            } => self.two_levels(
                source,
                direction,
                low,
                high,
                Some(timing),
                matches!(trigger.condition, Condition::Runt { .. }),
            ),
            Condition::Runt {
                low,
                high,
                timing: None,
            } => self.two_levels(source, direction, low, high, None, true),
            Condition::Pattern {
                bits,
                levels,
                timing,
            } => self.pattern(bits, levels, timing, signal, now),
            Condition::Timeout { seconds } => {
                let transition = source.at(Slope::Either, level);
                let due = self.expire(seconds, transition.unwrap_or(now));
                if transition.is_some() {
                    self.began = edge;
                }
                due
            }
            Condition::Window {
                low,
                high,
                event,
                seconds,
            } => self.window(source, direction, low, high, event, seconds),
            Condition::Delay {
                other,
                level,
                edge: second,
                timing,
            } => self.delay(edge, signal(other).at(second, level), timing),
            Condition::SetupHold {
                data,
                level,
                setup,
                hold,
            } => {
                let change = signal(data).at(Slope::Either, level);
                self.check_transfer(change, edge, setup, hold)
            }
            Condition::Nth { idle, count } => {
                let t = edge?;
                let prior = self.began.replace(t).unwrap_or(self.start);
                if t - prior >= ps(idle) {
                    self.edges = 1;
                } else if self.edges > 0 {
                    self.edges = self.edges.saturating_add(1);
                }
                (self.edges == count).then_some(t)
            }
            Condition::Video {
                standard,
                rate,
                sync,
                line,
            } => {
                if let Some(t) = edge {
                    self.began = Some(t);
                }
                let end = source.at(direction.reverse(), level)?;
                let begin = self.began.take()?;
                self.video.pulse(standard, rate, sync, line, begin, end)
            }
        }
    }

    fn pattern(
        &mut self,
        bits: [PatternBit; 4],
        levels: [f64; 4],
        timing: Option<Timing>,
        signal: impl Fn(usize) -> Segment,
        now: f64,
    ) -> Option<f64> {
        let mut instant = None;
        let mut matching = true;
        for (i, bit) in bits.into_iter().enumerate() {
            let level = levels[i];
            let pair = signal(i);
            match bit {
                PatternBit::Ignore => {}
                PatternBit::Rising => instant = Some(pair.at(Slope::Rising, level)?),
                PatternBit::Falling => instant = Some(pair.at(Slope::Falling, level)?),
                PatternBit::High => matching &= pair.after >= level,
                PatternBit::Low => matching &= pair.after < level,
            }
        }
        if let Some(t) = instant {
            return matching.then_some(t);
        }
        if self.pattern_fired {
            self.pattern_fired = matching;
            return None;
        }
        if matching && self.began.is_none() {
            self.began = Some(now);
            return timing.is_none().then_some(now);
        }
        if !matching && let Some(criteria) = timing {
            return self.finish(now, Some(criteria));
        }
        if let (Some(start), Some(Timing::Greater { lower } | Timing::Outside { upper: lower, .. })) =
            (self.began, timing)
            && now - start > ps(lower)
        {
            self.pattern_fired = true;
            self.began = None;
            return Some(now);
        }
        if !matching {
            self.began = None;
        }
        None
    }
    fn window(
        &mut self,
        source: Segment,
        direction: Slope,
        low: f64,
        high: f64,
        event: WindowEvent,
        seconds: f64,
    ) -> Option<f64> {
        let (enter, exit) = if source.direction() == Slope::Rising {
            (low, high)
        } else {
            (high, low)
        };
        let eligible = direction == Slope::Either || direction == source.direction();
        if let Some(at) = source.at(Slope::Either, enter)
            && eligible
        {
            self.began = Some(at);
            if event == WindowEvent::Enter {
                return Some(at);
            }
        }
        let leave = source.at(Slope::Either, exit);
        if event == WindowEvent::Dwell
            && let Some(t) = self.expire(seconds, leave.unwrap_or(source.now))
        {
            return Some(t);
        }
        if leave.is_some() {
            self.began = None;
        }
        if eligible && event == WindowEvent::Exit {
            leave
        } else {
            None
        }
    }
    fn delay(&mut self, edge: Option<f64>, b: Option<f64>, timing: Timing) -> Option<f64> {
        if let Some(at) = edge
            && b.is_none_or(|t| t >= at)
        {
            self.began = Some(at);
        }
        let result = self.finish(b?, Some(timing));
        if let Some(at) = edge
            && b.is_some_and(|t| t < at)
        {
            self.began = Some(at);
        }
        result
    }
    fn expire(&mut self, seconds: f64, through: f64) -> Option<f64> {
        let at = self.began? + ps(seconds);
        if through < at {
            return None;
        }
        self.began = None;
        Some(at)
    }

    fn finish(&mut self, t: f64, timing: Option<Timing>) -> Option<f64> {
        let start = self.began.take()?;
        timing
            .is_none_or(|test| test.accepts(t - start))
            .then_some(t)
    }

    fn two_levels(
        &mut self,
        s: Segment,
        slope: Slope,
        low: f64,
        high: f64,
        timing: Option<Timing>,
        runt: bool,
    ) -> Option<f64> {
        let (first, second) = if slope == Slope::Falling {
            (high, low)
        } else {
            (low, high)
        };
        if let Some(t) = s.at(slope, first) {
            self.began = Some(t);
        }
        if let Some(t) = s.at(slope, second) {
            if !runt {
                return self.finish(t, timing);
            }
            self.began = None;
        }
        if let Some(t) = s.at(slope.reverse(), first) {
            if runt {
                return self.finish(t, timing);
            }
            self.began = None;
        }
        None
    }

    fn check_transfer(
        &mut self,
        data: Option<f64>,
        clock: Option<f64>,
        setup: Option<f64>,
        hold: Option<f64>,
    ) -> Option<f64> {
        let mut violation = None;
        if let Some(d) = data
            && clock.is_none_or(|c| d <= c)
        {
            if self.hold_violation(d, hold) {
                violation = Some(d);
            }
            self.began = Some(d);
        }
        if let Some(c) = clock {
            if let (Some(d), Some(limit)) = (self.began, setup)
                && c - d < ps(limit)
            {
                violation = Some(c);
            }
            self.last_clock = Some(c);
        }
        if let (Some(d), Some(c)) = (data, clock)
            && d > c
        {
            if self.hold_violation(d, hold) {
                violation = Some(d);
            }
            self.began = Some(d);
        }
        violation
    }

    fn hold_violation(&mut self, d: f64, hold: Option<f64>) -> bool {
        self.last_clock
            .take()
            .zip(hold)
            .is_some_and(|(c, limit)| d - c < ps(limit))
    }
}
