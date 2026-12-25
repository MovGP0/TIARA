//! Reuse accepted segments when the heat kernel is smooth across them.
use super::{Kernel, Line, Sample, heat};
use std::{f64::consts::PI, sync::OnceLock};

pub(super) const SIZE: usize = 64;
const ORDER: usize = 15;

#[derive(Debug)]
pub(super) struct Block {
    pub(super) jumps: bool,
    pub(super) samples: Vec<Sample>,
    weights: OnceLock<[[f64; 4]; ORDER]>,
    integral: OnceLock<[[f64; 4]; ORDER]>,
}

struct Nodes {
    // Chebyshev roots mapped to [0,1] and their barycentric weights.
    pairs: [(f64, f64); ORDER],
}

fn nodes() -> &'static Nodes {
    static TABLE: OnceLock<Nodes> = OnceLock::new();
    TABLE.get_or_init(|| Nodes {
        pairs: std::array::from_fn(|i| {
            #[allow(clippy::cast_precision_loss)] // i < ORDER = 15
            let angle = (i as f64 + 0.5) * PI / ORDER as f64;
            let (sine, cosine) = angle.sin_cos();
            (cosine.midpoint(1.), if i % 2 == 0 { sine } else { -sine })
        }),
    })
}

impl Block {
    pub(super) fn new(samples: Vec<Sample>) -> Self {
        let jumps = samples[..SIZE]
            .iter()
            .any(|s| s.jump.iter().any(|&v| v != 0.));
        Self {
            jumps,
            samples,
            weights: OnceLock::new(),
            integral: OnceLock::new(),
        }
    }

    // Only densely sampled intervals will need these weights. The
    // projection depends solely on immutable samples and line parameters,
    // so speculative solves can use the same cache even after a retry.
    fn project(&self, line: &Line, kernel: Kernel) -> [[f64; 4]; ORDER] {
        let start = self.samples[0].time;
        let span = self.end() - start;
        let mut weights = [[0.; 4]; ORDER];
        for pair in self.samples.windows(2) {
            let (a, b) = (&pair[0], &pair[1]);
            let elapsed = b.time - a.time;
            let width = elapsed / line.model.time;
            let left = (a.time - start) / span;
            let fraction = elapsed / span;
            let (start_signal, end_signal) = kernel.signals(line, a.right, b.left, width);
            // The input is linear on this segment. An eight-point Gauss
            // rule integrates its product with a degree 14 basis exactly.
            for &[node, weight] in &heat::GAUSS {
                for sign in [-1., 1.] {
                    let x = (sign * node).midpoint(1.);
                    let signal = std::array::from_fn(|i| {
                        (1. - x).mul_add(start_signal[i], x * end_signal[i])
                    });
                    add(
                        &mut weights,
                        x.mul_add(fraction, left),
                        width * weight * 0.5,
                        signal,
                    );
                }
            }
        }
        weights
    }

    pub(super) fn end(&self) -> f64 {
        self.samples[SIZE].time
    }

    pub(super) fn apply(&self, line: &Line, time: f64, rhs: &mut [f64; 2], kernel: Kernel) -> bool {
        // Interpolate the smooth kernel, never the input history. With
        // lag >= 4 spans, the nearest singularity maps to x >= 9
        // on [-1,1]. For closer trials keep exact segment quadrature.
        let span = self.end() - self.samples[0].time;
        let lo = time - self.end();
        if lo < 4. * span {
            return false;
        }
        let model = line.model;
        let width = span / model.time;
        let high = (time - self.samples[0].time) / model.time;
        // Bound the change of both exponential factors over a block.
        // The remote image may be very small near zero. Only omit this
        // guard when the entire image underflows as in heat::weights.
        if model.beta * width > 1.
            || (high > heat::IMAGE_UNDERFLOW && 0.25 * (span / lo) / high > 1.)
        {
            return false;
        }
        let sign = line.signs();
        let mixed = line.mixed();
        let mut sums = [0.; 2];
        let cache = match kernel {
            Kernel::Port => &self.weights,
            Kernel::Integral => &self.integral,
        };
        let weights = cache.get_or_init(|| self.project(line, kernel));
        for (&(x, _), w) in nodes().pairs.iter().zip(weights) {
            let t = (1. - x).mul_add(span, lo) / model.time;
            let [local, remote] = heat::heat(model.beta, t, mixed);
            for i in 0..2 {
                sums[i] = local.mul_add(w[i], (remote * sign[i]).mul_add(w[3 - i], sums[i]));
            }
        }
        if sums.iter().any(|v| !v.is_finite()) {
            return false;
        }
        for i in 0..2 {
            rhs[i] += sums[i];
        }
        true
    }
}

