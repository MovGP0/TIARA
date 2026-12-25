//! Causal tails in units of flight time for a uniform line.
//! a = T R/L and b = T G/C. With m = (a+b)/2, d = |a-b|/2,
//! K = sqrt((s+m-d)/(s+m+d)), H = exp(-sqrt((s+m)^2 - d^2)).
//! K has a unit direct term. H and HK have a front exp(-m) at t=1.

#[derive(Debug, Clone, Copy)]
pub struct Kernels {
    slow: f64,
    d: f64,
}

impl Kernels {
    pub fn from_rates(a: f64, b: f64) -> Self {
        Self {
            slow: a.min(b),
            d: (a - b).abs() * 0.5,
        }
    }
    pub fn front(self) -> f64 {
        (-(self.slow + self.d)).exp()
    }

    pub fn local(self, t: f64) -> f64 {
        let (_, diff) = scaled(self.d * t);
        -self.d * diff * (-self.slow * t).exp()
    }

    // t is measured from launch. Integrate the jump separately.
    pub fn remote(self, t: f64) -> [f64; 2] {
        if t < 1. {
            return [0.; 2];
        }
        let r = (t - 1.).sqrt() * (t + 1.).sqrt();
        // gap = t-r. Avoid both cancellation and forming t^2.
        let gap = 1. / (t + r);
        let x = self.d * r;
        let (ratio, diff) = scaled(x);
        let attenuation = (-self.slow).mul_add(t, -self.d * gap).exp();
        let factor = self.d * attenuation;
        let h = self.d * ratio;
        [factor * h, factor * gap.mul_add(h, -diff)]
    }
}

// Return exp(-x) times [I1(x)/x, I0(x)-I1(x)]. The second quantity is
// order x^(-3/2) for large x. Form its asymptotic series directly.
fn scaled(x: f64) -> (f64, f64) {
    if x < 20. {
        let q = (0.25 * x) * x;
        let (mut term, mut i0, mut ratio) = (1_f64, 1_f64, 0.5_f64);
        for k in 1..=64 {
            let k = f64::from(k);
            term *= q / (k * k);
            i0 += term;
            ratio += term / (2. * (k + 1.));
            if term <= i0 * f64::EPSILON {
                break;
            }
        }
        let e = (-x).exp();
        return (ratio * e, (-x).mul_add(ratio, i0) * e);
    }
    let (mut term, mut i1, mut diff) = (1_f64, 1_f64, 0_f64);
    for j in 1..=40 {
        let j = f64::from(j);
        let odd = 2_f64.mul_add(j, -1.);
        term *= (odd * odd / (8. * j)) / x;
        // I1 coefficient relative to I0 is -(2j+1)/(2j-1).
        i1 = ((odd + 2.) / odd).mul_add(-term, i1);
        diff = (4. * j / odd).mul_add(term, diff);
        if term <= diff * f64::EPSILON {
            break;
        }
    }
    let scale = 1. / (std::f64::consts::TAU.sqrt() * x.sqrt());
    (scale * i1 / x, scale * diff)
}
// Unit-interval interpolation against the near and far endpoint basis.
// The remote interval starts at the front. Instantaneous terms are separate.
const GAUSS: [[f64; 2]; 4] = [
    [0.183_434_642_495_649_8, 0.362_683_783_378_362],
    [0.525_532_409_916_329, 0.313_706_645_877_887_3],
    [0.796_666_477_413_626_7, 0.222_381_034_453_374_5],
    [0.960_289_856_497_536_3, 0.101_228_536_290_376_3],
];
const LOW: [[f64; 2]; 2] = [
    [0.339_981_043_584_856_26, 0.652_145_154_862_546_1],
    [0.861_136_311_594_052_6, 0.347_854_845_137_453_85],
];

