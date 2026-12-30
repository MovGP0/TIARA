//! Channel quantities common to the Level 2 and 3 models.
mod process;
mod slopes;
use crate::{Error, mos1::OperatingPoint};
pub use process::{EPSILON_SI, INTRINSIC_DENSITY, MosProcess};
pub use slopes::Value;

/// Intrinsic MOS channel observables. The drain current and its
/// derivatives exclude junction leakage and displacement currents.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MosBias {
    /// True if the drawn drain acts as the conducting source.
    pub reverse: bool,
    /// Signed current entering the drawn drain, in amperes.
    pub current: f64,
    /// Derivatives of drain current with respect to the drawn gate,
    /// drain and bulk voltages at fixed source, in siemens.
    pub gm: f64,
    pub gds: f64,
    pub gmb: f64,
    /// Signed gate voltage at onset, relative to the conducting source.
    pub von: f64,
    /// Signed drain voltage at pinch-off, relative to the conducting source.
    pub vdsat: f64,
}

impl MosBias {
    pub(crate) fn physical(point: &OperatingPoint, onset: f64, sign: f64) -> Result<Self, Error> {
        let [gate, drain, body] = point.gains;
        let (current, gm, gds, gmb) = if point.reverse {
            (-sign * point.current, -gate, gate + drain + body, -body)
        } else {
            (sign * point.current, gate, drain, body)
        };
        let von = sign * onset;
        let vdsat = sign * point.pinch_off;
        if ![current, gm, gds, gmb, von, vdsat]
            .into_iter()
            .all(f64::is_finite)
        {
            return Err(Error::NonFinite);
        }
        Ok(Self {
            reverse: point.reverse,
            current,
            gm,
            gds,
            gmb,
            von,
            vdsat,
        })
    }
}

// Continue the depletion approximation rationally through forward bias.
// Return the root and its partial derivative with respect to body voltage.
// Level 2 uses this derivative in the subthreshold swing itself.
pub fn surface(phi: f64, bias: Value) -> (Value, Value) {
    if bias.v <= 0. {
        let root = (phi - bias).sqrt();
        (root, -0.5 / root)
    } else {
        let root = phi.sqrt() / (1. + bias * (0.5 / phi));
        (root, root * root * (-0.5 / (phi * phi.sqrt())))
    }
}
