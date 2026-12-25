//! Map SPICE model tokens to the solver at the editor boundary.
use super::{Diagnostic, Model, Name, Token, number, problem};
use spicesharp::{Channel, JfetModel, JfetTemperature};

#[derive(Debug)]
pub(super) struct Device {
    nominal: JfetModel,
    law: JfetTemperature,
    local: Option<f64>,
    offset: f64,
    /// Signed intrinsic VGS and VGD, in junction order.
    pub initial: Option<[f64; 2]>,
}

impl Model {
    pub(super) fn jfet(&self) -> Result<Device, Diagnostic> {
        let channel = match self.family.text.to_ascii_uppercase().as_str() {
            "NJF" => Channel::N,
            "PJF" => Channel::P,
            _ => {
                return Err(Diagnostic {
                    bytes: self.family.bytes.clone(),
                    message: "Expected an NJF or PJF model.".into(),
                });
            }
        };
        let mut model = JfetModel {
            kelvin: self.default_nominal_kelvin,
            junction_shunt: self.junction_shunt,
            channel,
            ..JfetModel::default()
        };
        let mut law = JfetTemperature::default();
        let mut vtotc = None;
        let mut tcv = 0.;
        for p in &self.parameters {
            let v = p.value;
            let name = super::model::canonical_fet(&p.name.text);
            let field = match name.as_str() {
                "TNOM" => {
                    if v <= -273.15 || !v.is_finite() {
                        return Err(Diagnostic {
                            bytes: p.bytes.clone(),
                            message: "JFET TNOM must be above absolute zero.".into(),
                        });
                    }
                    model.kelvin = v + 273.15;
                    continue;
                }
                "EG" => &mut law.activation_energy,
                "XTI" => &mut law.saturation_exponent,
                "BEX" => &mut law.beta_exponent,
                "BETATCE" => law.beta_percent.get_or_insert(0.),
                "VTOTC" => vtotc.get_or_insert(0.),
                "TCV" => &mut tcv,
                "N" => &mut model.emission,
                "VTO" => &mut model.vto,
                "BETA" => &mut model.beta,
                "LAMBDA" => &mut model.lambda,
                "RD" => &mut model.rd,
                "RS" => &mut model.rs,
                "IS" => &mut model.saturation_current,
                "KF" => &mut model.flicker_coefficient,
                "AF" => &mut model.flicker_exponent,
                "PB" => &mut model.pb,
                "CGS" => &mut model.cgs,
                "CGD" => &mut model.cgd,
                "FC" => &mut model.fc,
                "B" => &mut model.b,
                _ => {
                    return Err(Diagnostic {
                        bytes: p.name.bytes.clone(),
                        message: "Unsupported JFET parameter.".into(),
                    });
                }
            };
            let valid = match name.as_str() {
                "VTO" | "TCV" | "VTOTC" | "BEX" | "BETATCE" | "XTI" => true,
                "IS" | "PB" | "AF" | "N" => v > 0.,
                "FC" => v > 0. && v <= 0.95,
                _ => v >= 0.,
            };
            if !valid || !v.is_finite() {
                return Err(Diagnostic {
                    bytes: p.bytes.clone(),
                    message: format!("Invalid JFET {name} value."),
                });
            }
            *field = v;
        }
        if !model.valid() {
            return Err(Diagnostic {
                bytes: self.name.bytes.clone(),
                message: "JFET parameters exceed the solver's numeric range.".into(),
            });
        }
        law.threshold_slope = vtotc.unwrap_or(-tcv);
        Ok(Device {
            nominal: model,
            law,
            local: None,
            offset: 0.,
            initial: None,
        })
    }
}

impl Device {
    pub(super) fn read(
        head: &Token<'_>,
        binding: &Model,
        args: &[Token<'_>],
        words: &mut Vec<String>,
    ) -> Result<Self, Diagnostic> {
        let fields = tiara_format_spice::jfet::options(args).map_err(problem)?;
        let mut device = binding.jfet()?;
        let mut area = 1.;
        let mut multiplier = 1.;
        for (key, t) in [
            ("AREA", fields.area),
            ("M", fields.multiplier),
            ("TEMP", fields.temp),
            ("DTEMP", fields.dtemp),
        ] {
            let Some(token) = t else { continue };
            let v = number(&token)?;
            match key {
                "TEMP" if v <= -273.15 => {
                    return Err(Diagnostic::at(
                        &token,
                        "JFET TEMP must be above absolute zero.",
                    ));
                }
                "TEMP" => device.local = Some(v),
                "DTEMP" => device.offset = v,
                _ if v <= 0. => {
                    return Err(Diagnostic::at(&token, format!("Invalid JFET {key} value.")));
                }
                "AREA" => area = v,
                _ => multiplier = v,
            }
            words.push(format!("{key}={v:e}"));
        }
        if let Some((drain, rest)) = fields.initial.split_first() {
            let vds = number(drain)?;
            let vgs = rest.first().map_or(Ok(0.), number)?;
            let vgd = vgs - vds;
            if !vgd.is_finite() {
                return Err(Diagnostic::at(
                    drain,
                    "JFET initial VGS minus VDS must be finite.",
                ));
            }
            device.initial = Some([vgs, vgd]);
            words.push(if rest.is_empty() {
                format!("IC={vds:e}")
            } else {
                format!("IC={vds:e},{vgs:e}")
            });
        }
        let m = &mut device.nominal;
        let scale = area * multiplier;
        let invalid = || Diagnostic::at(head, "JFET geometry exceeds the solver's numeric range.");
        // Area enlarges one junction. M replicates independent noise sources.
        for value in [
            &mut m.beta,
            &mut m.saturation_current,
            &mut m.cgs,
            &mut m.cgd,
        ] {
            if *value != 0. {
                *value *= scale;
                if *value == 0. {
                    return Err(invalid());
                }
            }
        }
        for r in [&mut m.rd, &mut m.rs] {
            if *r != 0. {
                *r /= scale;
                if *r < spicesharp::MIN_RESISTANCE {
                    return Err(invalid());
                }
            }
        }
        if m.flicker_coefficient > 0. {
            m.flicker_coefficient *= multiplier.powf(1. - m.flicker_exponent);
            if m.flicker_coefficient == 0. {
                return Err(invalid());
            }
        }
        if !m.valid() {
            return Err(invalid());
        }
        Ok(device)
    }

    pub(super) fn at(&self, name: &Name, ambient: f64) -> Result<JfetModel, Diagnostic> {
        let celsius = self.local.unwrap_or(ambient + self.offset);
        self.law
            .at(&self.nominal, celsius + 273.15)
            .map_err(|why| Diagnostic {
                bytes: name.bytes.clone(),
                message: format!("{} at {celsius} °C: {why}.", name.text),
            })
    }
}