impl Kernels {
    pub fn implicit(self, width: f64) -> Option<(f64, f64)> {
        if self.slow == 0. {
            // Integral from 0 to x of exp(-z) I0(z) is
            // x exp(-x) [I0(x)+I1(x)]. No loss from 1 + near cancellation.
            let x = self.d * width;
            let (ratio, diff) = scaled(x);
            let one = x * ratio;
            return Some((2_f64.mul_add(one, diff), -one));
        }
        let [near, far, _, _] = self.weights(false, 0., width)?;
        if near > -0.5 {
            return Some((1. + near, far));
        }
        // F(t)=exp(-mt) I0(dt). K_tail=F'+slow*F.
        // Integrate by parts so the unit direct term cancels analytically.
        let [a, b, c, _] = self.integrate(
            |t| {
                let x = self.d * t;
                let (ratio, diff) = scaled(x);
                let f = x.mul_add(ratio, diff) * (-self.slow * t).exp();
                [f / width, self.slow * f]
            },
            0.,
            width,
            80,
        )?;
        Some((a + b + c, far))
    }
    fn span(f: impl Fn(f64) -> [f64; 2], lo: f64, width: f64, rule: &[[f64; 2]]) -> [f64; 4] {
        let mut sums = [0.; 4];
        for &[x, w] in rule {
            for s in [-x, x] {
                let fraction = f64::midpoint(1., s);
                let lag = width.mul_add(fraction, lo);
                let [h, j] = f(lag);
                let coeff = 0.5 * width * w;
                for (i, y) in [(0, h), (2, j)] {
                    let scaled = y * coeff;
                    sums[i] = scaled.mul_add(1. - fraction, sums[i]);
                    sums[i + 1] = scaled.mul_add(fraction, sums[i + 1]);
                }
            }
        }
        sums
    }
    pub fn weights(self, remote: bool, lo: f64, width: f64) -> Option<[f64; 4]> {
        if !lo.is_finite() || !width.is_normal() || width <= 0. || lo < 0. {
            return None;
        }
        self.integrate(
            |t| {
                if remote {
                    self.remote(1. + t)
                } else {
                    [self.local(t), 0.]
                }
            },
            lo,
            width,
            80,
        )
    }
    fn integrate(
        self,
        f: impl Fn(f64) -> [f64; 2] + Copy,
        lo: f64,
        width: f64,
        depth: u32,
    ) -> Option<[f64; 4]> {
        // Keep a narrow near-origin layer from falling between quadrature nodes.
        if width <= lo + 1. / (self.slow + self.d) {
            let hi = Self::span(f, lo, width, &GAUSS);
            let low = Self::span(f, lo, width, &LOW);
            if hi
                .iter()
                .zip(low)
                .all(|(&a, b)| a.is_finite() && (a - b).abs() <= 2e-11_f64.mul_add(a.abs(), 2e-15))
            {
                return Some(hi);
            }
        }
        if depth == 0 {
            return None;
        }
        let h = 0.5 * width;
        let l = self.integrate(f, lo, h, depth - 1)?;
        let r = self.integrate(f, lo + h, h, depth - 1)?;
        let mut result = [0.; 4];
        for i in [0, 2] {
            let mid = l[i + 1].midpoint(r[i]);
            result[i] = l[i] + mid;
            result[i + 1] = r[i + 1] + mid;
        }
        Some(result)
    }
}

#[cfg(test)]
mod tests {
    use super::Kernels;
    use crate::Error;

    // Integrating a linear basis gives the transform and its negative
    // derivative at s=0. Include the delayed delta in both moments.
    #[test]
    fn impulse_mass_and_first_moment_match_the_line_equations() -> Result<(), Error> {
        for (fast, slow) in [(1.01_f64, 1.), (4., 0.25), (1000., 0.001), (1e8, 1.)] {
            let model = Kernels::from_rates(fast, slow);
            let root = (fast * slow).sqrt();
            let gain = (-root).exp();
            let impedance = (slow / fast).sqrt();
            let delay = fast.midpoint(slow) / root;
            let slope = 0.5 * impedance * (slow.recip() - fast.recip());
            let mut mass = [1., model.front(), model.front()];
            let mut first = [0., model.front(), model.front()];
            let mut lo = 0.;
            let mut width = 1. / fast;
            for _ in 0..64 {
                if lo >= 64. / slow {
                    break;
                }
                let [k0, k1, _, _] = model.weights(false, lo, width).ok_or(Error::NonFinite)?;
                let [h0, h1, hk0, hk1] = model.weights(true, lo, width).ok_or(Error::NonFinite)?;
                for (i, (near, far)) in [(k0, k1), (h0, h1), (hk0, hk1)].into_iter().enumerate() {
                    let start = if i == 0 { lo } else { 1. + lo };
                    mass[i] += near + far;
                    first[i] += start.mul_add(near, (start + width) * far);
                }
                lo += width;
                width *= 2.;
            }
            let expected = [impedance, gain, gain * impedance];
            let moments = [
                -slope,
                gain * delay,
                gain * delay.mul_add(impedance, -slope),
            ];
            for i in 0..3 {
                assert!(
                    (mass[i] - expected[i]).abs() < 1e-12,
                    "{fast} {slow} {i} {mass:?}"
                );
                assert!(
                    (first[i] - moments[i]).abs() < 1e-11 * (1. + moments[i].abs()),
                    "{fast} {slow} {i} {first:?} {moments:?}"
                );
            }
        }
        Ok(())
    }

    #[test]
    fn large_rate_self_weight_survives_near_cancellation() -> Result<(), Error> {
        let model = Kernels::from_rates(1e18, 0.);
        let (near, far) = model.implicit(1.).ok_or(Error::NonFinite)?;
        // For x=5e17 the next relative asymptotic term is below machine epsilon.
        let leading = 1. / (std::f64::consts::PI * 1e18).sqrt();
        assert!((near / leading - 2.).abs() < 1e-14);
        assert!((far / leading + 1.).abs() < 1e-14);
        Ok(())
    }
}
