//! One gate junction per end of the channel. The gate and channel rows
//! use intrinsic voltages even when the external pins include RD or RS.
use super::{BTreeMap, C, Circuit, Drive, Element, Error, Matrix};
use crate::{DiodeModel, JfetModel};

#[derive(Debug)]
pub(super) struct Bias<'a, 'm> {
    pub name: &'a str,
    pub(super) model: &'m JfetModel,
    pub(super) nodes: [usize; 3],
    pub(super) voltage: [f64; 2],
}

pub(super) fn devices<'a, 'm>(circuit: &'m Circuit<'a>) -> Vec<Bias<'a, 'm>> {
    circuit
        .devices
        .iter()
        .filter_map(|d| {
            let Element::Jfet(_, model) = &d.element else {
                return None;
            };
            Some(Bias {
                name: d.name,
                model,
                nodes: circuit.jfet_nodes[d.name],
                voltage: [0.; 2],
            })
        })
        .collect()
}

fn voltages([d, g, s]: [usize; 3], x: &[C]) -> [C; 2] {
    [x[g] - x[s], x[g] - x[d]]
}

impl Bias<'_, '_> {
    pub fn initialize(&mut self, dc: &[C]) {
        self.voltage = voltages(self.nodes, dc).map(|v| self.model.sign() * v.re);
    }

    pub fn stamp(&self, drive: &Drive<'_>) -> Result<Stamp, Error> {
        let [gs, gd] = self.voltage;
        let sign = self.model.sign();
        let channel = self.model.evaluate(self.voltage)?;
        let offset = if drive.ac {
            0.
        } else {
            sign * (-channel.gm).mul_add(gs, (-channel.gds).mul_add(gs - gd, channel.current))
        };
        let mut gates = [[C::ZERO; 2]; 2];
        let offsets = drive.jfet.get(self.name).copied().unwrap_or_default();
        for (i, (row, v)) in gates.iter_mut().zip(self.voltage).enumerate() {
            let (current, g) = self.model.junction(v)?;
            let (q, c) = if drive.ac || drive.s.re > 0. {
                self.model
                    .depletion(v, [self.model.cgs, self.model.cgd][i])?
            } else {
                (0., 0.)
            };
            let slope = C::from(g) + drive.s * c;
            let intercept = if drive.ac {
                0.
            } else {
                let displacement = drive.s.re.mul_add(q, offsets[i]);
                sign * (-slope.re).mul_add(v, current + displacement)
            };
            if !slope.is_finite() || !intercept.is_finite() {
                return Err(Error::NonFinite);
            }
            *row = [slope, intercept.into()];
        }
        Ok(Stamp {
            nodes: self.nodes,
            series: [self.model.rd, self.model.rs],
            gm: channel.gm,
            gds: channel.gds,
            offset: offset.into(),
            gates,
        })
    }

    pub fn update(
        &mut self,
        drive: &Drive<'_>,
        x: &[C],
        stamps: &BTreeMap<&str, Stamp>,
    ) -> Result<bool, Error> {
        let limiter = DiodeModel {
            kelvin: self.model.kelvin,
            emission: self.model.emission,
            saturation_current: self.model.saturation_current,
            ..DiodeModel::default()
        };
        let mut converged = true;
        for (old, v) in self.voltage.iter_mut().zip(voltages(self.nodes, x)) {
            let raw = self.model.sign() * v.re;
            if !raw.is_finite() {
                return Err(Error::NonFinite);
            }
            let next = limiter.limit(*old, raw);
            let tolerance = 1e-10_f64.mul_add(next.abs(), 1e-12);
            converged &= next.to_bits() == raw.to_bits() && (next - *old).abs() <= tolerance;
            *old = next;
        }
        if converged {
            let actual = self.stamp(drive)?.currents(x);
            let estimates = stamps[self.name].currents(x);
            for (value, approx) in actual.into_iter().zip(estimates) {
                let tolerance = 1e-9_f64.mul_add(value.re.abs().max(approx.re.abs()), 1e-13);
                converged &= (value.re - approx.re).abs() <= tolerance;
            }
        }
        Ok(converged)
    }
}

/// Normalized gate-source and gate-drain charges and their time derivatives.
#[derive(Clone, Copy, Default)]
pub(super) struct State {
    charge: [f64; 2],
    derivative: [f64; 2],
}

impl State {
    pub fn from_bias(model: &JfetModel, gs: f64, gd: f64) -> Result<Self, Error> {
        let sign = model.sign();
        let charge = [
            model.depletion(gs * sign, model.cgs)?.0,
            model.depletion(gd * sign, model.cgd)?.0,
        ];
        Ok(Self {
            charge,
            derivative: [0.; 2],
        })
    }

    pub fn history(self, slope: f64, trap: bool) -> [f64; 2] {
        std::array::from_fn(|i| {
            -slope.mul_add(self.charge[i], if trap { self.derivative[i] } else { 0. })
        })
    }
}

pub(super) struct Stamp {
    nodes: [usize; 3],
    series: [f64; 2],
    gm: f64,
    gds: f64,
    offset: C,
    gates: [[C; 2]; 2],
}

impl Stamp {
    pub fn state(
        &self,
        model: &JfetModel,
        x: &[C],
        slope: f64,
        offsets: [f64; 2],
    ) -> Result<State, Error> {
        let [gs, gd] = voltages(self.nodes, x);
        let mut state = State::from_bias(model, gs.re, gd.re)?;
        state.derivative = std::array::from_fn(|i| slope.mul_add(state.charge[i], offsets[i]));
        if !state.derivative.into_iter().all(f64::is_finite) {
            return Err(Error::NonFinite);
        }
        Ok(state)
    }

    pub fn load(&self, m: &mut Matrix, drain: usize, source: usize) {
        let [d, g, s] = self.nodes;
        for ((p, n), r) in [(drain, d), (source, s)].into_iter().zip(self.series) {
            if p != n {
                m.transconductance(p, n, p, n, r.recip().into());
            }
        }
        m.transconductance(d, s, g, s, self.gm.into());
        m.transconductance(d, s, d, s, self.gds.into());
        m.source(d, -self.offset);
        m.source(s, self.offset);
        for (n, [slope, offset]) in [s, d].into_iter().zip(self.gates) {
            m.transconductance(g, n, g, n, slope);
            m.source(g, -offset);
            m.source(n, offset);
        }
    }

    pub fn currents(&self, x: &[C]) -> [C; 3] {
        let [d, _, s] = self.nodes;
        let [gs, gd] = voltages(self.nodes, x);
        let [[ygs, igs], [ygd, igd]] = self.gates;
        let source_gate = ygs * gs + igs;
        let drain_gate = ygd * gd + igd;
        let channel = gs * self.gm + (x[d] - x[s]) * self.gds + self.offset;
        [
            channel - drain_gate,
            source_gate + drain_gate,
            -channel - source_gate,
        ]
    }
}
