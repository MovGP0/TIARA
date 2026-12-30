//! The boundary response of a prescribed end has a derivative term.
//! Retain its primitive under the same linear interpolation as the
//! physical port solve. Time and terminal quantities are normalized.
use super::{Error, Line, Sample, Values, heat};

#[derive(Clone, Copy)]
pub(super) enum Kernel {
    Port,
    Integral,
}

impl Kernel {
    pub(super) const fn modes(self, sample: &Sample) -> heat::Modes {
        match self {
            Self::Port => sample.modes,
            Self::Integral => sample.integral,
        }
    }

    // For two prescribed ends Q = K * U with both mutual signs.
    // For one, only its local kernel multiplies a derivative. Use
    // the other local channel for Q' = K * U', so the regular
    // remote response and leakage stay in the point equation.
    pub(super) fn signals(
        self,
        line: &Line,
        start: Values,
        end: [f64; 2],
        width: f64,
    ) -> ([f64; 4], [f64; 4]) {
        if matches!(self, Self::Port) {
            return line.signals(start, end, width);
        }
        let inputs = |u: [f64; 2]| {
            if line.mixed() {
                let i = usize::from(line.clamped[1]);
                let mut v = [0.; 4];
                v[i] = u[i];
                v[1 - i] = (end[i] - start.u[i]) / width;
                v
            } else {
                [u[0], u[1], u[0], u[1]]
            }
        };
        (inputs(start.u), inputs(end))
    }

    // Q is continuous across a jump. Only the derivative channel
    // receives an impulse, including when a launch is revised.
    pub(super) const fn jump(self, line: &Line, delta: [f64; 2]) -> [f64; 2] {
        match self {
            Self::Port => delta,
            Self::Integral if line.mixed() => [delta[1], delta[0]],
            Self::Integral => [0.; 2],
        }
    }
}

impl Line {
    pub(super) fn panel(
        &self,
        kernel: Kernel,
        rhs: &mut [f64; 2],
        [a, b, c, d]: [f64; 4],
        start: Values,
        end: [f64; 2],
        width: f64,
    ) {
        let sign = self.signs();
        let (left, right) = kernel.signals(self, start, end, width);
        for i in 0..2 {
            let near = a.mul_add(right[i], b * left[i]);
            let far = c.mul_add(right[3 - i], d * left[3 - i]);
            rhs[i] += sign[i].mul_add(far, near);
        }
    }

    // Only the accepted trial carries its projected history into the
    // next step. Add the final segment with the actual solved inputs.
    pub(super) fn moment(
        &self,
        point: &crate::Point<'_, f64>,
        start: Values,
        end: [f64; 2],
        width: f64,
    ) -> Result<Option<[f64; 2]>, Error> {
        let Some(mut past) = point.diffusion_past.get(self.name()).copied() else {
            return Ok(None);
        };
        let weights =
            heat::weights(self.model.beta, 0., width, self.mixed()).ok_or(Error::NonFinite)?;
        self.panel(Kernel::Integral, &mut past, weights, start, end, width);
        if !past.iter().all(|v| v.is_finite()) {
            return Err(Error::NonFinite);
        }
        Ok(Some(past))
    }

    pub(super) fn next_integral(
        &self,
        last: &Sample,
        left: [f64; 2],
        width: f64,
    ) -> Result<heat::Modes, Error> {
        if self.clamped == [false; 2] {
            return Ok(heat::Modes::default());
        }
        let (start, end) = Kernel::Integral.signals(self, last.right, left, width);
        last.integral
            .advance(self.model.beta, width, start, end, self.mixed())
            .ok_or(Error::NonFinite)
    }
}

use crate::{Circuit, Complex64 as C, GEAR_HISTORY, GearStep, matrix::StampTarget};
use std::collections::BTreeMap;

// Keep the last five primitives separately from the compressed kernel
// blocks. Only acceptance shifts this history, never a Newton trial.
#[derive(Clone, Debug, Default)]
pub(super) struct Moments {
    earlier: [[f64; 2]; GEAR_HISTORY],
    intervals: [f64; GEAR_HISTORY],
}

impl Moments {
    pub(super) fn record(&mut self, last: &Sample, time: f64) {
        if let Some(moment) = last.moment {
            self.earlier.rotate_right(1);
            self.earlier[0] = moment;
            self.intervals.rotate_right(1);
            self.intervals[0] = time - last.time;
        }
    }

