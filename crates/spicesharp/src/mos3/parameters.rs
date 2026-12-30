//! Level 3 process and temperature inputs from MIT `SpiceSharp` 3.2.3.
use crate::{
    Channel, Error, Mos1Flicker, Mos1Model, MosProcess,
    mos_channel::{EPSILON_SI, INTRINSIC_DENSITY},
    thermal,
};

/// Corrections already applied to the common device. Use
/// [`Mos3Model::with_adjustments`] to retain the drawn dimensions for noise.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Mos3Adjustment {
    length: f64,
    width: f64,
    threshold: f64,
    // Temperature conversion must leave the nominal density test unchanged.
    nominal_kelvin: Option<f64>,
}

/// Semi-empirical Level 3 MOSFET. All dimensions are in metres.
/// Use [`Self::from_doping`] for substrate-derived parameters or assign
/// explicit values to [`Self::common`] before applying mask corrections.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mos3Model {
    /// Includes the effective width, length before LD and signed VTO.
    /// Level 3 uses KAPPA with substrate doping for channel shortening.
    /// Leave LAMBDA at zero.
    pub common: Mos1Model,
    /// Drain feedback coefficient.
    pub eta: f64,
    /// Saturation field factor.
    pub kappa: f64,
    /// Mobility reduction per volt of gate overdrive.
    pub theta: f64,
    /// Fast surface state density in cm⁻².
    pub nfs: f64,
    /// Maximum drift velocity in m/s. Zero disables velocity saturation.
    pub vmax: f64,
    /// Junction depth.
    pub xj: f64,
    /// Narrow-channel threshold coefficient.
    pub delta: f64,
    /// Substrate doping in cm⁻³. Direct assignment leaves PHI, GAMMA and VTO intact.
    pub nsub: f64,
    /// Use the legacy saturation-field equations.
    pub bad_mos: bool,
    /// Select the `NgSpice` variant of `SpiceSharp`.
    pub ngspice: bool,
    /// Tracks geometry and temperature changes. Initialize with `Default`.
    pub adjustment: Mos3Adjustment,
}

impl Default for Mos3Model {
    fn default() -> Self {
        Self {
            common: Mos1Model {
                tox: 1e-7,
                ..Mos1Model::default()
            },
            eta: 0.,
            kappa: 0.2,
            theta: 0.,
            nfs: 0.,
            vmax: 0.,
            xj: 0.,
            delta: 0.,
            nsub: 0.,
            bad_mos: false,
            ngspice: false,
            adjustment: Mos3Adjustment::default(),
        }
    }
}

fn invalid() -> Error {
    Error::InvalidValue("Level 3 MOSFET temperature or model".into())
}

