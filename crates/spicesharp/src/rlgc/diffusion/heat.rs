//! Time is in units of R C length^2 (or L G length^2).
//! Leakage multiplies the heat kernels by exp(-beta t), beta=R G length^2.
//! For two free ends, convolve RC port currents scaled by total R to
//! recover voltage. Prescribed ends use voltage and its derivative.
//! The dual LG problem interchanges voltage and current and flips mutual signs.
use std::f64::consts::PI;
pub(super) const GAUSS: [[f64; 2]; 4] = [
    [0.183_434_642_495_649_8, 0.362_683_783_378_362],
    [0.525_532_409_916_329, 0.313_706_645_877_887_3],
    [0.796_666_477_413_626_7, 0.222_381_034_453_374_5],
    [0.960_289_856_497_536_3, 0.101_228_536_290_376_3],
];
const LOW: [[f64; 2]; 2] = [
    [0.339_981_043_584_856_26, 0.652_145_154_862_546_1],
    [0.861_136_311_594_052_6, 0.347_854_845_137_453_85],
];

pub(super) const IMAGE_UNDERFLOW: f64 = 0.25 / 800.;
pub(super) const CROSS: f64 = 0.125;

type Coeff = [f64; 4];

// Endpoint weights in order left-local,right-local,left-remote,right-remote.
// Left means the start of the lag interval (latest time).
pub fn weights(beta: f64, lo: f64, width: f64, mixed: bool) -> Option<Coeff> {
    if !beta.is_finite()
        || beta < 0.
        || !lo.is_finite()
        || lo < 0.
        || !width.is_normal()
        || width < 0.
    {
        return None;
    }
    let near = (CROSS - lo).clamp(0., width);
    let mut result = if near > 0. {
        images(beta, lo, near, mixed)?
    } else {
        [0.; 4]
    };
    if near < width {
        let late = modes(beta, lo + near, width - near, mixed);
        let fraction = near / width;
        for i in [0, 2] {
            let mid = result[i + 1] + late[i];
            result[i] = (1. - fraction).mul_add(mid, result[i]);
            result[i + 1] = fraction.mul_add(mid, late[i + 1]);
        }
    }
    result.iter().all(|v| v.is_finite()).then_some(result)
}

// Neumann image sources sit at even and odd multiples of the length.
// t = x^2 removes 1/sqrt(t), including at the newest endpoint.
fn images(beta: f64, lo: f64, width: f64, mixed: bool) -> Option<Coeff> {
    let x0 = lo.sqrt();
    let dx = width / (x0 + (lo + width).sqrt());
    // If even the first remote image underflows throughout this
    // interval and leakage vanishes, only 1/sqrt(pi*t) remains. Its
    // endpoint weights are simple moments in x, without quadrature.
    if beta == 0. && lo + width <= IMAGE_UNDERFLOW {
        let area = 2. * dx / PI.sqrt();
        let start = area * (x0 + dx / 3.) / 2.0_f64.mul_add(x0, dx);
        return Some([area - start, start, 0., 0.]);
    }
    let rule = |start: f64, span: f64, nodes: &[[f64; 2]]| {
        let mut sums = [0.; 4];
        for &[x, w] in nodes {
            for sign in [x, -x] {
                let frac = span.mul_add(sign.midpoint(1.), start);
                let delta = frac * dx;
                let t = (x0 + delta).powi(2);
                let shape = frac * (2.0f64.mul_add(x0, delta) / 2.0f64.mul_add(x0, dx));
                let common = w * span * dx / PI.sqrt() * (-beta * t).exp();
                let [local, far] = image_terms(t, mixed);
                for (i, y) in [(0, local), (2, far)] {
                    sums[i] = (common * y).mul_add(1. - shape, sums[i]);
                    sums[i + 1] = (common * y).mul_add(shape, sums[i + 1]);
                }
            }
        }
        sums
    };
    let mut result = [0.; 4];
    // Integrate over dx in units of the whole length, keeping the basis
    // of the unsplit lag interval. Resolve any leakage boundary layer first.
    let cutoff = if beta > 0. {
        (750. / beta).sqrt()
    } else {
        f64::INFINITY
    };
    if x0 >= cutoff {
        return Some(result);
    }
    let end = ((cutoff - x0) / dx).min(1.);
    let mut stack = vec![(0., end, 36)];
    while let Some((start, span, depth)) = stack.pop() {
        let high = rule(start, span, &GAUSS);
        let low = rule(start, span, &LOW);
        // The largest remote exponential is bounded by exp(-sqrt(beta))
        // since beta t + 1/(4t) >= sqrt(beta).
        if high.iter().zip(low).enumerate().all(|(i, (&h, l))| {
            let peak = if i < 2 {
                1.
            } else {
                (-beta.sqrt()).exp().max(1e-300)
            };
            (h - l).abs() <= (2e-15 * dx * span).mul_add(peak, 2e-12 * h.abs())
        }) {
            for i in 0..4 {
                result[i] += high[i];
            }
        } else {
            if depth == 0 {
                return None;
            }
            let half = 0.5 * span;
            stack.extend([(start, half, depth - 1), (start + half, half, depth - 1)]);
        }
    }
    Some(result)
}

