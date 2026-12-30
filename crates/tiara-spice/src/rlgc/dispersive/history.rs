//! Differential port convolution on the accepted timeline.
//! Work in dimensionless time and voltages, shifting out the DC prehistory.
use super::kernels::Kernels;
mod archive;
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

// One cache per line model. Only memoize successful quadrature results.
// Trials, clones and retries may share these numbers, never endpoint data.
// Use exact keys so that enabling the cache cannot change a solution.
type Weights = HashMap<(bool, u64, u64), [f64; 4]>;
const WEIGHT_LIMIT: usize = 8192;

pub(super) type Ports = [[f64; 2]; 2];

#[derive(Debug, Clone, Copy)]
pub struct Sample {
    corner: bool,
    arrival: f64,
    at: f64,
    left: Ports,
    right: Ports,
}

// The next accepted sample supplies the second secant before the outgoing
// front can pass. Forward extrema and slope changes of a factor of two
// or more. This is only a step hint. Jumps use exact timestamps.
fn bend(a: &Sample, b: &Sample, c: &Sample) -> bool {
    (0..2).any(|i| {
        let wave = |p: &Ports| p[i][0] + p[i][1];
        let left = (wave(&b.left) - wave(&a.right)) / (b.at - a.at);
        let right = (wave(&c.left) - wave(&b.right)) / (c.at - b.at);
        let scale = left.abs().max(right.abs());
        !scale.is_finite() || (scale > 0. && (right - left).abs() >= 0.5 * scale)
    })
}

#[derive(Debug, Clone)]
pub struct History {
    kernels: Kernels,
    sign: f64,
    bias: Ports,
    delay: f64,
    samples: Vec<Sample>,
    check_bend: bool,
    archive: archive::Archive,
    weights: Arc<Mutex<Weights>>,
}

impl History {
    pub fn new(a: f64, b: f64, delay: f64, bias: Ports) -> Self {
        Self {
            kernels: Kernels::from_rates(a, b),
            sign: if a <= b { 1. } else { -1. },
            bias,
            delay,
            weights: Arc::default(),
            archive: archive::Archive::default(),
            check_bend: false,
            samples: vec![Sample {
                corner: true,
                arrival: delay,
                at: 0.,
                left: [[0.; 2]; 2],
                right: [[0.; 2]; 2],
            }],
        }
    }

    pub fn prepare(&self, time: f64, ports: Ports, name: &str) -> Result<Sample, crate::Error> {
        let last = self.samples.last().ok_or(crate::Error::NonFinite)?;
        let arrival = time + self.delay;
        if time < last.at || !arrival.is_finite() || arrival <= time || arrival < last.arrival {
            return Err(crate::Error::InvalidValue(format!(
                "{name} delayed arrival time resolution"
            )));
        }
        let delta: Ports =
            std::array::from_fn(|i| std::array::from_fn(|j| ports[i][j] - self.bias[i][j]));
        if !delta.iter().flatten().all(|v| v.is_finite()) {
            return Err(crate::Error::NonFinite);
        }
        Ok(Sample {
            corner: false,
            at: time,
            arrival,
            left: delta,
            right: delta,
        })
    }
    pub fn accept(&mut self, sample: Sample) {
        if let Some(last) = self.samples.last_mut()
            && sample.at.to_bits() == last.at.to_bits()
        {
            last.right = sample.right;
            last.corner = true;
        } else {
            if self.check_bend
                && let [.., a, b] = self.samples.as_mut_slice()
            {
                b.corner |= bend(a, b, &sample);
            }
            self.samples.push(sample);
            self.archive
                .retire(&mut self.samples, sample.at, self.delay);
        }
        self.check_bend = false;
    }
    pub(super) fn hold(&self, time: f64, name: &str) -> Result<Sample, crate::Error> {
        let last = self.samples.last().ok_or(crate::Error::NonFinite)?;
        let mut sample = self.prepare(time, self.bias, name)?;
        sample.left = last.right;
        sample.right = last.right;
        sample.corner = true;
        Ok(sample)
    }

    pub(super) fn mark(&mut self) {
        if let Some(last) = self.samples.last_mut() {
            last.corner = true;
        }
    }
    pub(super) const fn continuous_arrival(&mut self) {
        self.check_bend = true;
    }
    pub(super) fn limit(&self, at: f64, until: f64, corner: bool) -> (f64, bool) {
        // Preserve distinct representable arrivals. A fuzzy comparison can
        // move a step to the wrong side of an edge or swallow a narrow pulse.
        let j = self.samples.partition_point(|s| s.arrival <= at);
        let stop = until.min(at + self.delay);
        if let Some(sample) = self.samples[j..]
            .iter()
            .take_while(|s| s.arrival <= stop)
            .find(|s| s.corner)
        {
            return (sample.arrival, true);
        }
        (stop, corner && stop >= until)
    }
    pub(super) fn jump(&self, at: f64) -> bool {
        let start = self.samples.partition_point(|s| s.arrival < at);
        self.samples[start..]
            .iter()
            .take_while(|s| s.arrival <= at)
            .any(|s| {
                s.left
                    .iter()
                    .flatten()
                    .zip(s.right.iter().flatten())
                    .any(|(l, r)| l.to_bits() != r.to_bits())
            })
    }

