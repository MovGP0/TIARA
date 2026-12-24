//! Temperature laws for the SPICE unit-area diode (TLEV=0, TLEVC=0).
use super::{DiodeModel, Error};

/// Always evaluate from the original parameters at TNOM.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DiodeTemperature {
    /// The model's kelvin field specifies TNOM.
    pub nominal: DiodeModel,
    /// EG in electron volts.
    pub activation_energy: f64,
    /// XTI, the saturation current temperature exponent.
    pub exponent: f64,
    /// TRS1 and TRS2, the relative linear and quadratic RS coefficients.
    pub resistance_coefficients: [f64; 2],
    /// TCV in volts per kelvin, subtracted from BV per kelvin rise.
    pub breakdown_coefficient: f64,
}

impl Default for DiodeTemperature {
    fn default() -> Self {
        Self {
            nominal: DiodeModel::default(),
            activation_energy: 1.11,
            exponent: 3.,
            resistance_coefficients: [0.; 2],
            breakdown_coefficient: 0.,
        }
    }
}

impl DiodeTemperature {
    /// Compute transport, series resistance, breakdown and depletion parameters.
    ///
    /// # Errors
    /// Reject nonphysical or unrepresentable inputs and results.
    pub fn at(&self, kelvin: f64) -> Result<DiodeModel, Error> {
        let n = self.nominal;
        let [a, b] = self.resistance_coefficients;
        let invalid = || Error::InvalidValue("diode temperature or model".into());
        if !n.valid()
            || kelvin <= 0.
            || self.activation_energy < 0.
            || ![
                kelvin,
                self.activation_energy,
                self.exponent,
                a,
                b,
                self.breakdown_coefficient,
            ]
            .into_iter()
            .all(f64::is_finite)
        {
            return Err(invalid());
        }
        let dt = kelvin - n.kelvin;
        if dt == 0. {
            return Ok(n);
        }
        let mut d = DiodeModel { kelvin, ..n };
        let fraction = dt / n.kelvin;
        let log_change = self.exponent.mul_add(
            fraction.ln_1p(),
            self.activation_energy * fraction / d.thermal_voltage(),
        ) / n.emission;
        if log_change != 0. {
            d.saturation_current = (n.saturation_current.ln() + log_change).exp();
        }
        if n.resistance > 0. {
            d.resistance *= b.mul_add(dt, a).mul_add(dt, 1.);
            if d.resistance <= 0. {
                return Err(invalid());
            }
        }
        d.breakdown = n
            .breakdown
            .map(|bv| (-self.breakdown_coefficient).mul_add(dt, bv));
        if n.capacitance > 0. {
            depletion(&n, &mut d);
            if d.capacitance <= 0. {
                return Err(invalid());
            }
        }
        if !d.valid() {
            return Err(invalid());
        }
        Ok(d)
    }
}

// Refer VJ and CJO back to 27 °C before applying the new temperature.
// The empirical silicon gap in the depletion model is distinct from EG.
fn depletion(n: &DiodeModel, d: &mut DiodeModel) {
    const REF: f64 = 300.15;
    let offset = |m: &DiodeModel| {
        let ratio = m.kelvin / REF;
        let gap = 1.16 - 7.02e-4 * m.kelvin.powi(2) / (m.kelvin + 1108.);
        (-3. * m.thermal_voltage()).mul_add(ratio.ln(), (-1.115_087_7_f64).mul_add(ratio, gap))
    };
    let base = (n.potential - offset(n)) / (n.kelvin / REF);
    let factor = |m: &DiodeModel| {
        let change = (m.potential - base) / base;
        m.grading
            .mul_add(400e-6_f64.mul_add(m.kelvin - REF, -change), 1.)
    };
    d.potential = base.mul_add(d.kelvin / REF, offset(d));
    d.capacitance *= factor(d) / factor(n);
}
