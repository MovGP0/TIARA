//! One-sided thermal noise of a reciprocal two-port at uniform temperature.
//! For equations A V + B I = e, the noise covariance divided by 4 k T
//! is -(A B† + B A†)/2. This is the usual Hermitian resistance law
//! transformed into the actual branch equations, valid also at zero Z or Y.
use super::{Basis, C, Error, Rlgc};

impl Rlgc {
    /// Output density per sqrt(4 k T) for the two adjoint branch coefficients.
    pub(crate) fn thermal_gain(self, omega: f64, [p, q]: [C; 2]) -> Result<f64, Error> {
        let gain = match self.basis(omega)? {
            Basis::Modes { z, y, theta } => {
                // These rows are even and odd. Symmetry cancels their cross
                // term. Integrating series and shunt losses along the line
                // avoids subtracting reactive powers near a resonance.
                let (cosh, sinhc) = rms_shapes(theta);
                let r = z.re.sqrt();
                let g = y.re.sqrt();
                let even = (g * cosh).hypot(r * (sinhc * y.norm()));
                let odd = (r * cosh).hypot(g * (sinhc * z.norm()));
                (p.norm() * even).hypot(q.norm() * odd)
            }
            Basis::Waves { impedance, wave } => {
                // The two incident waves have equal variance and a real
                // covariance. Diagonalize before projecting the sensitivities.
                let variance = impedance.re * (1. - wave.norm_sqr());
                let cross = -2. * wave.im * impedance.im;
                let even = variance.midpoint(cross).sqrt();
                let odd = variance.midpoint(-cross).sqrt();
                ((p + q).norm() * even).hypot((p - q).norm() * odd)
            }
        };
        if gain.is_finite() {
            Ok(gain)
        } else {
            Err(Error::NonFinite)
        }
    }
}

// RMS of cosh(theta*x) and sinh(theta*x)/theta over -1/2 <= x <= 1/2.
// Their mean squares are (sinhc(a) ± sinc(b))/2 with the latter divided
// by |theta|². Expand the difference at zero to retain the 1/12 limit.
fn rms_shapes(theta: C) -> (f64, f64) {
    let (a, b) = (theta.re, theta.im);
    let hyperbolic = if a == 0. { 1. } else { a.sinh() / a };
    let circular = if b == 0. { 1. } else { b.sin() / b };
    let magnitude = theta.norm();
    let odd = if magnitude < 0.02 {
        let (u, v) = (a * a, b * b);
        ((1. + (u - v) / 20. + (u.mul_add(u - v, v * v)) / 840.) / 12.).sqrt()
    } else {
        hyperbolic.midpoint(-circular).sqrt() / magnitude
    };
    (hyperbolic.midpoint(circular).sqrt(), odd)
}