    fn weights(&self, cache: &mut Weights, remote: bool, lag: f64, width: f64) -> Option<[f64; 4]> {
        let key = (remote, lag.to_bits(), width.to_bits());
        if let Some(&v) = cache.get(&key) {
            return Some(v);
        }
        let v = self.kernels.weights(remote, lag, width)?;
        if cache.len() >= WEIGHT_LIMIT {
            cache.clear();
        }
        cache.insert(key, v);
        Some(v)
    }
    fn convolve(&self, samples: &[Sample], time: f64, rhs: &mut [f64; 2]) -> Option<()> {
        let mut cache = self.weights.lock().ok()?;
        for pair in samples.windows(2) {
            let (start, end) = (&pair[0], &pair[1]);
            let width = (end.at - start.at) / self.delay;
            let [near, far, _, _] =
                self.weights(&mut cache, false, (time - end.at) / self.delay, width)?;
            for (i, v) in rhs.iter_mut().enumerate() {
                *v += near.mul_add(end.left[i][1], far * start.right[i][1]);
            }
            // Only the part launched at least one flight time ago has arrived.
            // Keep distinct launch intervals even when adding a delay
            // rounds several arrivals to the same floating-point instant.
            let elapsed = ((time - self.delay) - start.at) / self.delay;
            if elapsed <= 0. {
                continue;
            }
            let covered = width.min(elapsed);
            let fraction = covered / width;
            let lag = (((time - self.delay) - end.at) / self.delay).max(0.);
            let [hn, hf, kn, kf] = self.weights(&mut cache, true, lag, covered)?;
            for (i, v) in rhs.iter_mut().enumerate() {
                let [u0, w0] = start.right[1 - i];
                let [u1, w1] = end.left[1 - i];
                let u = fraction.mul_add(u1 - u0, u0);
                let w = fraction.mul_add(w1 - w0, w0);
                let tail = hn.mul_add(u, hf * u0) + kn.mul_add(w, kf * w0);
                *v = self.sign.mul_add(tail, *v);
            }
        }
        Some(())
    }

    // Returned k and e impose U_i - k W_i = e_i with both currents inward.
    pub fn trial(&self, time: f64, right: bool) -> Option<(f64, [f64; 2])> {
        let last = self.samples.last()?;
        if time < last.at || time > last.arrival || !time.is_finite() {
            return None;
        }
        let mut coefficient = 1.;
        let mut rhs = [0.; 2];
        if time > last.at {
            let (implicit, far) = self.kernels.implicit((time - last.at) / self.delay)?;
            coefficient = implicit;
            for (remote, value) in rhs.iter_mut().enumerate() {
                *value = far * last.right[remote][1];
            }
        }
        if coefficient <= 0. {
            return None;
        }
        self.archive
            .apply(self.kernels, self.sign, time, self.delay, &mut rhs);
        self.convolve(&self.samples, time, &mut rhs)?;
        let index = self.samples.partition_point(|s| s.arrival < time);
        let at_front = self.samples.get(index)?;
        if time >= self.delay {
            for (i, v) in rhs.iter_mut().enumerate() {
                let remote = 1 - i;
                let [u, w] = if time.to_bits() == at_front.arrival.to_bits() {
                    if right {
                        // The right limit follows the entire group. The
                        // left limit below precedes its earliest launch.
                        let past = self.samples.partition_point(|s| s.arrival <= time);
                        self.samples[past - 1].right[remote]
                    } else {
                        at_front.left[remote]
                    }
                } else {
                    let before = self.samples[index - 1];
                    let fraction = (time - before.arrival) / (at_front.arrival - before.arrival);
                    let a = before.right[remote];
                    let b = at_front.left[remote];
                    [
                        fraction.mul_add(b[0] - a[0], a[0]),
                        fraction.mul_add(b[1] - a[1], a[1]),
                    ]
                };
                *v = (self.sign * self.kernels.front()).mul_add(u + w, *v);
            }
        }
        for (i, v) in rhs.iter_mut().enumerate() {
            *v += (-coefficient).mul_add(self.bias[i][1], self.bias[i][0]);
            if !v.is_finite() {
                return None;
            }
        }
        Some((coefficient, rhs))
    }
}