    fn held(&self, step: GearStep, elapsed: f64, latest: [f64; 2]) -> Result<[f64; 2], Error> {
        let order = u8::try_from(step.order()).map_err(|_| Error::NonFinite)?;
        if GearStep::new(elapsed, &self.intervals, order)? != step {
            return Err(Error::InvalidValue("diffusion Gear history".into()));
        }
        Ok(std::array::from_fn(|i| {
            step.held(latest[i], &self.earlier.map(|q| q[i]))
        }))
    }
}

// At each prescribed boundary the derivative portion of W is dQ/dt.
// A storage companion uses a discrete derivative of its own state.
// Apply D_step(Q) - dQ/dt along its path, leaving leakage and remote
// regular signals in the physical point equations. The total is
// linear. Parallel paths share it at the current Newton bias.
#[derive(Debug)]
pub struct Balance {
    dual: bool,
    parts: crate::topology::StoragePath,
    elapsed: f64,
    previous: f64,
    gear: bool,
    constant: Terms,
    columns: Vec<(usize, Terms)>,
}

#[derive(Clone, Copy, Debug, Default)]
struct Terms {
    // SI charge or flux increment, and its instantaneous derivative
    delta: f64,
    rate: f64,
}
impl Terms {
    fn scaled(self, k: f64) -> Self {
        Self {
            delta: k * self.delta,
            rate: k * self.rate,
        }
    }
    fn value(self, slope: f64) -> f64 {
        slope.mul_add(self.delta, -self.rate)
    }
}

impl Balance {
    fn offset(&self, slope: f64) -> Option<f64> {
        let step = slope * self.elapsed;
        let carry = if self.gear || (step - 1.).abs() < 8. * f64::EPSILON {
            0.
        } else if (step - 2.).abs() < 16. * f64::EPSILON {
            self.previous
        } else {
            return None;
        }; // other derivative rules supply their own history
        Some(self.constant.value(slope) - carry)
    }
    pub(crate) fn stamp(
        &self,
        circuit: &Circuit<'_>,
        matrix: &mut dyn StampTarget,
        slope: f64,
        capacitance: impl Fn(usize) -> f64,
    ) -> Result<(), Error> {
        let Some(offset) = self.offset(slope) else {
            return Ok(());
        };
        let mut load = |row, sign: f64| {
            for &(col, terms) in &self.columns {
                matrix.add(row, col, C::from(sign * terms.value(slope)));
            }
            matrix.source(row, C::from(-sign * offset));
        };
        for &(index, sign) in self.parts.shares(capacitance)?.iter() {
            let d = &circuit.devices[index];
            if self.dual {
                load(circuit.branches[d.name], sign);
            } else {
                load(d.p, sign);
                load(d.n, -sign);
            }
        }
        Ok(())
    }
    pub(crate) fn report<'a>(
        &self,
        circuit: &Circuit<'a>,
        slope: f64,
        x: &[C],
        currents: &mut BTreeMap<&'a str, C>,
        capacitance: impl Fn(usize) -> f64,
    ) -> Result<(), Error> {
        if self.dual {
            return Ok(());
        }
        let Some(mut value) = self.offset(slope) else {
            return Ok(());
        };
        for &(col, terms) in &self.columns {
            value = terms.value(slope).mul_add(x[col].re, value);
        }
        for &(index, sign) in self.parts.shares(capacitance)?.iter() {
            let d = &circuit.devices[index];
            let i = currents.get_mut(d.name).ok_or(Error::NonFinite)?;
            i.re = sign.mul_add(value, i.re);
            if !i.is_finite() {
                return Err(Error::NonFinite);
            }
        }
        self.parts.instantaneous(circuit, x, currents)
    }
}

