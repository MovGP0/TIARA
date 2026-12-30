//! Lossless coupled transmission lines in a power-preserving modal basis.
//!
//! The same real transformation applies at both ends of a uniform line.
//! Each mode can use an independent [`crate::TransmissionLine`], including
//! its ordinary incident-wave history and delay boundaries.

use std::fmt;

/// One traveling wave channel of a multiconductor line.
#[derive(Clone, Debug, PartialEq)]
pub struct Mode {
    /// Characteristic impedance in ohms for this voltage normalization.
    pub impedance: f64,
    /// One-way propagation time in seconds.
    pub delay: f64,
    /// Unit row of the modal voltage transformation W. For physical voltages
    /// relative to the port return, `V_modal = W V`. Apply the transpose to
    /// currents entering the line, `I = Wᵀ I_modal`, so Vᵀ I is invariant.
    pub weights: Vec<f64>,
}

/// A coupled line has no usable passive modal representation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Inductance,
    Capacitance,
    Length,
    IllConditioned,
}

impl Error {
    /// Model parameter to highlight in the source.
    #[must_use]
    pub const fn field(&self) -> &'static str {
        match self {
            Self::Inductance | Self::IllConditioned => "L",
            Self::Capacitance => "C",
            Self::Length => "LENGTH",
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Inductance | Self::Capacitance => write!(
                f,
                "CPL {} requires a finite, positive definite triangular matrix of matching size for 1 to 8 conductors.",
                self.field()
            ),
            Self::Length => {
                f.write_str("CPL length must give a positive finite delay for every mode.")
            }
            Self::IllConditioned => {
                f.write_str("CPL L and C do not yield numerically stable transmission modes.")
            }
        }
    }
}

impl std::error::Error for Error {}

/// Resolve the modes of a uniform lossless line with one to eight conductors.
///
/// Supply symmetric inductance and Maxwell capacitance matrices per unit length
/// in H and F, packed by upper rows (11, 12, 13, 22, 23, 33 for three wires).
/// Use the same length unit for both matrices and the line length.
/// Mode order and polarity have no physical significance.
///
/// # Errors
/// Rejects invalid matrix dimensions, nonfinite or non-positive-definite
/// matrices, ill-conditioned modes and unrepresentable impedances or delays.
pub fn modes(inductance: &[f64], capacitance: &[f64], length: f64) -> Result<Vec<Mode>, Error> {
    if !length.is_finite() || length <= 0. {
        return Err(Error::Length);
    }
    let n = (1..=8)
        .find(|n| n * (n + 1) / 2 == inductance.len())
        .ok_or(Error::Inductance)?;
    if capacitance.len() != inductance.len() {
        return Err(Error::Capacitance);
    }
    // For normalized L = Aᵀ A and C = Bᵀ B, rotate rows of B until
    // (B Aᵀ)(B Aᵀ)ᵀ = B L Bᵀ is diagonal. This avoids forming the
    // nonsymmetric product L C or inverting either matrix.
    let (a, root_l) = factor(inductance, n, Error::Inductance)?;
    let (mut b, root_c) = factor(capacitance, n, Error::Capacitance)?;
    let mut product: Vec<Vec<f64>> = b
        .iter()
        .map(|row| a.iter().map(|other| dot(row, other)).collect())
        .collect();
    orthogonalize(&mut product, &mut b)?;
    b.into_iter()
        .zip(product)
        .map(|(mut weights, row)| {
            // Unit voltage rows give modal C = |b|² and L = |row|² / |b|²
            // before restoring the separate physical scales.
            let capacitance = dot(&weights, &weights);
            let slowness = dot(&row, &row).sqrt();
            let impedance = (root_l / root_c) * (slowness / capacitance);
            if !impedance.is_finite() || impedance <= 0. || !impedance.recip().is_finite() {
                return Err(Error::IllConditioned);
            }
            let delay = root_l * root_c * slowness * length;
            if !delay.is_finite() || delay <= 0. {
                return Err(Error::Length);
            }
            let norm = capacitance.sqrt();
            for weight in &mut weights {
                *weight /= norm;
            }
            Ok(Mode {
                impedance,
                delay,
                weights,
            })
        })
        .collect()
}

