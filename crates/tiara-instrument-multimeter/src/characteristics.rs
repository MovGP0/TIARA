//! Standalone two-terminal and common-emitter DC characteristics.
//!
//! Junction temperatures are set explicitly. No connected circuit, self-heating,
//! series resistances, numerical shunts or reverse breakdown are modeled.

use serde::{Deserialize, Serialize};
use tiara_spice::{
    BipolarModel, BipolarParameters, BipolarTemperature, DiodeModel, DiodeTemperature, Polarity,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Device {
    Diode,
    Npn,
    Pnp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Mode {
    Diode,
    Input,
    Output,
    Transfer,
}

/// Voltage axes use the anode, base or collector potential relative to the
/// cathode or emitter. Currents are positive into the named terminal.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Request {
    pub device: Device,
    pub mode: Mode,
    pub start_v: f64,
    pub stop_v: f64,
    pub points: u16,
    pub temperatures_c: Vec<f64>,
    /// Fixed Ib in amperes for output, Vce in volts for input and transfer.
    /// Empty for a diode.
    pub biases: Vec<f64>,
    /// IS at the nominal 27 °C temperature.
    pub saturation_a: f64,
    /// N for a diode. Both NF and NR for a transistor.
    pub emission: f64,
    /// BF at 27 °C. Nominal BR is one.
    pub beta: f64,
    /// XTB, the temperature exponent of both current gains.
    #[serde(default)]
    pub beta_exponent: f64,
    /// Positive VAF magnitude. Zero disables the Early effect.
    #[serde(default)]
    pub early_v: f64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Curve {
    pub temperature_c: f64,
    pub bias: Option<f64>,
    /// [volts, amperes], including both requested endpoints.
    pub samples: Vec<[f64; 2]>,
}

impl Request {
    fn validate(&self) -> Result<(), String> {
        if !(2..=501).contains(&self.points)
            || self
                .start_v
                .partial_cmp(&self.stop_v)
                .is_none_or(std::cmp::Ordering::is_eq)
        {
            return Err("Choose 2–501 points and distinct sweep endpoints".into());
        }
        if !(1..=8).contains(&self.temperatures_c.len())
            || !self
                .temperatures_c
                .iter()
                .all(|t| (-55.0..=150.).contains(t))
        {
            return Err("Choose 1–8 junction temperatures from −55 to 150 °C".into());
        }
        if !(1e-30..=1e-3).contains(&self.saturation_a) || !(0.5..=4.).contains(&self.emission) {
            return Err("Set IS to 1e-30–1e-3 A and the emission factor to 0.5–4".into());
        }
        if self.device == Device::Diode {
            if self.mode != Mode::Diode || !self.biases.is_empty() {
                return Err("A diode requires diode mode and no transistor biases".into());
            }
            if !self.beta.is_finite() || self.beta_exponent != 0. || self.early_v != 0. {
                return Err("Diodes do not support transistor gain or Early effects".into());
            }
            return check_range(
                &[self.start_v, self.stop_v],
                -100.,
                2.,
                "Diode voltage",
                "V",
            );
        }
        if !(1.0..=1e5).contains(&self.beta) || !(-5.0..=5.).contains(&self.beta_exponent) {
            return Err("Set BF to 1–100000 and XTB to −5–5".into());
        }
        if self.early_v != 0. && !(2.5..=1e4).contains(&self.early_v) {
            return Err("Set the Early voltage to 0 (off) or 2.5–10000 V".into());
        }
        if !(1..=8).contains(&self.biases.len()) {
            return Err("Choose 1–8 fixed transistor biases".into());
        }
        let limits = |values: &[f64], magnitude: f64, name, unit| {
            if self.device == Device::Pnp {
                check_range(values, -magnitude, 0., name, unit)
            } else {
                check_range(values, 0., magnitude, name, unit)
            }
        };
        let ends = [self.start_v, self.stop_v];
        match self.mode {
            Mode::Diode => Err("Select input, output or transfer for a transistor".into()),
            Mode::Output => {
                limits(&ends, 100., "Vce", "V")?;
                limits(&self.biases, 1., "Ib", "A")
            }
            Mode::Input | Mode::Transfer => {
                limits(&ends, 2., "Vbe", "V")?;
                limits(&self.biases, 100., "Vce", "V")
            }
        }
    }

    fn bipolar(&self, kelvin: f64) -> Result<BipolarModel, tiara_spice::Error> {
        let nominal = BipolarParameters {
            model: BipolarModel {
                polarity: if self.device == Device::Pnp {
                    Polarity::Pnp
                } else {
                    Polarity::Npn
                },
                saturation_current: self.saturation_a,
                forward_beta: self.beta,
                forward_emission: self.emission,
                reverse_emission: self.emission,
                forward_early: (self.early_v > 0.).then_some(self.early_v),
                junction_shunt: 0.,
                ..BipolarModel::default()
            },
            ..BipolarParameters::default()
        };
        let law = BipolarTemperature {
            gain_exponent: self.beta_exponent,
            ..BipolarTemperature::default()
        };
        Ok(law.at(&nominal, kelvin)?.model)
    }

    fn sample(
        &self,
        temperature_c: f64,
        bias: Option<f64>,
        current: impl Fn(f64) -> Result<f64, tiara_spice::Error>,
    ) -> Result<Curve, String> {
        let mut samples: Vec<[f64; 2]> = Vec::with_capacity(usize::from(self.points));
        let last = self.points - 1;
        for i in 0..=last {
            let volts = if i == last {
                self.stop_v
            } else {
                (self.stop_v - self.start_v).mul_add(f64::from(i) / f64::from(last), self.start_v)
            };
            if samples.last().is_some_and(|[previous, _]| {
                if self.stop_v > self.start_v {
                    *previous >= volts
                } else {
                    *previous <= volts
                }
            }) {
                return Err("Increase the voltage span or request fewer distinct points".into());
            }
            let amps = current(volts).map_err(|why| {
                let fixed = match (self.mode, bias) {
                    (Mode::Output, Some(ib)) => format!(", Ib = {ib} A"),
                    (_, Some(ce)) => format!(", Vce = {ce} V"),
                    _ => String::new(),
                };
                format!("Cannot evaluate current at {volts} V, {temperature_c} °C{fixed}. {why}")
            })?;
            if !amps.is_finite() {
                return Err(format!(
                    "Current is not finite at {volts} V, {temperature_c} °C"
                ));
            }
            samples.push([volts, amps]);
        }
        Ok(Curve {
            temperature_c,
            bias,
            samples,
        })
    }
}

fn check_range(values: &[f64], min: f64, max: f64, name: &str, unit: &str) -> Result<(), String> {
    if values.iter().all(|v| (min..=max).contains(v)) {
        Ok(())
    } else {
        Err(format!("Set {name} between {min} and {max} {unit}"))
    }
}

/// Evaluate in temperature order, then bias order, from the same nominal model.
/// Input gives Ib(Vbe), transfer gives Ic(Vbe), output gives Ic(Vce).
///
/// # Errors
/// Rejects invalid ranges, mode and polarity mismatches, and unsolvable points.
/// A failed point rejects the entire family.
pub fn trace(request: &Request) -> Result<Vec<Curve>, String> {
    request.validate()?;
    let mut curves = Vec::new();
    for &temperature in &request.temperatures_c {
        let kelvin = temperature + 273.15;
        if request.mode == Mode::Diode {
            let diode = DiodeTemperature {
                nominal: DiodeModel {
                    saturation_current: request.saturation_a,
                    emission: request.emission,
                    junction_shunt: 0.,
                    ..DiodeModel::default()
                },
                ..DiodeTemperature::default()
            }
            .at(kelvin)
            .map_err(|why| why.to_string())?;
            curves.push(request.sample(temperature, None, |v| Ok(diode.junction(v)?.current))?);
        } else {
            let model = request.bipolar(kelvin).map_err(|why| why.to_string())?;
            for &bias in &request.biases {
                curves.push(request.sample(temperature, Some(bias), |x| {
                    let (be, ce) = if request.mode == Mode::Output {
                        (model.intrinsic_base_voltage(bias, x)?, x)
                    } else {
                        (x, bias)
                    };
                    let [collector, base] = model.junction_currents(be, ce)?;
                    Ok(if request.mode == Mode::Input {
                        base
                    } else {
                        collector
                    })
                })?);
            }
        }
    }
    Ok(curves)
}

#[cfg(test)]
mod tests;
