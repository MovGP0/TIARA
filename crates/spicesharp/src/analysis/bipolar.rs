//! Collector and base rows relative to the emitter, plus the external
//! base to internal collector branch of a split BC junction.
use super::{C, Error, Matrix};
use crate::{BipolarDynamics, BipolarModel, DiodeModel};

#[derive(Clone, Copy, Default)]
pub(super) struct State {
    charge: [f64; 3],
    derivative: [f64; 3],
    delayed: f64,
    previous: f64,
    dt: f64,
}

#[derive(Clone, Copy)]
pub(super) struct History {
    offset: [f64; 3],
    scale: f64,
    phase: f64,
    last: f64,
    dt: f64,
}

impl Default for History {
    fn default() -> Self {
        Self {
            offset: [0.; 3],
            scale: 1.,
            phase: 0.,
            last: 0.,
            dt: 0.,
        }
    }
}

impl State {
    pub fn history(self, delay: f64, dt: f64, slope: f64, trap: bool) -> History {
        let mut history = History {
            last: self.delayed,
            dt,
            ..History::default()
        };
        for (i, offset) in history.offset.iter_mut().enumerate() {
            *offset = -slope.mul_add(self.charge[i], if trap { self.derivative[i] } else { 0. });
        }
        // Weil approximation from Bipolars/Time. Scale the quadratic
        // coefficients before squaring to avoid overflow for short delays.
        if delay > 0. {
            let norm = dt.max(delay);
            let d = delay / norm;
            let t = dt / norm;
            let a = 3. * t * t;
            let b = 3. * t * d;
            let ratio = if self.dt > 0. { dt / self.dt } else { 1. };
            let denom = d.mul_add(d, a + b);
            history.scale = a / denom;
            let extrapolated = ratio.mul_add(self.delayed - self.previous, self.delayed);
            history.phase = extrapolated.mul_add(d * d, b * self.delayed) / denom;
        }
        history
    }
}

#[derive(Clone, Copy)]
pub(super) struct Context<'a> {
    pub model: &'a BipolarModel,
    pub dynamics: Option<&'a BipolarDynamics>,
    pub s: C,
    pub ac: bool,
    pub history: History,
}

#[derive(Clone, Copy)]
struct Row {
    be: C,
    bc: C,
    offset: C,
}

pub(super) struct Stamp {
    rows: [Row; 2],
    series: [f64; 3],
    bias: [f64; 3],
    bx: [C; 2],
    pub state: State,
}

impl Stamp {
    pub fn new(ctx: Context<'_>, bias: [f64; 3]) -> Result<Self, Error> {
        let Context {
            model,
            dynamics,
            s,
            ac,
            history: h,
        } = ctx;
        let sign = model.sign();
        let point = model.evaluate([bias[0], bias[1]], h.scale)?;
        let mut rows = point.rows.map(|r| Row {
            be: r.be.into(),
            bc: r.bc.into(),
            offset: r.current.into(),
        });
        let mut bx = [C::ZERO; 2];
        let mut state = State::default();
        if let Some(params) = dynamics {
            let q = params.storage(&point, bias)?;
            let delayed = h.scale.mul_add(point.forward, h.phase);
            state = State {
                charge: q.charge,
                derivative: std::array::from_fn(|i| s.re.mul_add(q.charge[i], h.offset[i])),
                delayed,
                previous: if h.dt == 0. { delayed } else { h.last },
                dt: h.dt,
            };
            let [ibe, ibc, ibx] = state.derivative.map(|i| i * sign);
            let [be, bc, external] = q.cap.map(|cap| s * cap);
            if ac {
                rows[0].be *= (-s * params.delay()).exp();
            }
            rows[0].offset += sign.mul_add(h.phase, -ibc);
            rows[0].bc -= bc;
            rows[1].offset += ibe + ibc;
            rows[1].be += be;
            rows[1].bc += bc + s * q.cross;
            bx = [
                external,
                if ac {
                    C::ZERO
                } else {
                    C::from(ibx) - external * (sign * bias[2])
                },
            ];
            if !delayed.is_finite() || !state.derivative.into_iter().all(f64::is_finite) {
                return Err(Error::NonFinite);
            }
        }
        for row in &mut rows {
            row.offset = if ac {
                C::ZERO
            } else {
                row.offset - (row.be * bias[0] + row.bc * bias[1]) * sign
            };
        }
        Ok(Self {
            rows,
            bias,
            bx,
            state,
            series: [
                model.collector_resistance,
                point.rb,
                model.emitter_resistance,
            ],
        })
    }

    pub fn load(&self, matrix: &mut Matrix, external: [usize; 3], internal: [usize; 3]) {
        for ((p, n), r) in external.into_iter().zip(internal).zip(self.series) {
            if p != n {
                matrix.transconductance(p, n, p, n, r.recip().into());
            }
        }
        let [c, b, e] = internal;
        for (p, row) in [c, b].into_iter().zip(&self.rows) {
            matrix.transconductance(p, e, b, e, row.be);
            matrix.transconductance(p, e, b, c, row.bc);
            matrix.source(p, -row.offset);
            matrix.source(e, row.offset);
        }
        let [conductance, offset] = self.bx;
        matrix.transconductance(external[1], c, external[1], c, conductance);
        matrix.source(external[1], -offset);
        matrix.source(c, offset);
    }

    pub fn currents(&self, [be, bc, bx]: [C; 3]) -> [C; 3] {
        let [ic, ib] = self.rows.map(|row| be * row.be + bc * row.bc + row.offset);
        let external = self.bx[0] * bx + self.bx[1];
        [ic - external, ib + external, -(ic + ib)]
    }

    pub fn update(&mut self, ctx: Context<'_>, v: [C; 3]) -> Result<([f64; 3], bool), Error> {
        let model = ctx.model;
        let mut next = self.bias;
        let mut done = true;
        for (i, emission) in [model.forward_emission, model.reverse_emission, 1.]
            .into_iter()
            .enumerate()
        {
            let raw = model.sign() * v[i].re;
            if !raw.is_finite() {
                return Err(Error::NonFinite);
            }
            next[i] = if i == 2 {
                raw
            } else {
                DiodeModel {
                    saturation_current: model.saturation_current,
                    emission,
                    ..DiodeModel::default()
                }
                .limit(self.bias[i], raw)
            };
            done &= next[i].to_bits() == raw.to_bits()
                && (next[i] - self.bias[i]).abs() <= 1e-10_f64.mul_add(next[i].abs(), 1e-12);
        }
        if done {
            let actual = Self::new(ctx, next)?;
            done &= (self.series[1] - actual.series[1]).abs() <= 1e-10 * actual.series[1];
            for (row, estimate) in actual.currents(v).into_iter().zip(self.currents(v)) {
                let tolerance = 1e-9_f64.mul_add(row.re.abs().max(estimate.re.abs()), 1e-13);
                done &= (estimate.re - row.re).abs() <= tolerance;
            }
            if done {
                self.state = actual.state;
            }
        }
        Ok((next, done))
    }
}