fn dot(left: &[f64], right: &[f64]) -> f64 {
    left.iter()
        .zip(right)
        .fold(0., |sum, (x, y)| x.mul_add(*y, sum))
}

// Upper Cholesky factor. Test pivots relative to the matrix's scale so
// changing the unit of length cannot mask a negative energy direction.
fn factor(values: &[f64], n: usize, error: Error) -> Result<(Vec<Vec<f64>>, f64), Error> {
    let scale = values.iter().copied().fold(0., f64::max);
    if scale <= 0. || !values.iter().all(|v| v.is_finite() && v.abs() <= scale) {
        return Err(error);
    }
    let mut upper = vec![vec![0.0_f64; n]; n];
    let mut index = 0;
    for i in 0..n {
        for j in i..n {
            let mut residual = values[index] / scale;
            index += 1;
            for row in &upper[..i] {
                residual = (-row[i]).mul_add(row[j], residual);
            }
            if i == j {
                if !residual.is_finite() || residual <= 128. * f64::EPSILON {
                    return Err(error);
                }
                upper[i][i] = residual.sqrt();
            } else {
                upper[i][j] = residual / upper[i][i];
            }
        }
    }
    Ok((upper, scale.sqrt()))
}

// One-sided cyclic Jacobi. Rotate the two rows together even for equal
// self energies. A relative test keeps slow and fast channels independent.
fn orthogonalize(product: &mut [Vec<f64>], basis: &mut [Vec<f64>]) -> Result<(), Error> {
    for _ in 0..32 {
        let mut converged = true;
        for i in 0..product.len() {
            for j in i + 1..product.len() {
                let left = dot(&product[i], &product[i]);
                let right = dot(&product[j], &product[j]);
                let cross = dot(&product[i], &product[j]);
                if cross.abs() <= 8. * f64::EPSILON * (left * right).sqrt() {
                    continue;
                }
                converged = false;
                let d = (left - right) / 2.;
                let tangent = cross / (d + d.hypot(cross).copysign(d));
                let cosine = 1.0_f64.hypot(tangent).recip();
                let sine = tangent * cosine;
                for matrix in [&mut *product, &mut *basis] {
                    let (first, rest) = matrix.split_at_mut(j);
                    for (x, y) in first[i].iter_mut().zip(&mut rest[0]) {
                        (*x, *y) = (
                            cosine.mul_add(*x, sine * *y),
                            cosine.mul_add(*y, -sine * *x),
                        );
                    }
                }
            }
        }
        if converged {
            return Ok(());
        }
    }
    Err(Error::IllConditioned)
}

#[cfg(test)]
mod tests {
    use super::{Error, modes};

    fn close(actual: f64, expected: f64, scale: f64) {
        assert!(
            (actual - expected).abs() <= 1e-13 * scale,
            "{actual} != {expected}"
        );
    }

    #[test]
    fn exchange_symmetric_pair_has_even_and_odd_traveling_waves() -> Result<(), Error> {
        let pair = modes(&[400e-9, 100e-9, 400e-9], &[100e-12, -10e-12, 100e-12], 2.)?;
        let mut parity = 0;
        for wave in pair {
            let sign = (wave.weights[0] * wave.weights[1]).signum();
            parity += if sign > 0. { 1 } else { -1 };
            for weight in wave.weights {
                close(weight.abs(), std::f64::consts::FRAC_1_SQRT_2, 1.);
            }
            let inductance = sign.mul_add(100., 400.) * 1e-9;
            let capacitance = sign.mul_add(-10., 100.) * 1e-12;
            close(wave.impedance, (inductance / capacitance).sqrt(), 100.);
            close(wave.delay, 2. * (inductance * capacitance).sqrt(), 1e-8);
        }
        assert_eq!(parity, 0);
        Ok(())
    }

