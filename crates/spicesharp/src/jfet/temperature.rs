//! Level 1 JFET temperature laws. The reference model stays unchanged.
use super::JfetModel;
use crate::{Error, thermal};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct JfetTemperature {
    /// EG (eV) and the explicitly specified XTI power (zero if omitted).
    pub activation_energy: f64,
    pub saturation_exponent: f64,
    /// Additive threshold slope in V/K (VTOTC or negative TCV).
    pub threshold_slope: f64,
    /// BEX, the exponent of the absolute temperature ratio.
    pub beta_exponent: f64,
    /// BETATCE, percent per kelvin, replaces the BEX power law.
    pub beta_percent: Option<f64>,
}

impl Default for JfetTemperature {
    fn default() -> Self {
        Self {
            activation_energy: 1.11,
            saturation_exponent: 0.,
            threshold_slope: 0.,
            beta_exponent: 0.,
            beta_percent: None,
        }
    }
}

fn invalid() -> Error {
    Error::InvalidValue("JFET temperature or model".into())
}

fn scaled(value: f64, exponent: f64) -> Result<f64, Error> {
    if value == 0. || exponent == 0. {
        return Ok(value);
    }
    let result = (value.ln() + exponent).exp();
    if result > 0. && result.is_finite() {
        Ok(result)
    } else {
        Err(invalid())
    }
}

impl JfetTemperature {
    /// Evaluate nominal inputs once at the requested absolute temperature.
    /// RD and RS are temperature independent in this model.
    ///
    /// # Errors
    /// Invalid or unrepresentable physical parameters are rejected.
    pub fn at(&self, nominal: &JfetModel, kelvin: f64) -> Result<JfetModel, Error> {
        if !nominal.valid()
            || kelvin <= 0.
            || self.activation_energy < 0.
            || ![
                kelvin,
                self.activation_energy,
                self.saturation_exponent,
                self.threshold_slope,
                self.beta_exponent,
                self.beta_percent.unwrap_or_default(),
            ]
            .into_iter()
            .all(f64::is_finite)
        {
            return Err(invalid());
        }
        let mut m = *nominal;
        let tnom = nominal.kelvin;
        if tnom.to_bits() == kelvin.to_bits() {
            return Ok(m);
        }
        m.kelvin = kelvin;
        let dt = kelvin - tnom;
        let frac = dt / tnom;
        let log_ratio = frac.ln_1p();
        let log_is = self.saturation_exponent.mul_add(
            log_ratio,
            self.activation_energy * frac / m.gate_voltage_scale(),
        );
        m.saturation_current = scaled(nominal.saturation_current, log_is)?;
        m.vto = self.threshold_slope.mul_add(dt, nominal.vto);
        let log_beta = self.beta_percent.map_or_else(
            || self.beta_exponent * log_ratio,
            |p| 0.01_f64.ln_1p() * p * dt,
        );
        m.beta = scaled(nominal.beta, log_beta)?;
        // A shared gate potential gives both capacitances the same ratio.
        // Derive it once, even when only one junction has storage.
        if m.cgs > 0. || m.cgd > 0. || m.b.to_bits() != 1_f64.to_bits() {
            let mut factor = 1.;
            thermal::depletion(tnom, kelvin, &mut m.pb, &mut factor, 0.5)?;
            m.cgs *= factor;
            m.cgd *= factor;
        }
        if !m.valid() || (nominal.cgs > 0. && m.cgs == 0.) || (nominal.cgd > 0. && m.cgd == 0.) {
            return Err(invalid());
        }
        Ok(m)
    }
}
