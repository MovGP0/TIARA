//! Charge and capacitance at device temperature, following `SpiceSharp` Bipolars/Dynamic.
use super::Evaluation;
use crate::{Circuit, Error};

/// Optional unit-area BJT storage parameters. All voltages refer to the
/// intrinsic junctions, except for the external fraction of CJC.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BipolarDynamics {
    /// CJE and CJC in farads.
    pub cje: f64,
    pub cjc: f64,
    /// Junction built-in potentials in volts.
    pub vje: f64,
    pub vjc: f64,
    /// Junction grading coefficients.
    pub mje: f64,
    pub mjc: f64,
    /// Fraction of CJC at the internal base.
    pub xcjc: f64,
    /// Forward-bias depletion fit coefficient.
    pub fc: f64,
    /// Forward and reverse transit times in seconds.
    pub tf: f64,
    pub tr: f64,
    /// Forward transit bias coefficient, voltage scale and high-current scale.
    pub xtf: f64,
    pub vtf: f64,
    pub itf: f64,
    /// Excess phase in degrees at the transit frequency.
    pub ptf: f64,
}

impl Default for BipolarDynamics {
    fn default() -> Self {
        Self {
            cje: 0.,
            cjc: 0.,
            vje: 0.75,
            vjc: 0.75,
            mje: 0.33,
            mjc: 0.33,
            xcjc: 1.,
            fc: 0.5,
            tf: 0.,
            tr: 0.,
            xtf: 0.,
            vtf: 0.,
            itf: 0.,
            ptf: 0.,
        }
    }
}

/// Collector-to-substrate depletion parameters. Voltages reference the
/// intrinsic collector, on the transistor side of RC.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BipolarSubstrate {
    /// Zero-bias capacitance in farads (CJS or CCS).
    pub cjs: f64,
    /// Built-in potential in volts (VJS or PS).
    pub vjs: f64,
    /// Grading exponent (MJS or MS).
    pub mjs: f64,
}

impl Default for BipolarSubstrate {
    fn default() -> Self {
        Self {
            cjs: 0.,
            vjs: 0.75,
            mjs: 0.,
        }
    }
}

impl BipolarSubstrate {
    #[must_use]
    pub const fn valid(self) -> bool {
        self.cjs.is_finite()
            && self.cjs >= 0.
            && self.vjs.is_finite()
            && self.vjs > 0.
            && self.vjs.recip().is_finite()
            && self.mjs.is_finite()
            && self.mjs >= 0.
    }
}

#[derive(Default, Debug)]
pub struct Binding {
    junctions: Option<BipolarDynamics>,
    pub substrate: Option<(usize, BipolarSubstrate)>,
}

impl Binding {
    pub fn active(&self) -> [bool; 4] {
        let d = self.junctions.unwrap_or_default();
        [
            d.cje > 0. || d.tf > 0.,
            d.cjc * d.xcjc > 0. || d.tr > 0.,
            d.cjc * (1. - d.xcjc) > 0.,
            self.substrate.is_some_and(|(_, p)| p.cjs > 0.),
        ]
    }

    pub const fn forward_storage(&self) -> bool {
        matches!(self.junctions, Some(d) if d.tf > 0.)
    }

    pub fn delay(&self) -> f64 {
        self.junctions.as_ref().map_or(0., BipolarDynamics::delay)
    }

    pub fn storage(&self, point: &Evaluation, bias: [f64; 4]) -> Result<Storage, Error> {
        let [be, bc, bx, sc] = bias;
        let mut result = if let Some(params) = &self.junctions {
            params.storage(point, [be, bc, bx])?
        } else {
            Storage::default()
        };
        if let Some((_, params)) = self.substrate {
            // The substrate knee is zero, independent of the BE/BC fit coefficient.
            (result.charge[3], result.cap[3]) =
                depletion(sc, params.cjs, params.vjs, params.mjs, 0.);
            if !result.charge[3].is_finite() || !result.cap[3].is_finite() {
                return Err(Error::NonFinite);
            }
        }
        Ok(result)
    }
}

