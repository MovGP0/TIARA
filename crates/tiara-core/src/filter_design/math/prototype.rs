//! Odd-order, unity-DC prototypes for equal source and load resistances.
//! Each zero represents the conjugate pair ±jω. The pass edge is ω = 1.
use super::ripple;
use std::f64::consts::{FRAC_PI_2, PI};

#[cfg(test)]
mod tests;

#[derive(Debug)]
pub(super) struct Prototype {
    pub poles: Vec<(f64, f64)>,
    pub zeros: Vec<f64>,
}

// The stored pole (a,b) is at −a + jb.
impl Prototype {
    fn new(real: f64) -> Self {
        Self {
            poles: vec![(real, 0.)],
            zeros: vec![],
        }
    }

    fn pair(&mut self, decay: f64, offset: f64, zero: f64) {
        self.poles.extend([(decay, offset), (decay, -offset)]);
        self.zeros.push(zero);
    }
}

pub(super) fn prototype(
    elliptic: bool,
    ratio: f64,
    pass_db: f64,
    stop_db: f64,
) -> Result<Prototype, String> {
    let pass = ripple(pass_db);
    let stop = ripple(stop_db);
    let selectivity = pass / stop;
    if !(0. < selectivity && selectivity < 1. && ratio.is_finite() && ratio > 1.) {
        return Err("The attenuation or frequency limits cannot be resolved.".into());
    }
    let required = if elliptic {
        period_ratio(selectivity) / period_ratio(ratio.recip())
    } else {
        selectivity.recip().acosh() / ratio.acosh()
    };
    let order = (1_u32..=9).step_by(2).find(|&n| required <= f64::from(n) + 1e-12)
        .ok_or("The required matched prototype order exceeds 9. Widen the transition or reduce stop attenuation.")?;
    let result = if order == 1 {
        Prototype::new(pass.recip())
    } else if elliptic {
        cauer(order, pass, selectivity)
    } else {
        inverse_chebyshev(order, pass, ratio)
    };
    if result
        .poles
        .iter()
        .all(|&(a, b)| a.is_finite() && a > 0. && b.is_finite())
        && result.zeros.iter().all(|&z| z.is_finite() && z > 1.)
    {
        Ok(result)
    } else {
        Err("The filter poles or transmission zeros cannot be resolved.".into())
    }
}

// Invert the Chebyshev ellipse. Use T_n(edge) to retain the specified
// pass attenuation at 1 and gain extra stop rejection on rounding up.
fn inverse_chebyshev(order: u32, pass: f64, edge: f64) -> Prototype {
    let n = f64::from(order);
    let stop = pass * (n * edge.acosh()).cosh();
    let shift = stop.asinh() / n;
    let mut result = Prototype::new(edge / shift.sinh());
    for i in 1..=order / 2 {
        let (sin, cos) = (PI * f64::from(i) / n).sin_cos();
        let re = shift.sinh() * cos;
        let im = shift.cosh() * sin;
        let scale = edge / re.mul_add(re, im * im);
        result.pair(re * scale, im * scale, edge / sin);
    }
    result
}

fn complement(k: f64) -> f64 {
    ((1. - k) * (1. + k)).sqrt()
}

// K'(k) / K(k), using K(k) = π/(2 AGM(1,k')). Keep k directly for
// tiny ripple factors where computing 1 − k² loses all its low bits.
fn period_ratio(k: f64) -> f64 {
    fn mean(mut b: f64) -> f64 {
        let mut a = 1_f64;
        for _ in 0..24 {
            if a - b <= f64::EPSILON * a {
                break;
            }
            (a, b) = (a.midpoint(b), (a * b).sqrt());
        }
        a
    }
    mean(complement(k)) / mean(k)
}

// Invert the period ratio via the elliptic nome and theta constants.
// Choose the smaller modulus so q ≤ exp(−π). The first omitted term
// in the numerator is q^12, below double precision (DLMF §20.9).
fn moduli(ratio: f64) -> (f64, f64) {
    let q = (-PI * ratio.max(ratio.recip())).exp();
    let numerator = q.mul_add(q, 1.) + q.powi(6);
    let denominator = 2_f64.mul_add(q + q.powi(4) + q.powi(9), 1.);
    let small = 4. * q.sqrt() * (numerator / denominator).powi(2);
    if ratio >= 1. {
        (small, complement(small))
    } else {
        (complement(small), small)
    }
}

// sn, cn, dn at fraction t of the real quarter period. The descending
// Landen transformation preserves this fraction (DLMF §22.7).
fn jacobi(t: f64, complementary: f64) -> (f64, f64, f64) {
    if complementary <= 0. {
        return (f64::NAN, f64::NAN, f64::NAN);
    }
    let child = (1. - complementary) / (1. + complementary);
    if child <= f64::EPSILON {
        let (sin, cos) = (FRAC_PI_2 * t).sin_cos();
        return (sin, cos, 1.);
    }
    let child_complement = 2. * complementary.sqrt() / (1. + complementary);
    let (s, c, d) = jacobi(t, child_complement);
    let divisor = child.mul_add(s * s, 1.);
    let sn = (1. + child) * s / divisor;
    let cn = c * d / divisor;
    (sn, cn, cn.hypot(complementary * sn))
}

fn cauer(order: u32, pass: f64, selectivity: f64) -> Prototype {
    // The degree equation K'(k)/K(k) = K'(k₁)/(n K(k₁)) gives k,
    // the reciprocal stop edge. Shift roots off the imaginary axis
    // using the unique v satisfying sc(v K'(k₁), k₁') = 1/ε_pass.
    let n = f64::from(order);
    let (k, complementary) = moduli(period_ratio(selectivity) / n);
    let (mut low, mut high) = (0_f64, 1_f64);
    // At 300 dB, v can be about 2⁻⁵⁰. Allow another full mantissa.
    for _ in 0..108 {
        let mid = low.midpoint(high);
        if mid <= low || mid >= high {
            break;
        }
        let (sn, cn, _) = jacobi(mid, selectivity);
        if pass * sn < cn {
            low = mid;
        } else {
            high = mid;
        }
    }
    let (sv, cv, dv) = jacobi(low.midpoint(high), k);
    let mut result = Prototype::new(sv / cv);
    for i in 1..=order / 2 {
        let (sn, cn, dn) = jacobi(2. * f64::from(i) / n, complementary);
        // 1 − d² sv² written as a sum to avoid cancellation.
        let divisor = cv.mul_add(cv, (k * sn * sv).powi(2));
        result.pair(
            cn * dn * sv * cv / divisor,
            sn * dv / divisor,
            (k * sn).recip(),
        );
    }
    result
}
