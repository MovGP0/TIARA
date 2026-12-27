//! Reciprocal measurement over complete like-polarity crossings. No
//! per-cycle storage is needed once the AC reference has been established.
use super::{CounterCoupling, CounterReading, CounterSettings, seconds};

#[derive(Debug, Clone, Copy)]
struct Point {
    t: f64,
    v: f64,
}

impl Point {
    fn crossing(self, next: Self, level: f64) -> f64 {
        let fraction = (level - self.v) / (next.v - self.v);
        fraction.mul_add(next.t - self.t, self.t)
    }
}

/// A bounded initial sample block estimates the DC component over complete
/// cycles. A fractional trailing cycle would bias a simple whole-gate mean.
/// Slow signals can span several blocks, so periodically thin the seed data
/// until a complete cycle is available. The final gate retains no waveform.
const SEED: usize = 2048;

/// Integrate every sample before thinning the startup trace. Retaining
/// area and extrema avoids biasing the mean toward the newest samples.
#[derive(Debug, Clone, Copy)]
struct Seed {
    point: Point,
    area: f64,
}

#[derive(Debug, Clone, Default)]
pub(super) struct Gate {
    seed: Vec<Seed>,
    low: f64,
    high: f64,
    detector: Option<Detector>,
}

impl Gate {
    pub fn reset(&mut self) {
        self.seed.clear();
        self.detector = None;
    }

    pub const fn empty(&self) -> bool {
        self.seed.is_empty() && self.detector.is_none()
    }

    pub fn sample(&mut self, tick: u64, v: f64, settings: CounterSettings) {
        let point = Point {
            t: seconds(tick),
            v,
        };
        if let Some(detector) = &mut self.detector {
            detector.sample(point);
        } else if settings.coupling == CounterCoupling::Dc {
            self.detector = Some(Detector::new(point, settings, 0.));
        } else {
            let area = if let Some(last) = self.seed.last() {
                self.low = self.low.min(v);
                self.high = self.high.max(v);
                let mean = last.point.v.midpoint(v) - self.seed[0].point.v;
                (point.t - last.point.t).mul_add(mean, last.area)
            } else {
                self.low = v;
                self.high = v;
                0.
            };
            let entry = Seed { point, area };
            self.seed.push(entry);
            if self.seed.len() == SEED {
                if let Some(offset) = baseline(&self.seed, self.low.midpoint(self.high)) {
                    self.start(settings, offset);
                } else {
                    self.thin(settings.level_volts);
                }
            }
        }
    }

    // Keep the samples bracketing the provisional trigger and the return
    // to the initial voltage. The latter marks a whole period even while
    // the AC offset estimate is still settling. Reserve at least a quarter
    // of the block for new input even in the presence of chatter.
    fn thin(&mut self, level: f64) {
        let midpoint = self.low.midpoint(self.high);
        let references = [self.seed[0].point.v, midpoint, midpoint + level];
        let mut write = 1;
        let mut extra = 0;
        for read in 1..SEED - 1 {
            if read % 2 == 1 {
                let a = self.seed[read - 1].point.v;
                let b = self.seed[read + 1].point.v;
                if extra >= SEED / 4 - 1
                    || !references
                        .iter()
                        .any(|&v| (a <= v && b > v) || (a >= v && b < v))
                {
                    continue;
                }
                extra += 1;
            }
            self.seed[write] = self.seed[read];
            write += 1;
        }
        self.seed[write] = self.seed[SEED - 1];
        self.seed.truncate(write + 1);
    }

    fn start(&mut self, settings: CounterSettings, offset: f64) {
        let mut detector = Detector::new(self.seed[0].point, settings, offset);
        for sample in &self.seed[1..] {
            detector.sample(sample.point);
        }
        self.seed.clear();
        self.detector = Some(detector);
    }

