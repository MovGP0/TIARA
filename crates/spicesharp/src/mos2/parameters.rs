//! Level 2 process parameters from the MIT `SpiceSharp` 3.2.3 model.
//! The oxide, charge and thermal constants follow the other TIARA devices.
use crate::{Channel, Error, Mos1Flicker, Mos1Model, thermal};

pub(super) const EPSILON_SI: f64 = 11.7 * 8.854_187_818_8e-12;
const INTRINSIC_DENSITY: f64 = 1.45e10;

/// Inputs for nominal Level 2 substrate calculations. An explicit PHI or
/// GAMMA also changes the derived threshold. Explicit zeroes are meaningful.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mos2Process {
    /// Gate material TPG (−1, 0 or +1).
    pub gate_type: i8,
    /// Fixed surface state density in cm⁻².
    pub nss: f64,
    pub phi: Option<f64>,
    pub gamma: Option<f64>,
    pub vto: Option<f64>,
    pub cj: Option<f64>,
}

impl Default for Mos2Process {
    fn default() -> Self {
        Self {
            gate_type: 1,
            nss: 0.,
            phi: None,
            gamma: None,
            vto: None,
            cj: None,
        }
    }
}

/// Four-terminal Level 2 MOSFET.
///
/// Geometry and junction parameters use the same units as [`Mos1Model`].
/// Start with [`Self::default`] for
/// explicit parameters or [`Self::from_doping`] for process-derived defaults.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mos2Model {
    /// Level 2 requires positive oxide thickness, by default 100 nm.
    pub common: Mos1Model,
    /// Narrow-channel threshold coefficient.
    pub delta: f64,
    /// Critical transverse field for mobility degradation, V/cm.
    pub ucrit: f64,
    /// Exponent of the mobility degradation law.
    pub uexp: f64,
    /// Effective channel charge coefficient.
    pub neff: f64,
    /// Fast surface state density, cm⁻².
    pub nfs: f64,
    /// Maximum carrier drift velocity in m/s. Zero disables velocity saturation.
    pub vmax: f64,
    /// Junction depth in metres.
    pub xj: f64,
    /// Substrate doping in cm⁻³. Zero omits doping-dependent shortening.
    /// Setting this field alone preserves PHI, GAMMA, VTO and CJ.
    pub nsub: f64,
}

impl Default for Mos2Model {
    fn default() -> Self {
        Self {
            common: Mos1Model {
                tox: 1e-7,
                ..Mos1Model::default()
            },
            delta: 0.,
            ucrit: 1e4,
            uexp: 0.,
            neff: 1.,
            nfs: 0.,
            vmax: 0.,
            xj: 0.,
            nsub: 0.,
        }
    }
}

fn invalid() -> Error {
    Error::InvalidValue("Level 2 MOSFET temperature or model".into())
}

impl Mos2Model {
    /// Construct a nominal model with PHI, GAMMA, signed VTO and bottom
    /// junction capacitance per area CJ derived from substrate doping.
    ///
    /// Supply oxide thickness in metres, NSUB in cm⁻³ and the fixed surface
    /// state density NSS in cm⁻². TPG is 0 for aluminium, +1 for polysilicon
    /// of opposite type to the substrate and −1 for the same type.
    ///
    /// # Errors
    /// Rejects invalid process parameters, including NSUB at or below the
    /// intrinsic density of 1.45 × 10¹⁰ cm⁻³.
    pub fn from_doping(
        channel: Channel,
        kelvin: f64,
        tox: f64,
        nsub: f64,
        gate_type: i8,
        nss: f64,
    ) -> Result<Self, Error> {
        Self {
            common: Mos1Model {
                kelvin,
                channel,
                tox,
                ..Mos1Model::default()
            },
            nsub,
            ..Self::default()
        }
        .with_process(Mos2Process {
            gate_type,
            nss,
            ..Default::default()
        })
    }

