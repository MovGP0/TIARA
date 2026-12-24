//! Stamp collector and base currents relative to the emitter. Both junction
//! voltages participate in the same Newton solve as the surrounding network.
use super::{C, Error, Matrix};
use crate::{BipolarModel, DiodeModel, bipolar::Terminal};

pub(super) struct Stamp {
    rows: [Terminal; 2],
    series: [f64; 3],
    bias: [f64; 2],
}

impl Stamp {
    pub fn new(model: &BipolarModel, bias: [f64; 2], ac: bool) -> Result<Self, Error> {
        let (mut rows, rb) = model.evaluate(bias)?;
        for row in &mut rows {
            let change = row.be.mul_add(bias[0], row.bc * bias[1]);
            row.current = if ac {
                0.
            } else {
                (-model.sign()).mul_add(change, row.current)
            };
        }
        Ok(Self {
            rows,
            bias,
            series: [model.collector_resistance, rb, model.emitter_resistance],
        })
    }

    pub fn load(&self, m: &mut Matrix, external: [usize; 3], internal: [usize; 3]) {
        for ((p, n), r) in external.into_iter().zip(internal).zip(self.series) {
            if p != n {
                m.transconductance(p, n, p, n, r.recip().into());
            }
        }
        let [c, b, e] = internal;
        for (p, row) in [c, b].into_iter().zip(&self.rows) {
            m.transconductance(p, e, b, e, row.be.into());
            m.transconductance(p, e, b, c, row.bc.into());
            m.source(p, (-row.current).into());
            m.source(e, row.current.into());
        }
    }

    pub fn currents(&self, [be, bc]: [C; 2]) -> [C; 3] {
        let [ic, ib] = self.rows.map(|row| be * row.be + bc * row.bc + row.current);
        [ic, ib, -(ic + ib)]
    }

    pub fn update(&self, model: &BipolarModel, v: [C; 2]) -> Result<([f64; 2], bool), Error> {
        let mut next = self.bias;
        let mut done = true;
        for (i, emission) in [model.forward_emission, model.reverse_emission]
            .into_iter()
            .enumerate()
        {
            let limiter = DiodeModel {
                saturation_current: model.saturation_current,
                emission,
                ..DiodeModel::default()
            };
            let raw = model.sign() * v[i].re;
            if !raw.is_finite() {
                return Err(Error::NonFinite);
            }
            next[i] = limiter.limit(self.bias[i], raw);
            done &= next[i].to_bits() == raw.to_bits()
                && (next[i] - self.bias[i]).abs() <= 1e-10_f64.mul_add(next[i].abs(), 1e-12);
        }
        if done {
            let (rows, rb) = model.evaluate(next)?;
            done &= (self.series[1] - rb).abs() <= 1e-10 * rb;
            for (row, estimate) in rows.iter().zip(self.currents(v)) {
                let tolerance = 1e-9_f64.mul_add(row.current.abs().max(estimate.re.abs()), 1e-13);
                done &= (estimate.re - row.current).abs() <= tolerance;
            }
        }
        Ok((next, done))
    }
}
