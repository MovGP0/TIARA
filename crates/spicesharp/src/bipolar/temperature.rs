//! Unit-area Gummel-Poon defaults (TLEV=0, TLEVC=0).
use super::{BipolarDynamics, BipolarModel, BipolarSubstrate};
use crate::{Error, thermal};

/// Transport and charge data all measured at model.kelvin.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BipolarParameters {
    pub model: BipolarModel,
    pub dynamics: BipolarDynamics,
    pub substrate: BipolarSubstrate,
}

impl BipolarParameters {
    #[must_use]
    pub fn valid(&self) -> bool {
        self.model.valid() && self.dynamics.valid() && self.substrate.valid()
    }
}

/// Temperature laws. Each coefficient pair gives the fractional linear
/// and quadratic changes per kelvin and per squared kelvin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BipolarTemperature {
    /// EG (eV), XTI and XTB respectively.
    pub activation_energy: f64,
    pub saturation_exponent: f64,
    pub gain_exponent: f64,
    /// TRC, TRE, TRB, TRM and TIRB.
    pub collector: [f64; 2],
    pub emitter: [f64; 2],
    pub base: [f64; 2],
    pub minimum_base: [f64; 2],
    pub half_current: [f64; 2],
    /// TBF and TBR independently replace the XTB law for that gain.
    pub forward_gain: Option<[f64; 2]>,
    pub reverse_gain: Option<[f64; 2]>,
}

impl Default for BipolarTemperature {
    fn default() -> Self {
        Self {
            activation_energy: 1.11,
            saturation_exponent: 3.,
            gain_exponent: 0.,
            collector: [0.; 2],
            emitter: [0.; 2],
            base: [0.; 2],
            minimum_base: [0.; 2],
            half_current: [0.; 2],
            forward_gain: None,
            reverse_gain: None,
        }
    }
}

fn invalid() -> Error {
    Error::InvalidValue("bipolar temperature or model".into())
}

// Avoid overflow in the multiplier alone. A specified nonzero parameter
// must remain representable after scaling.
fn exponential(value: f64, exponent: f64) -> Result<f64, Error> {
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

impl BipolarTemperature {
    /// Evaluate from the unchanged, area-scaled nominal parameters.
    ///
    /// # Errors
    /// Reject nonphysical temperatures, invalid models and unrepresentable
    /// effective values. No nominal value is substituted on failure.
    pub fn at(&self, nominal: &BipolarParameters, kelvin: f64) -> Result<BipolarParameters, Error> {
        if !nominal.valid()
            || !kelvin.is_finite()
            || kelvin <= 0.
            || self.activation_energy < 0.
            || ![
                self.activation_energy,
                self.saturation_exponent,
                self.gain_exponent,
            ]
            .into_iter()
            .all(f64::is_finite)
        {
            return Err(invalid());
        }
        let mut result = *nominal;
        let m = &mut result.model;
        let tnom = m.kelvin;
        let dt = kelvin - tnom;
        let frac = dt / tnom;
        let log_ratio = frac.ln_1p();
        let log_is = self.saturation_exponent.mul_add(
            log_ratio,
            self.activation_energy * frac / thermal::voltage(kelvin),
        );
        let log_beta = self.gain_exponent * log_ratio;
        if !log_is.is_finite() || !log_beta.is_finite() {
            return Err(invalid());
        }
        m.kelvin = kelvin;
        // NF and NR affect forward and reverse voltage slopes. The common
        // transport IS has no emission divisor in its temperature law.
        m.saturation_current = exponential(m.saturation_current, log_is)?;
        m.emitter_leakage = exponential(
            m.emitter_leakage,
            log_is / m.emitter_leak_emission - log_beta,
        )?;
        m.collector_leakage = exponential(
            m.collector_leakage,
            log_is / m.collector_leak_emission - log_beta,
        )?;

        let polynomial = |value: f64, [a, b]: [f64; 2]| {
            let scaled = value * b.mul_add(dt, a).mul_add(dt, 1.);
            if scaled.is_finite() && (scaled > 0. || value == 0.) {
                Ok(scaled)
            } else {
                Err(Error::InvalidValue(
                    "bipolar temperature coefficient".into(),
                ))
            }
        };
        let gain = |beta, coefficients: Option<[f64; 2]>| {
            coefficients.map_or_else(
                || exponential(beta, log_beta),
                |pair| polynomial(beta, pair),
            )
        };
        m.forward_beta = gain(m.forward_beta, self.forward_gain)?;
        m.reverse_beta = gain(m.reverse_beta, self.reverse_gain)?;
        m.collector_resistance = polynomial(m.collector_resistance, self.collector)?;
        m.emitter_resistance = polynomial(m.emitter_resistance, self.emitter)?;
        m.base_resistance = polynomial(m.base_resistance, self.base)?;
        m.minimum_base_resistance = m
            .minimum_base_resistance
            .map(|r| polynomial(r, self.minimum_base))
            .transpose()?;
        m.half_resistance_current = polynomial(m.half_resistance_current, self.half_current)?;
        let d = &mut result.dynamics;
        let s = &mut result.substrate;
        thermal::depletion(tnom, kelvin, &mut d.vje, &mut d.cje, d.mje)?;
        thermal::depletion(tnom, kelvin, &mut d.vjc, &mut d.cjc, d.mjc)?;
        thermal::depletion(tnom, kelvin, &mut s.vjs, &mut s.cjs, s.mjs)?;
        if !result.valid() {
            return Err(invalid());
        }
        Ok(result)
    }
}