    /// Resolve PHI, GAMMA, VTO and CJ from process overrides or substrate
    /// data, using this model's nominal temperature, TOX, NSUB and PB.
    ///
    /// # Errors
    /// Rejects missing doping, invalid process data or invalid dimensions.
    pub fn with_process(mut self, process: Mos2Process) -> Result<Self, Error> {
        let Mos2Process {
            gate_type,
            nss,
            phi,
            gamma,
            vto,
            cj,
        } = process;
        let nsub = self.nsub;
        if !self.valid()
            || nsub == 0.
            || !(-1..=1).contains(&gate_type)
            || !nss.is_finite()
            || nss < 0.
        {
            return Err(invalid());
        }
        let m = &mut self.common;
        let kelvin = m.kelvin;
        let cox = m.oxide();
        let charge = thermal::Q * nsub * 1e6;
        m.phi = phi.unwrap_or_else(|| {
            (2. * thermal::voltage(kelvin) * (nsub / INTRINSIC_DENSITY).ln()).max(0.1)
        });
        m.gamma = gamma.unwrap_or_else(|| (2. * EPSILON_SI * charge).sqrt() / cox);
        m.capacitances.cj =
            cj.unwrap_or_else(|| (EPSILON_SI * charge / (2. * m.capacitances.pb)).sqrt());

        let half_gap = 0.5 * thermal::silicon_gap(kelvin);
        let gate = if gate_type == 0 {
            3.2
        } else {
            (-m.sign() * f64::from(gate_type)).mul_add(half_gap, 3.25 + half_gap)
        };
        let substrate = (0.5 * m.sign()).mul_add(m.phi, 3.25 + half_gap);
        let flat_band = (-thermal::Q * 1e4 / cox).mul_add(nss, gate - substrate);
        m.vto = vto.unwrap_or_else(|| {
            m.sign()
                .mul_add(m.gamma.mul_add(m.phi.sqrt(), m.phi), flat_band)
        });
        self.valid().then_some(self).ok_or_else(invalid)
    }

    pub(crate) fn effective_common(&self) -> Mos1Model {
        let mut common = self.common;
        if common.flicker_coefficient > 0. {
            common.flicker_law.get_or_insert(Mos1Flicker::SpiceSharp);
        }
        common
    }

    // One device's width. Parallel copies each retain their edge fields.
    pub(super) fn narrow_factor(&self) -> f64 {
        std::f64::consts::FRAC_PI_4 * self.delta * EPSILON_SI
            / self.common.oxide()
            / self.common.geometry.width
    }

    pub(super) fn depletion_width(&self) -> f64 {
        if self.nsub == 0. {
            0.
        } else {
            (2. * EPSILON_SI / (thermal::Q * self.nsub * 1e6)).sqrt()
        }
    }

    /// Check model data and the effective dimensions used by the channel law.
    #[must_use]
    pub fn valid(&self) -> bool {
        self.effective_common().valid()
            && self.common.oxide() > 0.
            && self.common.mobility > 0.
            && (self.nsub == 0. || (self.nsub > INTRINSIC_DENSITY && (self.nsub * 1e6).is_finite()))
            && [self.ucrit, self.neff, 1. + self.narrow_factor()]
                .into_iter()
                .all(|v| v.is_finite() && v > 0.)
            && [self.uexp, self.nfs, self.vmax, self.xj]
                .into_iter()
                .all(|v| v.is_finite() && v >= 0.)
    }

    /// Derive effective parameters at the requested device temperature in
    /// kelvin. Use the original nominal model for every sweep point.
    ///
    /// # Errors
    /// Rejects invalid nominal data, nonpositive temperatures and
    /// unrepresentable temperature-adjusted properties.
    pub fn at_temperature(&self, kelvin: f64) -> Result<Self, Error> {
        if !self.valid() {
            return Err(invalid());
        }
        let mut common = self
            .effective_common()
            .at_temperature(kelvin)
            .map_err(|_| invalid())?;
        common.flicker_law = self.common.flicker_law;
        // The channel shortening limit uses PB even when every body
        // capacitance vanishes. The common model can skip PB in that case.
        let mut potential = self.common.capacitances.pb;
        let mut scale = 1.;
        thermal::depletion(
            self.common.kelvin,
            kelvin,
            &mut potential,
            &mut scale,
            self.common.capacitances.mj,
        )?;
        common.capacitances.pb = potential;
        let adjusted = Self { common, ..*self };
        adjusted.valid().then_some(adjusted).ok_or_else(invalid)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn geometry_scales_with_single_finger_width_and_substrate_charge() {
        let mut model = Mos2Model {
            nsub: 2e16,
            delta: 0.6,
            ..Mos2Model::default()
        };
        let depth = model.depletion_width();
        let narrow = model.narrow_factor();
        // The oxide and silicon permittivities reduce to a ratio of 1:3.
        let expected = 0.75 * std::f64::consts::PI * model.delta * model.common.tox
            / model.common.geometry.width;
        assert!((narrow - expected).abs() < 1e-15);
        assert!((depth.powi(2) * thermal::Q * 2e22 / EPSILON_SI - 2.).abs() < 1e-14);
        model.common.geometry.multiplier = 3.;
        model.common.geometry.width *= 2.;
        model.nsub *= 4.;
        assert!((model.depletion_width() - depth / 2.).abs() < 1e-18);
        assert!((model.narrow_factor() - narrow / 2.).abs() < 1e-15);
        model.nsub = 0.;
        assert!(model.depletion_width().abs() < f64::EPSILON);
    }
}
