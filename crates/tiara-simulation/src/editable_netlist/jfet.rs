//! Map SPICE model tokens to the solver at the editor boundary.
use super::{Diagnostic, Model};
use spicesharp::{Channel, JfetModel};

impl Model {
    pub(super) fn jfet(&self) -> Result<JfetModel, Diagnostic> {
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
            channel,
            ..JfetModel::default()
        };
        for p in &self.parameters {
            let v = p.value;
            let name = p.name.text.to_ascii_uppercase();
            let field = match name.as_str() {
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
                "VTO" => true,
                "IS" | "PB" | "AF" => v > 0.,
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
        Ok(model)
    }
}
