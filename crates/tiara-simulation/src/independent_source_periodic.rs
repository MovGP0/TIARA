//! Periodic linear excitation with exact limits at collapsed ramps.

#[derive(Debug, Clone, Copy, PartialEq)]
struct Knot {
    offset: f64,
    before: f64,
    after: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PeriodicLinear {
    shift: f64,
    period: f64,
    knots: Vec<Knot>,
    jumps: Vec<f64>,
}

impl PeriodicLinear {
    pub(super) fn trapezoid(
        shift: f64,
        baseline: f64,
        [first, second]: [f64; 2],
        intervals: [f64; 6],
    ) -> Result<Option<Self>, String> {
        let mut knots = Vec::new();
        append_limit(&mut knots, 0.0, baseline);
        let mut period = 0.0;
        // The recovered mode-3 preview returns to the baseline between
        // the two plateaus. The analytical source repeats these intervals
        // with period T1 + ... + T6 after TS (FUN_01454690).
        let levels = [first, first, baseline, second, second, baseline];
        for (index, (duration, level)) in intervals.into_iter().zip(levels).enumerate() {
            let end = period + duration;
            if duration < 0.0
                || !(shift + end).is_finite()
                || (duration > 0.0 && shift + end <= shift + period)
            {
                return Err(format!(
                    "invalid general waveform time interval #{}",
                    index + 1
                ));
            }
            append_limit(&mut knots, end, level);
            period = end;
        }
        let varies = knots.iter().any(|knot| {
            (knot.before - baseline).abs() > 0.0 || (knot.after - baseline).abs() > 0.0
        });
        Ok((period > 0.0 && varies).then(|| Self::new(shift, period, knots)))
    }

    pub(super) fn repeating(points: &[(f64, f64)], shift: f64) -> Option<Self> {
        let period = points.last()?.0 - shift;
        if period <= 0.0 || (points.first()?.0 - shift) != 0.0 {
            return None;
        }
        let mut knots = Vec::with_capacity(points.len());
        for &(offset, level) in points {
            append_limit(&mut knots, offset - shift, level);
        }
        Some(Self::new(shift, period, knots))
    }

    pub(super) fn delayed_cycle(points: &[(f64, f64)], shift: f64) -> Option<Self> {
        let mut cycle = Self::repeating(points, 0.0)?;
        cycle.shift = shift;
        Some(cycle)
    }

    fn new(shift: f64, period: f64, knots: Vec<Knot>) -> Self {
        let last = knots.len() - 1;
        // A loop's seam compares the end of one cycle with the first
        // sample of the next. Store only distinct jump offsets for lookup
        // without walking the full sample table on each transient step.
        let jumps = knots[..last]
            .iter()
            .enumerate()
            .filter_map(|(index, knot)| {
                let before = if index == 0 {
                    knots[last].before
                } else {
                    knot.before
                };
                ((knot.after - before).abs() > 0.0).then_some(knot.offset)
            })
            .collect();
        Self {
            shift,
            period,
            knots,
            jumps,
        }
    }

    pub(super) fn baseline(&self) -> f64 {
        self.knots[0].before
    }

    pub(crate) fn steps_only(&self) -> bool {
        self.knots
            .windows(2)
            .all(|pair| pair[0].after.to_bits() == pair[1].before.to_bits())
    }

    pub(super) const fn period(&self) -> f64 {
        self.period
    }

    pub(super) const fn shift(&self) -> f64 {
        self.shift
    }

    pub(super) fn value_at(&self, time: f64, right_limit: bool) -> f64 {
        if time < self.shift {
            return self.baseline();
        }
        let cycle = self.cycle_at(time);
        let next = self.knots.partition_point(|knot| {
            let at = self.boundary(cycle, knot.offset);
            if right_limit { at <= time } else { at < time }
        });
        if next == 0 {
            return self.before_first_knot(cycle);
        }
        let left = self.knots[next - 1];
        let Some(right) = self.knots.get(next) else {
            return left.after;
        };
        let t0 = self.boundary(cycle, left.offset);
        let t1 = self.boundary(cycle, right.offset);
        let fraction = (time - t0) / (t1 - t0);
        left.after.mul_add(1.0 - fraction, right.before * fraction)
    }

    pub(super) fn next_breakpoint(&self, time: f64) -> Option<f64> {
        if time < self.shift {
            return Some(self.shift);
        }
        let cycle = self.cycle_at(time);
        let next = self
            .knots
            .partition_point(|knot| self.boundary(cycle, knot.offset) <= time);
        self.knots
            .get(next.max(1))
            .map(|knot| self.boundary(cycle, knot.offset))
    }

    pub(super) fn next_jump(&self, time: f64) -> Option<f64> {
        let cycle = self.cycle_at(time);
        if time < self.shift && (self.knots[0].after - self.baseline()).abs() > 0.0 {
            return Some(self.shift);
        }
        let next = self
            .jumps
            .partition_point(|&offset| self.boundary(cycle, offset) <= time);
        // The seam at offset zero uses the opening level in cycle zero.
        // Any initial jump was handled above.
        let next = if cycle == 0.0 && self.jumps.get(next) == Some(&0.0) {
            next + 1
        } else {
            next
        };
        if let Some(&offset) = self.jumps.get(next) {
            return Some(self.boundary(cycle, offset));
        }
        let next_cycle = cycle + 1.0;
        let next = self
            .jumps
            .partition_point(|&offset| self.boundary(next_cycle, offset) <= time);
        self.jumps
            .get(next)
            .map(|&offset| self.boundary(next_cycle, offset))
    }

    fn before_first_knot(&self, cycle: f64) -> f64 {
        if cycle == 0.0 {
            self.baseline()
        } else {
            self.knots[self.knots.len() - 1].before
        }
    }

    fn boundary(&self, cycle: f64, offset: f64) -> f64 {
        if offset >= self.period {
            self.start(cycle + 1.0)
        } else {
            self.start(cycle) + offset
        }
    }

    const fn start(&self, cycle: f64) -> f64 {
        cycle.mul_add(self.period, self.shift)
    }

    fn cycle_at(&self, time: f64) -> f64 {
        let cycle = ((time - self.shift) / self.period).floor().max(0.0);
        // The quotient can round across a seam, while both the integrator
        // and the sampler use the same absolute boundary.
        if cycle > 0.0 && time < self.start(cycle) {
            cycle - 1.0
        } else if time >= self.start(cycle + 1.0) {
            cycle + 1.0
        } else {
            cycle
        }
    }
}

fn append_limit(knots: &mut Vec<Knot>, offset: f64, level: f64) {
    if let Some(last) = knots.last_mut()
        && last.offset >= offset
    {
        last.after = level;
    } else {
        knots.push(Knot {
            offset,
            before: level,
            after: level,
        });
    }
}
