//! Collector and base rows relative to the emitter, plus the external
//! base and substrate branches to the internal collector.
use super::{C, Error, StampTarget};
use crate::{BipolarModel, DiodeModel, bipolar::Binding};

/// Accepted bipolar charge, intrinsic bias and delayed transport history.
#[derive(Clone, Copy, Debug, Default)]
pub struct State {
    voltage: [f64; 4],
    charge: [f64; 4],
    derivative: [f64; 4],
    delayed: f64,
    previous: f64,
    dt: f64,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct History {
    pub(super) hold: [Option<f64>; 4],
    // Normalized charge and the previous signed BC voltage for Newton startup.
    pub(super) forward_hold: Option<(f64, f64)>,
    pub(super) base_charge: Option<f64>,
    pub(super) offset: [f64; 4],
    scale: f64,
    phase: f64,
    last: f64,
    dt: f64,
}

impl Default for History {
    fn default() -> Self {
        Self {
            hold: [None; 4],
            forward_hold: None,
            base_charge: None,
            offset: [0.; 4],
            scale: 1.,
            phase: 0.,
            last: 0.,
            dt: 0.,
        }
    }
}

impl State {
    /// Signed physical voltages in BE, BC, external B-C and substrate-C order.
    #[must_use]
    pub const fn voltages(self) -> [f64; 4] {
        self.voltage
    }

    /// Polarity-normalized charges and currents in the same branch order.
    #[must_use]
    pub const fn storage(self) -> ([f64; 4], [f64; 4]) {
        (self.charge, self.derivative)
    }

    /// Accept the outgoing bias and charge without advancing delayed transport.
    #[must_use]
    pub const fn at_edge(self, outgoing: Self) -> Self {
        Self {
            voltage: outgoing.voltage,
            charge: outgoing.charge,
            derivative: [0.; 4],
            ..self
        }
    }

    pub(super) fn edge(self, delay: f64, mask: [bool; 4]) -> History {
        let mut h = History {
            hold: std::array::from_fn(|i| mask[i].then_some(self.voltage[i])),
            ..History::default()
        };
        if delay > 0. {
            h.scale = 0.;
            h.phase = self.delayed;
        }
        h
    }

    pub(super) fn charge_edge(self, params: &Binding, mask: [bool; 4]) -> History {
        let mut h = self.edge(params.delay(), mask);
        h.base_charge = mask[0].then_some(self.charge[0]);
        // Only forward transit charge can depend on a second voltage.
        // Reverse bias, or independently held BC, leaves a simple BE hold.
        if mask[0] && !mask[1] && params.forward_storage() && self.charge[0] > 0. {
            h.forward_hold = Some((self.charge[0], self.voltage[1]));
        }
        h
    }

    pub(super) fn history(self, delay: f64, dt: f64, slope: f64, trap: bool) -> History {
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

#[derive(Clone, Copy, Debug)]
pub(super) struct Context<'a> {
    pub model: &'a BipolarModel,
    pub dynamics: Option<&'a Binding>,
    pub s: C,
    pub ac: bool,
    pub history: History,
}

impl Context<'_> {
    pub fn initial_bias(self) -> [f64; 4] {
        let mut v = self.history.hold;
        if let Some((_, bc)) = self.history.forward_hold {
            v[1] = Some(bc);
        }
        v.map(|value| self.model.sign() * value.unwrap_or_default())
    }

    /// Polarity-normalized intrinsic BE and BC, external BC and substrate-C.
    pub fn bias(self, [c, b, e, ext, sub]: [usize; 5], dc: &[C]) -> [f64; 4] {
        [(b, e), (b, c), (ext, c), (sub, c)].map(|(i, j)| self.model.sign() * (dc[i] - dc[j]).re)
    }
}

#[derive(Clone, Copy)]
struct Row {
    be: C,
    bc: C,
    offset: C,
}

// The linearized constraint is Vbe + coupling * Vbc = rhs. Dividing
// by dQ/dVbe gives a voltage row regardless of the charge scale.
struct ForwardHold {
    coupling: f64,
    rhs: f64,
    correction: f64,
}

pub(super) struct Stamp {
    pub held_currents: [C; 4],
    // dQbe/dVbe and dQbe/dVbc at the current Newton point.
    pub base_caps: [f64; 2],
    forward_hold: Option<ForwardHold>,
    rows: [Row; 2],
    series: [f64; 3],
    spreading: [f64; 2],
    bias: [f64; 4],
    extra: [[C; 2]; 2],
    pub state: State,
}

impl Stamp {
    pub fn new(ctx: Context<'_>, bias: [f64; 4]) -> Result<Self, Error> {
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
        let mut extra = [[C::ZERO; 2]; 2];
        let mut state = State::default();
        let mut forward_hold = None;
        let mut base_caps = [0.; 2];
        if let Some(params) = dynamics {
            let q = params.storage(&point, bias)?;
            base_caps = [q.cap[0], q.cross];
            if let Some((target, _)) = h.forward_hold {
                let coupling = q.cross / q.cap[0];
                let correction = (target - q.charge[0]) / q.cap[0];
                let rhs = sign * coupling.mul_add(bias[1], bias[0] + correction);
                if q.cap[0] <= 0. || !rhs.is_finite() {
                    return Err(Error::NonFinite);
                }
                forward_hold = Some(ForwardHold {
                    coupling,
                    rhs,
                    correction,
                });
            }
            let delayed = h.scale.mul_add(point.forward, h.phase);
            state = State {
                voltage: bias.map(|v| sign * v),
                charge: q.charge,
                derivative: std::array::from_fn(|i| s.re.mul_add(q.charge[i], h.offset[i])),
                delayed,
                previous: if h.dt == 0. { delayed } else { h.last },
                dt: h.dt,
            };
            let [ibe, ibc, ibx, isc] = state.derivative.map(|i| i * sign);
            let [be, bc, external, substrate] = q.cap.map(|cap| s * cap);
            if ac {
                rows[0].be *= (-s * params.delay()).exp();
            }
            rows[0].offset += sign.mul_add(h.phase, -ibc);
            rows[0].bc -= bc;
            rows[1].offset += ibe + ibc;
            rows[1].be += be;
            rows[1].bc += bc + s * q.cross;
            let branch = |g: C, i: f64, v: f64| {
                [
                    g,
                    if ac {
                        C::ZERO
                    } else {
                        C::from(i) - g * (sign * v)
                    },
                ]
            };
            extra = [
                branch(external, ibx, bias[2]),
                branch(substrate, isc, bias[3]),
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
            held_currents: [C::ZERO; 4],
            base_caps,
            forward_hold,
            rows,
            bias,
            extra,
            state,
            spreading: if ac {
                model.spreading_feedback(&point)
            } else {
                [0.; 2]
            },
            series: [
                model.collector_resistance,
                point.rb,
                model.emitter_resistance,
            ],
        })
    }

