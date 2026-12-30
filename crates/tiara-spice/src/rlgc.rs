//! Uniform distributed lines. Both port currents point into the line.
use crate::{Complex64 as C, Error};

/// Per-unit-length parameters of a passive, uniform transmission line.
/// The length unit must agree across all five fields.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rlgc {
    /// Series resistance in ohms per unit length.
    pub resistance: f64,
    /// Series inductance in henries per unit length.
    pub inductance: f64,
    /// Shunt conductance in siemens per unit length.
    pub conductance: f64,
    /// Shunt capacitance in farads per unit length.
    pub capacitance: f64,
    /// Physical length in the same units.
    pub length: f64,
}

impl Rlgc {
    /// Check per-unit values, length and representability of the totals.
    #[must_use]
    pub fn is_valid(self) -> bool {
        let parameters = [
            self.resistance,
            self.inductance,
            self.conductance,
            self.capacitance,
        ];
        self.length > 0.
            && self.length.is_finite()
            && parameters.iter().any(|&v| v > 0.)
            && parameters.into_iter().all(|v| {
                v >= 0.
                    && v.is_finite()
                    && (v == 0. || (v * self.length > 0. && (v * self.length).is_finite()))
            })
    }

    /// One-way wave parameters and amplitude ratio for a distortionless line.
    /// Requires positive L and C with R/L = G/C, including the lossless case.
    /// Other parameter combinations need a different time-domain model.
    #[must_use]
    pub fn distortionless(self, far: [&str; 2]) -> Option<(crate::TransmissionLine<'_>, f64)> {
        if !self.is_valid() || self.inductance == 0. || self.capacitance == 0. {
            return None;
        }
        // Compare sqrt(R*C) and sqrt(G*L) without overflowing either product.
        // Allow only roundoff at the scale of these terms, even for small losses.
        let rc = self.resistance.sqrt() * self.capacitance.sqrt();
        let gl = self.conductance.sqrt() * self.inductance.sqrt();
        if (self.resistance == 0.) != (self.conductance == 0.)
            || (self.resistance > 0. && (!rc.is_normal() || !gl.is_normal()))
            || (rc - gl).abs() > 8. * f64::EPSILON * rc.max(gl)
        {
            return None;
        }
        let total = |v: f64| (v * self.length).sqrt();
        let line = crate::TransmissionLine {
            far,
            impedance: self.inductance.sqrt() / self.capacitance.sqrt(),
            delay: total(self.inductance) * total(self.capacitance),
        };
        let loss = total(self.resistance) * total(self.conductance);
        line.valid().then(|| (line, (-loss).exp()))
    }

    fn basis(self, omega: f64) -> Result<Basis, Error> {
        let z = C::new(
            self.resistance * self.length,
            self.inductance * self.length * omega,
        );
        let y = C::new(
            self.conductance * self.length,
            self.capacitance * self.length * omega,
        );
        if !z.is_finite() || !y.is_finite() {
            return Err(Error::NonFinite);
        }
        let theta = propagation(z, y);
        if !theta.is_finite() {
            return Err(Error::NonFinite);
        }
        Ok(if theta.re > 1. {
            // Modal equations lose cross-coupling to cancellation on a long
            // line. Keep even very small transmissions explicitly instead.
            Basis::Waves {
                impedance: z.fdiv(theta),
                wave: (-theta).exp(),
            }
        } else {
            Basis::Modes { z, y, theta }
        })
    }

    // Each row multiplies [V1, I1, V2, I2] and has zero right-hand side.
    pub(crate) fn rows(self, omega: f64) -> Result<[[C; 4]; 2], Error> {
        let rows = match self.basis(omega)? {
            Basis::Waves { impedance, wave } => [
                [C::ONE, -impedance, -wave, -wave * impedance],
                [-wave, -wave * impedance, C::ONE, -impedance],
            ],
            Basis::Modes { z, y, theta } => {
                // At theta=0 these give I1+I2=Y V and V1-V2=Z I for a
                // pure shunt or series impedance without dividing by Z or Y.
                let (c, k) = modal(theta);
                [[-k * y, c, -k * y, c], [c, -k * z, -c, k * z]]
            }
        };
        if rows.iter().flatten().all(|v| v.is_finite()) {
            Ok(rows)
        } else {
            Err(Error::NonFinite)
        }
    }
}

// The two noise sensitivities refer to the same branch equations as the stamp.
enum Basis {
    Waves { impedance: C, wave: C },
    Modes { z: C, y: C, theta: C },
}

pub mod diffusion;
pub mod dispersive;
mod lumped;
mod noise;
mod projection;
pub use lumped::LumpedLine;

// Passive square root of z*y. Computing the magnitude from separate
// square roots avoids overflow of the product. Compute attenuation
// from the complementary angles to retain small losses near jω.
fn propagation(z: C, y: C) -> C {
    let magnitude = z.norm().sqrt() * y.norm().sqrt();
    let loss = z.re.atan2(z.im).midpoint(y.re.atan2(y.im));
    let phase = z.arg().midpoint(y.arg());
    C::new(magnitude * loss.sin(), magnitude * phase.sin())
}

fn modal(theta: C) -> (C, C) {
    // At exact lossless half wavelengths a rounded sin(π) would
    // manufacture a unique solution for a singular open circuit.
    if theta.re == 0. && theta.im != 0. {
        let half = theta.im / std::f64::consts::PI;
        let n = half.round();
        if n > 0. && n < 1e12 && (half - n).abs() <= 2. * f64::EPSILON * half {
            return if n % 2. == 0. {
                (C::ONE, C::ZERO)
            } else {
                (C::ZERO, C::I.fdiv(theta))
            };
        }
    }
    let x = theta * 0.5;
    let k = if theta.norm() < 1e-5 {
        C::from(0.5) + theta * theta / 48.
    } else {
        x.sinh().fdiv(theta)
    };
    (x.cosh(), k)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_frequency_limits_keep_the_series_and_shunt_laws() -> Result<(), Error> {
        let line = Rlgc {
            length: 2.,
            capacitance: 1e-9,
            ..Rlgc::default()
        };
        assert!(line.is_valid());
        let series = Rlgc {
            resistance: 20.,
            ..line
        }
        .rows(0.)?;
        let shunt = Rlgc {
            conductance: 0.5,
            ..line
        }
        .rows(0.)?;
        assert_eq!(series[0], [0., 1., 0., 1.].map(C::from));
        assert_eq!(series[1], [1., -20., -1., 20.].map(C::from));
        assert_eq!(shunt[0], [-0.5, 1., -0.5, 1.].map(C::from));
        assert_eq!(shunt[1], [1., 0., -1., 0.].map(C::from));
        Ok(())
    }

    #[test]
    fn attenuation_survives_near_a_resonance_and_over_long_distances() -> Result<(), Error> {
        for loss in [1e-20, 1e-10, 0.5, 1., 50., 1000.] {
            let line = Rlgc {
                resistance: 50. * loss,
                inductance: 50.,
                conductance: loss / 50.,
                capacitance: 1. / 50.,
                length: 1.,
            };
            let rows = line.rows(std::f64::consts::PI)?;
            if loss <= 0.5 {
                // Imaginary part of cosh(loss/2+jπ/2) is sinh(loss/2).
                assert!((rows[0][1].im / (loss * 0.5).sinh() - 1.).abs() < 1e-13);
            } else if loss >= 50. {
                let transfer = (-loss).exp();
                assert!((rows[0][2] - transfer).norm() <= 1e-13 * transfer);
            }
        }
        Ok(())
    }
}