fn add(weights: &mut [[f64; 4]; ORDER], x: f64, scale: f64, signal: [f64; 4]) {
    let mut basis = [0.; ORDER];
    let mut total = 0.;
    for (i, &(node, w)) in nodes().pairs.iter().enumerate() {
        let dx = x - node;
        if dx.abs() <= f64::EPSILON {
            for j in 0..4 {
                weights[i][j] = scale.mul_add(signal[j], weights[i][j]);
            }
            return;
        }
        basis[i] = w / dx;
        total += basis[i];
    }
    for (row, b) in weights.iter_mut().zip(basis) {
        let factor = scale * (b / total);
        for j in 0..4 {
            row[j] = factor.mul_add(signal[j], row[j]);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::{Kernel, SIZE, Sample};
    use crate::{Circuit, Element, Error, Rlgc};

    // Compare the same accepted history with and without block reuse.
    // Use asymmetric inputs, nonuniform steps and jumps on and beside
    // block boundaries. Exercise both kernel signs and the old modes.
    fn compare(beta: f64, clamped: [bool; 2], dual: bool, span: f64) -> Result<(), Error> {
        let model = Rlgc {
            length: 1.,
            resistance: 1.,
            capacitance: 1.,
            conductance: beta,
            ..Rlgc::default()
        };
        let c = Circuit::new([(
            "line",
            "a",
            "0",
            Element::DistributedLine(["b", "0"], model),
        )])?;
        let mut line = c.diffusive_lines(None, 0.)?.remove(0);
        line.clamped = clamped;
        line.model.dual = dual;
        let mut last = Sample::default();
        for j in 1..=768 {
            let time = span * (f64::from(j) / 768.).powi(3);
            let width = time - last.time;
            let phase = f64::from(j);
            let mut next = last;
            next.time = time;
            next.jump = [0.; 2];
            for i in 0..2 {
                let sign = if i == 0 { 1. } else { -0.75 };
                next.right.u[i] = width.mul_add((phase * sign).cos(), next.right.u[i]);
                next.right.w[i] = (phase * sign).sin();
            }
            next.left = line.inputs(next.right);
            let (a, b) = line.signals(last.right, next.left, width);
            next.modes = last
                .modes
                .advance(beta, width, a, b, line.mixed())
                .ok_or(Error::NonFinite)?;
            next.integral = line.next_integral(&last, next.left, width)?;
            line.accept(&next);
            if [63, 64, 65, 191, 257, 512, 768].contains(&j) {
                for (i, &fixed) in clamped.iter().enumerate() {
                    if fixed {
                        next.jump[i] = if i == 0 { 0.25 } else { -0.1 };
                        next.right.u[i] += next.jump[i];
                    }
                }
                next.modes.impulse(next.jump, line.mixed())?;
                next.integral
                    .impulse(Kernel::Integral.jump(&line, next.jump), line.mixed())?;
                line.accept(&next);
            }
            last = next;
        }
        let mut direct = line.clone();
        let mut samples = Vec::new();
        for block in direct.blocks.drain(..) {
            samples.extend_from_slice(&block.samples[..SIZE]);
        }
        samples.append(&mut direct.samples);
        direct.samples = samples;
        let trial = line.clone();
        for time in [
            span * 1.01,
            span * 2.,
            0.03,
            0.07,
            0.125,
            span.mul_add(0.65, 0.125),
            0.125 + span,
            1.,
        ] {
            if time <= span {
                continue;
            }
            for kernel in [Kernel::Port, Kernel::Integral] {
                let mut expected = [0.; 2];
                direct.convolve(time, &mut expected, kernel)?;
                let mut actual = [0.; 2];
                trial.convolve(time, &mut actual, kernel)?;
                let mut replay = [0.; 2];
                line.convolve(time, &mut replay, kernel)?;
                assert_eq!(actual.map(f64::to_bits), replay.map(f64::to_bits));
                for (x, y) in actual.into_iter().zip(expected) {
                    let error = (x - y).abs();
                    assert!(
                        error < 2e-13 * (1. + y.abs()),
                        "beta {beta} {clamped:?} dual {dual} t={time}: {x} vs {y}"
                    );
                }
            }
        }
        assert!(line.blocks.iter().any(|b| b.weights.get().is_some()));
        Ok(())
    }

    #[test]
    fn blocks_match_direct_history_with_leakage_and_retries() -> Result<(), Error> {
        for beta in [0., 1e-6, 0.2, 300.] {
            for clamped in [[false, false], [true, false], [false, true], [true, true]] {
                for dual in [false, true] {
                    for span in [0.0001, 0.02] {
                        compare(beta, clamped, dual, span)?;
                    }
                }
            }
        }
        Ok(())
    }
}