impl Circuit<'_> {
    /// Connect a substrate to an existing circuit node, including ground.
    /// Independent of [`Self::with_bipolar_dynamics`]. A DC solution still
    /// requires a conductive return path at the substrate.
    ///
    /// # Errors
    /// Rejects unknown nodes or transistors, invalid values and duplicate bindings.
    pub fn with_bipolar_substrate(
        mut self,
        name: &str,
        node: &str,
        params: BipolarSubstrate,
    ) -> Result<Self, Error> {
        let (&key, _) = self
            .bipolar_nodes
            .get_key_value(name)
            .ok_or_else(|| Error::Unknown(name.into()))?;
        let &s = self
            .nodes
            .get(node)
            .ok_or_else(|| Error::Unknown(node.into()))?;
        if !params.valid() {
            return Err(Error::InvalidValue(name.into()));
        }
        if self
            .dynamics
            .entry(key)
            .or_default()
            .substrate
            .replace((s, params))
            .is_some()
        {
            return Err(Error::Duplicate(name.into()));
        }
        if self.dynamic_issue.is_some() && params.cjs > 0. {
            self.dynamic_issue = crate::topology::problem(
                &self.devices,
                &self.nodes,
                &self.labels[..self.nodes.len()],
                Some(&self.dynamics),
            );
        }
        Ok(self)
    }

    pub(crate) fn substrate_node(&self, name: &str) -> usize {
        self.dynamics
            .get(name)
            .and_then(|b| b.substrate)
            .map_or(0, |(s, _)| s)
    }

    /// Attach junction charge storage and excess phase to a BJT.
    ///
    /// # Errors
    /// Rejects invalid values, unknown transistors and duplicate bindings.
    pub fn with_bipolar_dynamics(
        mut self,
        name: &str,
        params: BipolarDynamics,
    ) -> Result<Self, Error> {
        let (&key, _) = self
            .bipolar_nodes
            .get_key_value(name)
            .ok_or_else(|| Error::Unknown(name.into()))?;
        if !params.valid() {
            return Err(Error::InvalidValue(name.into()));
        }
        if self
            .dynamics
            .entry(key)
            .or_default()
            .junctions
            .replace(params)
            .is_some()
        {
            return Err(Error::Duplicate(name.into()));
        }
        Ok(self)
    }
}

#[derive(Default)]
pub struct Storage {
    // Normalized BE, BC, external base and substrate to internal collector.
    pub charge: [f64; 4],
    pub cap: [f64; 4],
    pub cross: f64,
}

// Integrate C(V) up to the knee. Above it continue with the tangent of
// the capacitance curve, keeping charge and both derivatives continuous.
fn depletion(voltage: f64, capacitance: f64, potential: f64, grading: f64, fc: f64) -> (f64, f64) {
    if capacitance == 0. {
        return (0., 0.);
    }
    let knee = fc * potential;
    let low = voltage.min(knee);
    let log = (-low / potential).ln_1p();
    let cap = capacitance * (-grading * log).exp();
    let exponent = 1. - grading;
    let q = -potential
        * capacitance
        * if exponent == 0. {
            log
        } else {
            (exponent * log).exp_m1() / exponent
        };
    let dv = voltage - low;
    let change = grading * dv / (potential - knee);
    (
        (0.5_f64.mul_add(change, 1.) * cap).mul_add(dv, q),
        cap * (1. + change),
    )
}

impl BipolarDynamics {
    #[must_use]
    pub fn valid(&self) -> bool {
        [
            self.tf,
            self.tr,
            self.cje,
            self.cjc,
            self.xtf,
            self.vtf,
            self.itf,
            self.ptf,
            self.delay(),
        ]
        .into_iter()
        .all(|v| v.is_finite() && v >= 0.)
            && [self.vje, self.vjc]
                .into_iter()
                .all(|v| v > 0. && v.is_finite() && v.recip().is_finite())
            && [self.mje, self.mjc]
                .into_iter()
                .all(|m| (0.0..1.).contains(&m))
            && (0.0..=0.9999).contains(&self.fc)
            && (0.0..=1.).contains(&self.xcjc)
    }

    pub(crate) fn delay(&self) -> f64 {
        self.ptf.to_radians() * self.tf
    }

    pub(crate) fn storage(
        &self,
        point: &Evaluation,
        [be, bc, bx]: [f64; 3],
    ) -> Result<Storage, Error> {
        let (qbe, cbe) = depletion(be, self.cje, self.vje, self.mje, self.fc);
        let (qbc, cbc) = depletion(bc, self.cjc * self.xcjc, self.vjc, self.mjc, self.fc);
        let (qbx, cbx) = depletion(bx, self.cjc * (1. - self.xcjc), self.vjc, self.mjc, self.fc);
        let (mut current, mut slope, mut cross) = (point.f.transport, point.f.slope, 0.);
        if be > 0. && self.tf > 0. {
            let inv = if self.vtf > 0. && self.xtf > 0. {
                (1.44 * self.vtf).recip()
            } else {
                0.
            };
            let ratio = if self.itf > 0. {
                current / (current + self.itf)
            } else {
                1.
            };
            let factor = self.xtf * (bc * inv).exp() * ratio * ratio;
            let stored = current * (1. + factor) / point.charge;
            let gain = factor.mul_add((-2_f64).mul_add(ratio, 3.), 1.);
            slope = (-stored).mul_add(point.dq[0], slope * gain) / point.charge;
            cross = self.tf * (-stored).mul_add(point.dq[1], current * factor * inv) / point.charge;
            current = stored;
        }
        let charge = [
            self.tf.mul_add(current, qbe),
            self.tr.mul_add(point.r.transport, qbc),
            qbx,
            0.,
        ];
        let cap = [
            self.tf.mul_add(slope, cbe),
            self.tr.mul_add(point.r.slope, cbc),
            cbx,
            0.,
        ];
        if !cross.is_finite() || !charge.into_iter().chain(cap).all(f64::is_finite) {
            return Err(Error::NonFinite);
        }
        Ok(Storage { charge, cap, cross })
    }
}