    pub fn forward_constraint(&self) -> Option<(f64, f64)> {
        self.forward_hold.as_ref().map(|h| (h.coupling, h.rhs))
    }

    pub fn load(&self, matrix: &mut dyn StampTarget, external: [usize; 4], internal: [usize; 3]) {
        for ((p, n), r) in external.into_iter().zip(internal).zip(self.series) {
            if p != n {
                matrix.transconductance(p, n, p, n, r.recip().into());
            }
        }
        let [c, b, e] = internal;
        if external[1] != b {
            for (to, g) in [e, c].into_iter().zip(self.spreading) {
                matrix.transconductance(external[1], b, b, to, g.into());
            }
        }
        for (p, row) in [c, b].into_iter().zip(&self.rows) {
            matrix.transconductance(p, e, b, e, row.be);
            matrix.transconductance(p, e, b, c, row.bc);
            matrix.source(p, -row.offset);
            matrix.source(e, row.offset);
        }
        for (p, [conductance, offset]) in [external[1], external[3]].into_iter().zip(self.extra) {
            matrix.transconductance(p, c, p, c, conductance);
            matrix.source(p, -offset);
            matrix.source(c, offset);
        }
    }

    pub fn currents(&self, [be, bc, bx, sc]: [C; 4]) -> [C; 4] {
        let [ic, ib] = self.rows.map(|row| be * row.be + bc * row.bc + row.offset);
        let [[gbx, ibx], [gsc, isc]] = self.extra;
        let [emitter_hold, collector_hold, external_hold, substrate_hold] = self.held_currents;
        let external = gbx * bx + ibx + external_hold;
        let substrate = gsc * sc + isc + substrate_hold;
        [
            ic - collector_hold - external - substrate,
            ib + emitter_hold + collector_hold + external,
            -(ic + ib + emitter_hold),
            substrate,
        ]
    }

    pub fn update(
        &mut self,
        ctx: Context<'_>,
        v: [C; 4],
        tolerances: &crate::Tolerances,
        shared: bool,
    ) -> Result<([f64; 4], bool), Error> {
        let model = ctx.model;
        let mut next = self.bias;
        let mut done = true;
        for (i, emission) in [model.forward_emission, model.reverse_emission, 1., 1.]
            .into_iter()
            .enumerate()
        {
            let raw = model.sign() * v[i].re;
            if !raw.is_finite() {
                return Err(Error::NonFinite);
            }
            next[i] = if i >= 2 {
                raw
            } else {
                DiodeModel {
                    kelvin: model.kelvin,
                    saturation_current: model.saturation_current,
                    emission,
                    ..DiodeModel::default()
                }
                .limit(self.bias[i], raw)
            };
            done &=
                next[i].to_bits() == raw.to_bits() && tolerances.voltage_ok(self.bias[i], next[i]);
        }
        if done {
            let actual = Self::new(ctx, next)?;
            if !shared && let Some(h) = &actual.forward_hold {
                done &= tolerances.voltage_ok(0., h.correction);
            }
            done &= (self.series[1] - actual.series[1]).abs() <= 1e-10 * actual.series[1];
            for (row, estimate) in actual.currents(v).into_iter().zip(self.currents(v)) {
                done &= tolerances.current_ok(row.re, estimate.re);
            }
            if done {
                self.state = actual.state;
                self.base_caps = actual.base_caps;
            }
        }
        Ok((next, done))
    }
}
