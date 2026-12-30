//! Full Meyer capacitances and integrated bulk depletion charge.
use super::{Mos1Model, OperatingPoint};
use crate::Error;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mos1Capacitances {
    /// Gate overlaps per metre of width (source, drain) or effective length (bulk).
    pub cgso: f64,
    pub cgdo: f64,
    pub cgbo: f64,
    /// Explicit bottom capacitances override CJ times area.
    pub cbd: Option<f64>,
    pub cbs: Option<f64>,
    pub cj: f64,
    pub cjsw: f64,
    pub pb: f64,
    pub fc: f64,
    pub mj: f64,
    pub mjsw: f64,
}
impl Default for Mos1Capacitances {
    fn default() -> Self {
        Self {
            cgso: 0.,
            cgdo: 0.,
            cgbo: 0.,
            cbd: None,
            cbs: None,
            cj: 0.,
            cjsw: 0.,
            pb: 0.8,
            fc: 0.5,
            mj: 0.5,
            mjsw: 0.33,
        }
    }
}

impl Mos1Capacitances {
    pub(super) fn valid(&self) -> bool {
        self.pb.is_finite()
            && self.pb > 0.
            && self.pb.recip().is_finite()
            && [self.fc, self.mj, self.mjsw]
                .into_iter()
                .all(|v| (0.0..1.).contains(&v))
            && [self.cgso, self.cgdo, self.cgbo, self.cj, self.cjsw]
                .into_iter()
                .chain(self.cbd)
                .chain(self.cbs)
                .all(|c| c.is_finite() && c >= 0.)
    }

    fn depletion(&self, v: f64, zero: f64, grading: f64) -> (f64, f64) {
        if zero == 0. {
            return (0., 0.);
        }
        let log = (-(v / self.pb).min(self.fc)).ln_1p();
        let base = -self.pb * zero * ((1. - grading) * log).exp_m1() / (1. - grading);
        let c = zero * (-grading * log).exp();
        // Continue C along its tangent above FC * PB and integrate that line.
        let excess = (-self.fc).mul_add(self.pb, v).max(0.);
        let change = c * grading * excess / (self.pb * (1. - self.fc));
        (0.5_f64.mul_add(change, c).mul_add(excess, base), c + change)
    }
}

/// Branch order is GS, GD, GB, BS, BD. Meyer charge increments depend
/// on both endpoints. Only the junction charges are absolute.
#[derive(Clone, Copy, Default)]
pub struct Storage {
    pub voltage: [f64; 5],
    pub capacitance: [f64; 5],
    pub charge: [f64; 2],
}

impl Mos1Model {
    pub(crate) const fn gate_storage(&self) -> bool {
        self.tox > 0.
            || self.capacitances.cgso > 0.
            || self.capacitances.cgdo > 0.
            || self.capacitances.cgbo > 0.
    }
    // Each row contains C and its slopes in oriented VGS, VDS, VBS.
    // A 25 mV floor in the Meyer partition (as in ngspice DEVqmeyer)
    // lets the terminals share the inversion layer continuously near VDS=0.
    fn gate_caps(&self, point: &OperatingPoint) -> [(f64, [f64; 3]); 3] {
        const FLOOR: f64 = 0.025;
        let g = self.geometry;
        let c = &self.capacitances;
        let oxide = self.oxide() * self.length() * g.width;
        let u = point.overdrive;
        let vd = point.controls[1];
        let bulk = (-u / self.phi).clamp(0., 1.);
        let db = if u < 0. && u > -self.phi {
            -oxide / self.phi
        } else {
            0.
        };
        let mobile = 2.0_f64.mul_add(-bulk, 1.).max(0.) * oxide * 2. / 3.;
        let dm = if bulk < 0.5 { -4. * db / 3. } else { 0. };
        let limit = point.pinch_off.max(FLOOR);
        let ratio = (vd / limit).min(1.);
        let x = 1. / (2. - ratio);
        let dx = if vd < limit { x * x / limit } else { 0. };
        let ds = if point.pinch_off > FLOOR {
            -ratio * dx
        } else {
            0.
        };
        // Source and drain fractions are 1-(1-x)^2 and 1-x^2.
        let partition = |z: f64, dz: f64| {
            let weight = z.mul_add(-z, 1.);
            let slope = -2. * z * dz * mobile;
            let gradients = std::array::from_fn(|i| {
                let change = ds.mul_add(point.pinch_slopes[i], if i == 1 { dx } else { 0. });
                (dm * weight).mul_add(point.overdrive_slopes[i], slope * change)
            });
            (mobile * weight, gradients)
        };
        let mut rows = [
            partition(1. - x, -1.),
            partition(x, 1.),
            (bulk * oxide, point.overdrive_slopes.map(|v| db * v)),
        ];
        if point.reverse {
            rows.swap(0, 1);
        }
        let overlaps = [c.cgso * g.width, c.cgdo * g.width, c.cgbo * self.length()];
        for ((cap, slopes), overlap) in rows.iter_mut().zip(overlaps) {
            *cap = (*cap + overlap) * g.multiplier;
            *slopes = slopes.map(|value| value * g.multiplier);
        }
        rows
    }

    pub(crate) fn gate_gradients(&self, point: &OperatingPoint) -> [[f64; 3]; 3] {
        self.gate_caps(point).map(|(_, gradients)| gradients)
    }

    pub(crate) fn storage(
        &self,
        voltage: [f64; 5],
        point: &OperatingPoint,
    ) -> Result<Storage, Error> {
        let g = self.geometry;
        let c = &self.capacitances;
        let mut state = Storage {
            voltage,
            ..Storage::default()
        };
        state.capacitance[..3].copy_from_slice(&self.gate_caps(point).map(|row| row.0));
        for (i, end) in [1, 0].into_iter().enumerate() {
            let bottom = [c.cbd, c.cbs][end].unwrap_or(c.cj * g.area[end]);
            let (q, cj) = c.depletion(voltage[3 + i], bottom, c.mj);
            let (wall, cw) = c.depletion(voltage[3 + i], c.cjsw * g.perimeter[end], c.mjsw);
            state.charge[i] = (q + wall) * g.multiplier;
            state.capacitance[3 + i] = (cj + cw) * g.multiplier;
        }
        if !voltage
            .into_iter()
            .chain(state.capacitance)
            .chain(state.charge)
            .all(f64::is_finite)
        {
            return Err(Error::NonFinite);
        }
        Ok(state)
    }
}