    #[test]
    fn independent_wires_keep_their_own_impedances_and_delays() -> Result<(), Error> {
        let lines = modes(
            &[250e-9, 0., 0., 500e-9, 0., 1e-6],
            &[100e-12, 0., 0., 50e-12, 0., 100e-12],
            1.,
        )?;
        for (i, wave) in lines.iter().enumerate() {
            let mut identity = vec![0.; 3];
            identity[i] = 1.;
            assert_eq!(wave.weights, identity);
            close(wave.impedance, [50., 100., 100.][i], 100.);
            close(wave.delay, [5e-9, 5e-9, 10e-9][i], 1e-8);
        }
        Ok(())
    }

    #[test]
    fn distinct_noncommuting_matrices_recover_both_energy_forms() -> Result<(), Error> {
        let inductance = [[7., 1., -2.], [1., 5., 0.5], [-2., 0.5, 6.]];
        let capacitance = [[3., -0.75, -1.], [-0.75, 4., -1.5], [-1., -1.5, 5.]];
        let length = 0.25;
        let lines = modes(
            &[7., 1., -2., 5., 0.5, 6.],
            &[3., -0.75, -1., 4., -1.5, 5.],
            length,
        )?;
        // Magnetic energy in modal currents and electric energy in physical
        // voltages must agree for every pair of unit excitations.
        for (i, a) in lines.iter().enumerate() {
            for (j, b) in lines.iter().enumerate() {
                let mut magnetic = 0.;
                for (p, row) in inductance.iter().enumerate() {
                    for (q, entry) in row.iter().enumerate() {
                        magnetic = (a.weights[p] * entry).mul_add(b.weights[q], magnetic);
                    }
                }
                let target = if i == j {
                    a.delay * a.impedance / length
                } else {
                    0.
                };
                close(magnetic, target, 7.);
                let electric = lines
                    .iter()
                    .map(|m| m.weights[i] * m.weights[j] * m.delay / (length * m.impedance))
                    .sum();
                close(electric, capacitance[i][j], 5.);
            }
        }
        Ok(())
    }

    #[test]
    fn repeated_propagation_speed_at_maximum_dimension() -> Result<(), Error> {
        // L = 2 I + J, C = 10 I - J, J the all-ones matrix. L C = 20 I.
        let mut inductance = Vec::new();
        let mut capacitance = Vec::new();
        for i in 0..8 {
            for j in i..8 {
                inductance.push(if i == j { 3. } else { 1. });
                capacitance.push(if i == j { 9. } else { -1. });
            }
        }
        let lines = modes(&inductance, &capacitance, 3.)?;
        assert_eq!(lines.len(), 8);
        for wave in lines {
            close(wave.delay, 3. * 20_f64.sqrt(), 14.);
        }
        Ok(())
    }

    #[test]
    fn reject_malformed_nonpassive_or_unrepresentable_models() {
        let valid = [1., 0., 1.];
        for invalid in [
            &[][..],
            &[1., 2.],
            &[1.; 45],
            &[1., 1., 1.],
            &[1., -1.1, 1.],
            &[1., 0., 0.],
            &[1., f64::NAN, 1.],
            &[1., 0., f64::EPSILON],
        ] {
            assert_eq!(modes(invalid, &valid, 1.), Err(Error::Inductance));
            assert_eq!(modes(&valid, invalid, 1.), Err(Error::Capacitance));
        }
        // All 2-by-2 principal submatrices are passive. The full matrix is not.
        let bad = [1., -0.6, -0.6, 1., -0.6, 1.];
        let identity = [1., 0., 0., 1., 0., 1.];
        assert_eq!(modes(&identity, &bad, 1.), Err(Error::Capacitance));
        for length in [-1., 0., f64::NAN, f64::INFINITY, f64::MAX] {
            assert_eq!(modes(&[4.], &[1.], length), Err(Error::Length));
        }
        assert_eq!(
            modes(&[f64::MAX], &[f64::from_bits(1)], 1.),
            Err(Error::IllConditioned)
        );
    }
}
