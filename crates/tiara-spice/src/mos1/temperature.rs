//! Level 1 temperature preprocessing for a four-terminal silicon MOSFET.
use super::{Mos1Capacitances, Mos1Model};
use crate::{Error, thermal};

fn invalid() -> Error {
    Error::InvalidValue("Level 1 MOSFET temperature or model".into())
}

fn scaled(value: f64, factor: f64) -> Result<f64, Error> {
    let product = value * factor;
    if product.is_finite() && (product > 0. || value == 0.) {
        Ok(product)
    } else {
        Err(invalid())
    }
}

impl Mos1Capacitances {
    fn at_temperature(mut self, tnom: f64, kelvin: f64) -> Result<Self, Error> {
        // The bottom and sidewall start at the same potential, but their
        // distinct grading coefficients give different capacitance ratios.
        let mut side_potential = self.pb;
        if self.cj > 0. || self.cbd.unwrap_or_default() > 0. || self.cbs.unwrap_or_default() > 0. {
            let mut factor = 1.;
            thermal::depletion(tnom, kelvin, &mut self.pb, &mut factor, self.mj)?;
            self.cj = scaled(self.cj, factor)?;
            for cap in [&mut self.cbd, &mut self.cbs].into_iter().flatten() {
                *cap = scaled(*cap, factor)?;
            }
        }
        if self.cjsw > 0. {
            thermal::depletion(tnom, kelvin, &mut side_potential, &mut self.cjsw, self.mjsw)?;
            self.pb = side_potential;
        }
        Ok(self)
    }
}

impl Mos1Model {
    /// Derive effective Level 1 parameters from this nominal model.
    /// Always start from the original model for each sweep point.
    ///
    /// # Errors
    /// Returns an error for invalid parameters, temperatures at or below
    /// absolute zero, or unrepresentable effective device quantities.
    pub fn at_temperature(&self, kelvin: f64) -> Result<Self, Error> {
        if !self.valid() || kelvin <= 0. || !kelvin.is_finite() {
            return Err(invalid());
        }
        let tnom = self.kelvin;
        if tnom.to_bits() == kelvin.to_bits() {
            return Ok(*self);
        }
        let mut out = *self;
        out.kelvin = kelvin;
        let ratio = kelvin / tnom;
        let mobility = 1. / (ratio * ratio.sqrt());
        out.mobility = scaled(self.mobility, mobility)?;
        // When TOX is supplied, beta() derives an omitted KP from the
        // adjusted mobility. Without TOX the default KP needs scaling too.
        out.kp = match self.kp {
            Some(kp) => Some(scaled(kp, mobility)?),
            None if self.tox == 0. => Some(scaled(2e-5, mobility)?),
            None => None,
        };
        let gap = thermal::silicon_gap(kelvin);
        let reference = thermal::silicon_gap(tnom);
        let vt = thermal::voltage(kelvin);
        out.phi = (-3. * vt).mul_add(ratio.ln(), ratio.mul_add(self.phi - reference, gap));
        if out.phi <= 0. || !out.phi.is_finite() {
            return Err(invalid());
        }
        // VTO is signed. Only the surface and body-effect shifts change
        // sign with channel polarity. The half-gap shift does not.
        let body = self
            .gamma
            .mul_add(out.phi.sqrt() - self.phi.sqrt(), 0.5 * (out.phi - self.phi));
        out.vto = self
            .sign()
            .mul_add(body, 0.5_f64.mul_add(reference - gap, self.vto));
        let exponent = reference / thermal::voltage(tnom) - gap / vt;
        out.saturation_current =
            thermal::exponential(self.saturation_current, exponent).ok_or_else(invalid)?;
        out.js = thermal::exponential(self.js, exponent).ok_or_else(invalid)?;
        out.capacitances = self.capacitances.at_temperature(tnom, kelvin)?;
        if !out.valid() || (self.beta() > 0. && out.beta() == 0.) {
            return Err(invalid());
        }
        Ok(out)
    }
}