impl Mos3Model {
    /// Construct a nominal `Spice3f5` model with PHI, GAMMA and signed VTO
    /// calculated from oxide thickness, NSUB (cm⁻³), TPG and NSS (cm⁻²).
    /// Level 3 leaves the bottom junction capacitance at zero by default.
    ///
    /// # Errors
    /// Rejects invalid process data, including doping at or below the
    /// intrinsic density and gate materials outside −1, 0 and +1.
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
        .with_process(MosProcess {
            gate_type,
            nss,
            ..Default::default()
        })
    }

    /// Resolve nominal PHI, GAMMA and VTO using NSUB and the selected
    /// version's intrinsic carrier density. Explicit overrides are applied
    /// before calculating the threshold. Omitted CJ retains its prior value.
    ///
    /// # Errors
    /// Rejects missing doping, invalid process data or invalid dimensions.
    pub fn with_process(mut self, mut process: MosProcess) -> Result<Self, Error> {
        if !self.valid() || self.adjustment.nominal_kelvin.is_some() {
            return Err(invalid());
        }
        let ni = self.intrinsic_density();
        process.cj.get_or_insert(self.common.capacitances.cj);
        process.apply(&mut self.common, self.nsub, ni)?;
        self.common.vto += self.adjustment.threshold;
        self.valid().then_some(self).ok_or_else(invalid)
    }

    /// Apply XL, WD, XW (metres) and DELVT0 (volts) to the drawn geometry
    /// and signed threshold. Repeated calls replace the prior corrections.
    /// The common model still applies LD at each end of the channel.
    ///
    /// # Errors
    /// Rejects nonfinite adjustments, invalid drawn dimensions, and
    /// nonpositive effective width or length.
    pub fn with_adjustments(
        mut self,
        xl: f64,
        wd: f64,
        xw: f64,
        delvt0: f64,
    ) -> Result<Self, Error> {
        let width = (-2_f64).mul_add(wd, xw);
        let previous = self.adjustment;
        let g = &mut self.common.geometry;
        g.width += width - previous.width;
        g.length += xl - previous.length;
        self.common.vto += delvt0 - previous.threshold;
        self.adjustment = Mos3Adjustment {
            length: xl,
            width,
            threshold: delvt0,
            ..previous
        };
        self.valid().then_some(self).ok_or_else(invalid)
    }

    fn intrinsic_density(&self) -> f64 {
        if !self.ngspice {
            return INTRINSIC_DENSITY;
        }
        let t = self.adjustment.nominal_kelvin.unwrap_or(self.common.kelvin);
        let ratio = t / 300.;
        let exponent = 0.5 * thermal::silicon_gap(t) * (ratio - 1.) / thermal::voltage(t);
        INTRINSIC_DENSITY * ratio * ratio.sqrt() * exponent.exp()
    }

    pub(crate) fn effective_common(&self) -> Mos1Model {
        let mut common = self.common;
        if common.flicker_coefficient > 0. {
            common.flicker_law.get_or_insert(Mos1Flicker::SpiceSharp);
        }
        // Level3/Biasing.cs selects JS only when both junctions have area.
        // Preserve invalid values so they are still caught by validation.
        if common.geometry.area.contains(&0.) && common.js > 0. && common.js.is_finite() {
            common.js = 0.;
        }
        common
    }

    // Level 3 flicker uses drawn W and L - 2 LD, without the mask
    // corrections or the parallel multiplier used in the channel law.
    pub(crate) const fn noise_dimensions(&self) -> [f64; 2] {
        let [width, length] = self.drawn();
        [width, (-2_f64).mul_add(self.common.ld, length)]
    }

    const fn drawn(&self) -> [f64; 2] {
        let g = self.common.geometry;
        [
            g.width - self.adjustment.width,
            g.length - self.adjustment.length,
        ]
    }

    pub(super) const fn alpha(&self) -> f64 {
        if self.nsub == 0. {
            0.
        } else {
            2. * EPSILON_SI / (thermal::Q * self.nsub * 1e6)
        }
    }

    pub(super) const fn narrow_factor(&self) -> f64 {
        std::f64::consts::FRAC_PI_2 * self.delta * EPSILON_SI
            / self.common.oxide()
            / self.common.geometry.width
    }

    /// Validate an explicitly supplied NSUB at nominal temperature, before
    /// any instance dimensions or mask corrections are available.
    #[must_use]
    pub fn valid_doping(&self) -> bool {
        self.nsub > self.intrinsic_density()
            && (self.nsub * 1e6).is_finite()
            && self.alpha().is_finite()
            && self.alpha() > 0.
    }

    /// Validate process data and the dimensions used by channel and noise laws.
    #[must_use]
    pub fn valid(&self) -> bool {
        let m = self.effective_common();
        let positive = |v: f64| v.is_finite() && v > 0.;
        m.valid()
            && m.lambda == 0.
            && m.oxide() > 0.
            && m.mobility > 0.
            && self.eta.is_finite()
            && positive(1. + self.narrow_factor())
            && self.drawn().into_iter().all(positive)
            && (m.flicker_coefficient == 0.
                || m.flicker_law != Some(Mos1Flicker::SpiceSharp)
                || self.noise_dimensions().into_iter().all(positive))
            && (self.nsub == 0. || self.valid_doping())
            && [self.kappa, self.theta, self.nfs, self.vmax, self.xj]
                .into_iter()
                .all(|v| v.is_finite() && v >= 0.)
    }

    /// Convert a nominal device to its operating temperature, in kelvin.
    /// Always start from the nominal model for each point of a sweep.
    ///
    /// # Errors
    /// Rejects invalid nominal data, nonpositive temperatures and
    /// unrepresentable temperature-adjusted properties.
    pub fn at_temperature(&self, kelvin: f64) -> Result<Self, Error> {
        if !self.valid() {
            return Err(invalid());
        }
        let mut nominal = self.common;
        nominal.flicker_law = self.effective_common().flicker_law;
        let mut common = nominal.at_temperature(kelvin).map_err(|_| invalid())?;
        common.flicker_law = self.common.flicker_law;
        // Level 3 reports PB at the device temperature even when no
        // depletion storage was requested.
        let mut potential = nominal.capacitances.pb;
        let mut scale = 1.;
        thermal::depletion(
            nominal.kelvin,
            kelvin,
            &mut potential,
            &mut scale,
            nominal.capacitances.mj,
        )?;
        common.capacitances.pb = potential;
        let mut adjusted = Self { common, ..*self };
        if kelvin.to_bits() != self.common.kelvin.to_bits() {
            adjusted
                .adjustment
                .nominal_kelvin
                .get_or_insert(self.common.kelvin);
        }
        adjusted.valid().then_some(adjusted).ok_or_else(invalid)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noise_uses_drawn_area_and_channel_uses_mask_dimensions() -> Result<(), Error> {
        let mut m = Mos3Model {
            nsub: 2e16,
            delta: 0.7,
            ..Default::default()
        };
        m.common.geometry.width = 3e-6;
        m.common.geometry.length = 5e-6;
        m.common.geometry.multiplier = 3.;
        m.common.ld = 0.5e-6;
        m.common.flicker_coefficient = 1e-25;
        let changed = m.with_adjustments(1e-6, 0.25e-6, 1.5e-6, 0.)?;
        let [w, l] = changed.noise_dimensions();
        assert!((w - 3e-6).abs() < 1e-20 && (l - 4e-6).abs() < 1e-20);
        assert!((changed.common.length() - 5e-6).abs() < 1e-20);
        assert!((changed.common.geometry.width - 4e-6).abs() < 1e-20);
        // Silicon to oxide permittivity ratio = 3.
        let narrow = 1.5 * std::f64::consts::PI * m.delta * m.common.tox / 4e-6;
        assert!((changed.narrow_factor() - narrow).abs() < 1e-15);
        assert!((changed.alpha() * thermal::Q * 1e22 / EPSILON_SI - 1.).abs() < 1e-14);
        assert_eq!(
            changed.effective_common().flicker_law,
            Some(Mos1Flicker::SpiceSharp)
        );
        Ok(())
    }

    #[test]
    fn density_needs_two_junction_areas() {
        let mut m = Mos3Model::default();
        m.common.js = 5.;
        m.common.saturation_current = 1e-14;
        for areas in [[0., 0.], [1e-12, 0.], [0., 1e-12]] {
            m.common.geometry.area = areas;
            assert_eq!(
                m.effective_common().saturation().map(f64::to_bits),
                [1e-14_f64.to_bits(); 2]
            );
        }
        m.common.geometry.area = [1e-12, 2e-12];
        let [drain, source] = m.effective_common().saturation();
        assert!((drain - 5e-12).abs() < 1e-25 && (source - 1e-11).abs() < 1e-25);
        m.common.geometry.area = [0.; 2];
        m.common.js = -1.;
        assert!(!m.valid());
    }
}