// With one prescribed end, use the mixed Green function. Reflections
// alternate. Its remote transfer sech(q) is the normal derivative of
// the image series, q² = s + beta.
fn image_terms(t: f64, mixed: bool) -> [f64; 2] {
    let mut local = 1.;
    let mut remote = 0.;
    for n in 0..3 {
        let k = f64::from(n);
        let half = k + 0.5;
        let sign: f64 = if mixed && n % 2 == 1 { -1. } else { 1. };
        let far = (-(half * half) / t).exp();
        remote += if mixed {
            2. * sign * half * far / t
        } else {
            2. * far
        };
        local = f64::mul_add(
            if mixed { -2. * sign } else { 2. },
            (-(k + 1.).powi(2) / t).exp(),
            local,
        );
    }
    [local, remote]
}

fn mode(n: i32, beta: f64, mixed: bool) -> (f64, f64, f64) {
    let k = PI * (f64::from(n) + if mixed { 0.5 } else { 0. });
    let parity = if n % 2 == 0 { 1. } else { -1. };
    let gain = if n == 0 && !mixed { 1. } else { 2. };
    (
        k.mul_add(k, beta),
        gain,
        if mixed { parity * k } else { parity },
    )
}

fn modes(beta: f64, lo: f64, width: f64, mixed: bool) -> Coeff {
    let mut result = [0.; 4];
    for n in 0..=7 {
        let (rate, gain, sign) = mode(n, beta, mixed);
        let gain = gain * (-lo * rate).exp();
        let endpoints = integrate_mode(rate, width);
        for (i, y) in endpoints.into_iter().enumerate() {
            result[i] = gain.mul_add(y, result[i]);
            result[i + 2] = (sign * gain).mul_add(y, result[i + 2]);
        }
    }
    result
}
pub fn heat(beta: f64, time: f64, mixed: bool) -> [f64; 2] {
    if time < CROSS {
        let factor = (-beta * time).exp() / (PI * time).sqrt();
        if time <= IMAGE_UNDERFLOW {
            return [factor, 0.];
        }
        return image_terms(time, mixed).map(|v| factor * v);
    }
    let mut result = [0.; 2];
    for n in 0..8 {
        let (rate, gain, remote) = mode(n, beta, mixed);
        let value = gain * (-rate * time).exp();
        result[0] += value;
        result[1] = remote.mul_add(value, result[1]);
    }
    result
}

