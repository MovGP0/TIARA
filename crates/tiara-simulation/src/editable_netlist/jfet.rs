//! Map SPICE model tokens to the solver at the editor boundary.
use super::{Diagnostic, Model, Name, Token, number, problem};
use tiara_format_spice::jfet::{TiaraOptions, tiara_options};
use tiara_spice::{Channel, JfetModel, JfetTemperature};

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

fn positive(field: &Token<'_>, key: &str) -> Result<f64, Diagnostic> {
    let v = number(field)?;
    if v <= 0. {
        return Err(Diagnostic::at(field, format!("Invalid JFET {key} value.")));
    }
    Ok(v)
}

// W is the drawn width of one finger. NF scales the area of a single
// junction, whereas M replicates independent devices and their noise.
fn effective_area(fields: &TiaraOptions<'_>) -> Result<Option<f64>, Diagnostic> {
    let area = fields
        .options
        .area
        .as_ref()
        .map(|t| positive(t, "AREA"))
        .transpose()?;
    let fingers = if let Some(token) = &fields.fingers {
        let n = number(token)?;
        if !(1. ..=1000.).contains(&n) || n.fract() != 0. {
            return Err(Diagnostic::at(
                token,
                "JFET NF must be an integer from 1 to 1000.",
            ));
        }
        n
    } else {
        1.
    };
    let (width, length) = match (&fields.width, &fields.length) {
        (Some(w), Some(l)) => (w, l),
        (Some(t), None) | (None, Some(t)) => {
            return Err(Diagnostic::at(t, "JFET geometry requires both W and L."));
        }
        (None, None) => {
            if let Some(t) = &fields.fingers {
                return Err(Diagnostic::at(t, "JFET NF requires W and L."));
            }
            return Ok(area);
        }
    };
    let w = positive(width, "W")?;
    let l = positive(length, "L")?;
    // Explicit AREA overrides the geometry, even if its ratio would overflow.
    if area.is_some() {
        return Ok(area);
    }
    let total_width = fingers * w;
    let ratio = if total_width.is_finite() {
        total_width / l
    } else {
        (w / l) * fingers
    };
    if !ratio.is_finite() || ratio <= 0. {
        return Err(Diagnostic::at(
            width,
            "JFET NF × W / L exceeds the numeric range.",
        ));
    }
    Ok(Some(ratio))
}

impl Device {
    pub(super) fn read(
        head: &Token<'_>,
        binding: &Model,
        args: &[Token<'_>],
        words: &mut Vec<String>,
    ) -> Result<Self, Diagnostic> {
        let geometry = tiara_options(args).map_err(problem)?;
        let mut device = binding.jfet()?;
        let area = effective_area(&geometry)?;
        if let Some(value) = area {
            words.push(format!("AREA={value:e}"));
        }
        let fields = geometry.options;
        let multiplier = fields
            .multiplier
            .as_ref()
            .map(|t| positive(t, "M"))
            .transpose()?;
        if let Some(value) = multiplier {
            words.push(format!("M={value:e}"));
        }
        if let Some(token) = fields.temp {
            let v = number(&token)?;
            if v <= -273.15 {
                return Err(Diagnostic::at(
                    &token,
                    "JFET TEMP must be above absolute zero.",
                ));
            }
            device.local = Some(v);
            words.push(format!("TEMP={v:e}"));
        }
        if let Some(token) = fields.dtemp {
            let v = number(&token)?;
            device.offset = v;
            words.push(format!("DTEMP={v:e}"));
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
        let origin = fields
            .area
            .as_ref()
            .or(geometry.width.as_ref())
            .or(fields.multiplier.as_ref())
            .unwrap_or(head);
        device.scale(area.unwrap_or(1.), multiplier.unwrap_or(1.), origin)?;
        Ok(device)
    }

    fn scale(&mut self, area: f64, multiplier: f64, origin: &Token<'_>) -> Result<(), Diagnostic> {
        let m = &mut self.nominal;
        let scale = area * multiplier;
        let invalid =
            || Diagnostic::at(origin, "JFET geometry exceeds the solver's numeric range.");
        if !scale.is_finite() || scale <= 0. {
            return Err(invalid());
        }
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
                if *r < tiara_spice::MIN_RESISTANCE {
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
        Ok(())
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