impl Line {
    pub(super) fn balances(
        &self,
        circuit: &Circuit<'_>,
        time: f64,
        weights: [f64; 4],
        new: [f64; 2],
        gear: Option<GearStep>,
    ) -> Result<Vec<Balance>, Error> {
        let mut result = Vec::new();
        let pins = self.layout.pins();
        let last = self.samples.last().ok_or(Error::NonFinite)?;
        let mut past = last.moment;
        let model = self.model;
        let elapsed = time - last.time;
        let width = elapsed / model.time;
        let scale = model.scale.recip();
        let first = circuit.branches[self.name()];
        for (i, pair) in pins.into_iter().enumerate() {
            if !self.clamped[i] {
                continue;
            }
            let Some(parts) =
                crate::topology::storage_path(circuit, self.name(), i, pair, model.dual)
            else {
                continue;
            };
            if past.is_none() {
                let mut old = [0.; 2];
                self.convolve(last.time, &mut old, Kernel::Integral)?;
                past = Some(old);
            }
            let old = past.ok_or(Error::NonFinite)?;
            let held = gear.map_or(Ok(old), |step| self.gear.held(step, elapsed, old))?;
            let previous = if self.mixed() {
                old[1 - i]
            } else {
                model.beta.mul_add(-old[i], last.right.w[i])
            };
            let mut constant = Terms {
                delta: new[i] - held[i],
                rate: if self.mixed() {
                    new[1 - i]
                } else {
                    model.beta.mul_add(-new[i], -self.bias.w[i])
                },
            };
            let mut columns = Vec::new();
            for (j, [p, n]) in pins.into_iter().enumerate() {
                if !self.clamped[j] {
                    continue;
                }
                let remote = i != j;
                let k = 2 * usize::from(remote);
                let sign = if remote { self.signs()[i] } else { 1. };
                let a = weights[k] * sign;
                let b = weights[k + 1] * sign;
                let u = last.right.u[j];
                let bias = self.bias.u[j];
                let change = b.mul_add(u, -a * bias);
                constant.delta += change;
                let gain = if self.mixed() {
                    let derivative = (a + b) / width;
                    constant.rate = derivative.mul_add(-(u + bias), constant.rate);
                    derivative
                } else {
                    constant.rate = model.beta.mul_add(-change, constant.rate);
                    -model.beta * a
                };
                let coeff = Terms {
                    delta: model.time * a * scale,
                    rate: gain * scale,
                };
                if model.dual {
                    columns.push((first + j, coeff));
                } else {
                    columns.push((circuit.nodes[p], coeff));
                    columns.push((circuit.nodes[n], coeff.scaled(-1.)));
                }
            }
            if !self.mixed() {
                let [p, n] = pair;
                let output = Terms {
                    delta: 0.,
                    rate: 1.,
                };
                if model.dual {
                    columns.push((circuit.nodes[p], output));
                    columns.push((circuit.nodes[n], output.scaled(-1.)));
                } else {
                    columns.push((first + i, output));
                }
            }
            constant.delta *= model.time;
            result.push(Balance {
                dual: model.dual,
                parts,
                elapsed,
                previous: previous * scale,
                gear: gear.is_some(),
                constant: constant.scaled(scale),
                columns,
            });
        }
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Circuit,
        Element::{DistributedLine, Voltage},
        Rlgc,
    };
    use std::f64::consts::PI;

    #[test]
    fn step_integral_and_point_current_are_distinct() -> Result<(), Error> {
        let model = Rlgc {
            resistance: 1.,
            capacitance: 1.,
            length: 1.,
            ..Default::default()
        };
        let c = Circuit::new([
            ("U", "a", "0", Voltage(1.)),
            ("cable", "a", "0", DistributedLine(["b", "0"], model)),
        ])?;
        let p = c.op()?;
        let mut line = c.diffusive_lines(None, 0.)?.remove(0);
        let edge = line.outgoing(0., &p, true)?;
        line.accept(&edge);
        // The integral at launch is zero. Its right derivative is
        // singular and is never read as a finite sample.
        for t in [1e-8, 0.001, 0.01, 0.13, 0.5, 2., 5.] {
            let end = line.outgoing(t, &p, false)?;
            line.accept(&end);
            let mut values = [0.; 2];
            line.convolve(t, &mut values, Kernel::Integral)?;
            let [charge, amps] = values;
            let (mut q, mut current) = (1., 0.);
            if t < 1e-4 {
                q = 2. * (t / PI).sqrt();
                current = (t * PI).sqrt().recip();
            } else {
                for j in 0..128 {
                    let k = (f64::from(j) + 0.5) * PI;
                    let term = 2. * (-k * k * t).exp();
                    q -= term / (k * k);
                    current += term;
                }
            }
            assert!((charge - q).abs() < 2e-12, "{t} {charge} {q}");
            assert!(
                (amps - current).abs() < 2e-12 * (1. + current),
                "{t} {amps} {current}"
            );
        }
        Ok(())
    }
}