fn integrate_mode(rate: f64, width: f64) -> [f64; 2] {
    let x = width * rate;
    if x < 0.1 {
        let (mut a, mut b, mut term) = (0., 0., width);
        for j in 0..=12 {
            let m = f64::from(j + 1);
            b += term / (m + 1.);
            a += term / (m * (m + 1.));
            term *= -x / m;
        }
        [a, b]
    } else {
        let mean = -(-x).exp_m1() / x;
        [(1. - mean) / rate, (mean - (-x).exp()) / rate]
    }
}

// From lag 1/8 onward the first omitted normalized mode has magnitude
// 2 exp(-8 pi^2). Keep only the recent history in full.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Modes([[f64; 4]; 8]);

impl Modes {
    pub fn advance(
        mut self,
        beta: f64,
        width: f64,
        start: [f64; 4],
        end: [f64; 4],
        mixed: bool,
    ) -> Option<Self> {
        for (n, state) in (0..8).zip(&mut self.0) {
            let (rate, _, _) = mode(n, beta, mixed);
            let decay = (-rate * width).exp();
            let [near, far] = integrate_mode(rate, width);
            for i in 0..4 {
                state[i] = decay.mul_add(state[i], near.mul_add(end[i], far * start[i]));
                if !state[i].is_finite() {
                    return None;
                }
            }
        }
        Some(self)
    }
    pub fn accumulate(self, beta: f64, lag: f64, sign: [f64; 2], mixed: bool, rhs: &mut [f64; 2]) {
        for (n, state) in (0..8).zip(self.0) {
            let (rate, gain, remote) = mode(n, beta, mixed);
            let gain = gain * (-lag * rate).exp();
            for i in 0..2 {
                rhs[i] = gain.mul_add((remote * sign[i]).mul_add(state[3 - i], state[i]), rhs[i]);
            }
        }
    }

    pub fn impulse(&mut self, delta: [f64; 2], mixed: bool) -> Result<(), crate::Error> {
        for state in &mut self.0 {
            for i in 0..2 {
                state[i] += delta[i];
                if !mixed {
                    state[2 + i] += delta[i];
                }
                if !state[i].is_finite() || !state[2 + i].is_finite() {
                    return Err(crate::Error::NonFinite);
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{Modes, weights};
    #[test]
    fn old_segments_match_direct_convolution() -> Result<(), crate::Error> {
        let mut worst = 0_f64;
        for mixed in [false, true] {
            for beta in [0., 1e-6, 0.2, 12., 300.] {
                let mut prefix = Modes::default();
                let mut t = 0.;
                let mut segments = Vec::new();
                for k in 1..=240 {
                    let x = f64::from(k);
                    let width = 0.002 * (1.01 + x.sin());
                    let start = [x.sin(), x.cos(), x.sin(), x.cos()];
                    let end = [
                        (0.7 * x).cos(),
                        (0.2 * x).sin(),
                        (0.7 * x).cos(),
                        (0.2 * x).sin(),
                    ];
                    t += width;
                    segments.push((t, width, start, end));
                    prefix = prefix
                        .advance(beta, width, start, end, mixed)
                        .ok_or(crate::Error::NonFinite)?;
                }
                for lag in [0.125, 0.5, 1., 100.] {
                    for sign in [-1., 1.] {
                        let mut fast = [0.; 2];
                        prefix.accumulate(beta, lag, [sign; 2], mixed, &mut fast);
                        let mut exact = [0.; 2];
                        for &(end, width, p, q) in &segments {
                            let [local0, local1, remote0, remote1] =
                                weights(beta, lag + (t - end), width, mixed)
                                    .ok_or(crate::Error::NonFinite)?;
                            for i in 0..2 {
                                let local = local0.mul_add(q[i], local1 * p[i]);
                                let remote = remote0.mul_add(q[1 - i], remote1 * p[1 - i]);
                                exact[i] += sign.mul_add(remote, local);
                            }
                        }
                        for i in 0..2 {
                            worst = worst.max((fast[i] - exact[i]).abs());
                        }
                    }
                }
            }
        }
        println!("160 prefix terms worst {worst:e}");
        assert!(worst < 5e-14);
        Ok(())
    }
}
