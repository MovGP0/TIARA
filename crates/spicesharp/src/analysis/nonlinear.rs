//! Newton iteration using the junction voltage as a local unknown. Eliminate
//! the series resistance analytically so it needs no synthetic public node.
use super::{BTreeMap, C, Circuit, Drive, Element, Error, Matrix};
use crate::DiodeModel;

pub(super) type Stamps<'a> = BTreeMap<&'a str, Stamp>;
pub(super) struct Stamp {
    pub admittance: C,
    pub offset: C,
    junction: f64,
    conductance: f64,
    intercept: f64,
}

impl Stamp {
    fn new(model: &DiodeModel, v: f64, drive: &Drive<'_>, name: &str) -> Result<Self, Error> {
        let state = model.junction(v)?;
        let intrinsic = drive.s * state.capacitance + state.conductance;
        let series = intrinsic * model.resistance + C::ONE;
        let intercept = if drive.ac {
            0.
        } else {
            let current = drive.s.re.mul_add(state.charge, state.current) + drive.history(name).re;
            (-intrinsic.re).mul_add(v, current)
        };
        let admittance = intrinsic.fdiv(series);
        let offset = C::from(intercept).fdiv(series);
        if !admittance.is_finite() || !offset.is_finite() {
            return Err(Error::NonFinite);
        }
        Ok(Self {
            admittance,
            offset,
            junction: v,
            conductance: intrinsic.re,
            intercept,
        })
    }

    pub fn current(&self, terminal: C) -> C {
        self.admittance * terminal + self.offset
    }

    fn update(
        &self,
        model: &DiodeModel,
        terminal: f64,
        drive: &Drive<'_>,
        name: &str,
    ) -> Result<(f64, bool), Error> {
        let rs = model.resistance;
        let raw = (-rs).mul_add(self.intercept, terminal) / rs.mul_add(self.conductance, 1.);
        if !raw.is_finite() {
            return Err(Error::NonFinite);
        }
        let next = model.limit(self.junction, raw);
        // A limited step cannot be accepted, even when the update is tiny.
        if next.to_bits() != raw.to_bits()
            || (next - self.junction).abs() > 1e-10_f64.mul_add(next.abs(), 1e-12)
        {
            return Ok((next, false));
        }
        let j = model.junction(next)?;
        let actual = drive.s.re.mul_add(j.charge, j.current) + drive.history(name).re;
        let estimated = self.current(terminal.into()).re;
        let tolerance = 1e-9_f64.mul_add(actual.abs().max(estimated.abs()), 1e-13);
        Ok((next, (actual - estimated).abs() <= tolerance))
    }
}

impl<'a> Circuit<'a> {
    pub(super) fn iterate(&self, drive: &Drive<'_>) -> Result<(Vec<C>, Stamps<'a>), Error> {
        let junctions: Vec<_> = self
            .devices
            .iter()
            .filter_map(|d| match &d.element {
                Element::Diode(model) => Some((d, model)),
                _ => None,
            })
            .collect();
        let mut bias = vec![0.; junctions.len()];
        if drive.ac && !junctions.is_empty() {
            // The AC excitation never changes the DC operating point.
            let point = self.op()?;
            for ((d, model), v) in junctions.iter().zip(&mut bias) {
                let terminal = point.voltages[self.labels[d.p]] - point.voltages[self.labels[d.n]];
                *v = (-model.resistance).mul_add(point.currents[d.name], terminal);
            }
        }
        let mut last = "";
        for _ in 0..150 {
            let mut matrix = Matrix::new(self.labels.len())?;
            let mut diodes = Stamps::new();
            for ((d, model), &v) in junctions.iter().zip(&bias) {
                diodes.insert(d.name, Stamp::new(model, v, drive, d.name)?);
            }
            for d in &self.devices {
                self.stamp(&mut matrix, d, drive, &diodes);
            }
            let x = matrix.solve(&self.labels)?;
            if drive.ac || junctions.is_empty() {
                return Ok((x, diodes));
            }
            let mut converged = true;
            for ((d, model), v) in junctions.iter().zip(&mut bias) {
                let terminal = x[d.p].re - x[d.n].re;
                let (next, done) = diodes[d.name].update(model, terminal, drive, d.name)?;
                *v = next;
                if !done {
                    converged = false;
                    last = d.name;
                }
            }
            if converged {
                return Ok((x, diodes));
            }
        }
        Err(Error::NoConvergence(last.into()))
    }
}