    pub fn reading(&mut self, settings: CounterSettings) -> Option<CounterReading> {
        if self.detector.is_none() {
            let offset = baseline(&self.seed, self.low.midpoint(self.high))?;
            self.start(settings, offset);
        }
        let reading = self.detector.as_ref()?.cycles.reading()?;
        let limit = if settings.hf_suppression {
            250_000.
        } else {
            200e6
        };
        (reading.frequency_hz <= limit * (1. + 1e-10)).then_some(reading)
    }
}

fn baseline(points: &[Seed], level: f64) -> Option<f64> {
    let first = points.first()?.point;
    let mut edge = None;
    let mut mean = None;
    for pair in points.windows(2) {
        let previous = pair[0].point;
        let p = pair[1].point;
        let rising = previous.v <= level && p.v > level;
        if rising || previous.v >= level && p.v < level {
            let t = previous.crossing(p, level);
            let area = (t - previous.t).mul_add(previous.v.midpoint(level) - first.v, pair[0].area);
            let (polarity, start, initial) = *edge.get_or_insert((rising, t, area));
            if rising == polarity && t > start {
                mean = Some(first.v + (area - initial) / (t - start));
            }
        }
    }
    mean
}

#[derive(Debug, Clone)]
struct Detector {
    previous: Point,
    level: f64,
    half_band: f64,
    high: Option<bool>,
    candidate: Option<(bool, f64)>,
    cycles: Cycles,
}

impl Detector {
    fn new(first: Point, settings: CounterSettings, offset: f64) -> Self {
        let level = settings.level_volts + offset;
        // A time-average of a symmetric AC input can be a few ulps from
        // its true zero. Preserve a genuine edge at the first sample.
        let first = if (first.v - level).abs() <= 16. * f64::EPSILON * level.abs().max(1.) {
            Point { v: level, ..first }
        } else {
            first
        };
        // Guide p. 5-5 gives approximate total hysteresis of 140 mV at
        // minimum and 2 mV at maximum sensitivity. Interpolate between them.
        let half_band = (-0.00069_f64).mul_add(settings.sensitivity_percent, 0.07);
        let mut result = Self {
            previous: first,
            level,
            half_band,
            high: None,
            candidate: None,
            cycles: Cycles::default(),
        };
        result.high = result.side(first.v);
        result
    }

    fn side(&self, v: f64) -> Option<bool> {
        if v >= self.level + self.half_band {
            Some(true)
        } else if v <= self.level - self.half_band {
            Some(false)
        } else {
            None
        }
    }

    fn sample(&mut self, p: Point) {
        let prior = self.previous;
        self.previous = p;
        let rising = prior.v <= self.level && p.v > self.level;
        if rising || prior.v >= self.level && p.v < self.level {
            self.candidate = Some((rising, prior.crossing(p, self.level)));
        }
        if let Some(high) = self.side(p.v) {
            if self.high != Some(high)
                && let Some((up, t)) = self.candidate
                && high == up
            {
                self.cycles.crossing(up, t);
            }
            self.high = Some(high);
            self.candidate = None;
        }
    }
}

#[derive(Debug, Clone, Default)]
struct Cycles {
    first: Option<(bool, f64)>,
    start: f64,
    opposite: Option<f64>,
    count: u64,
    positive: f64,
}

impl Cycles {
    fn crossing(&mut self, up: bool, t: f64) {
        let Some((rising, _)) = self.first else {
            self.first = Some((up, t));
            self.start = t;
            return;
        };
        if rising != up {
            self.opposite = Some(t);
        } else if let Some(mid) = self.opposite.take() {
            self.positive += if rising { mid - self.start } else { t - mid };
            self.count += 1;
            self.start = t;
        }
    }

    #[allow(clippy::cast_precision_loss)]
    fn reading(&self) -> Option<CounterReading> {
        if self.count == 0 {
            return None;
        }
        let span = self.start - self.first?.1;
        if !(span.is_finite() && self.positive > 0. && self.positive < span) {
            return None;
        }
        let n = self.count as f64;
        Some(CounterReading {
            frequency_hz: n / span,
            period_seconds: span / n,
            positive_seconds: self.positive / n,
            negative_seconds: (span - self.positive) / n,
            duty_percent: 100. * self.positive / span,
        })
    }
}
