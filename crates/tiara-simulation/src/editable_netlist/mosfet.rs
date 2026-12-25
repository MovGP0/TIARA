//! Map SPICE MOS1 declarations and instance dimensions at the editor boundary.
use super::{Diagnostic, Model, Parameter, Token, number, problem};
use spicesharp::{Channel, Mos1Flicker, Mos1Model};
use std::collections::BTreeSet;
use tiara_format_spice::mosfet::assignments;

#[derive(Debug)]
pub(super) struct Instance {
    model: Mos1Model,
    local: Option<f64>,
    offset: f64,
    /// Intrinsic voltages in solver order VGS, VDS, VBS.
    pub initial: Option<[f64; 3]>,
}

fn parameter(model: &mut Mos1Model, p: &Parameter) -> Result<(), Diagnostic> {
    let name = super::model::canonical_fet(&p.name.text);
    let v = p.value;
    let invalid = |message: String| Diagnostic {
        message,
        bytes: p.bytes.clone(),
    };
    if name == "LEVEL" {
        return if v.to_bits() == 1_f64.to_bits() {
            Ok(())
        } else {
            Err(invalid(format!(
                "Unsupported MOSFET LEVEL={v}. Only LEVEL=1 is implemented."
            )))
        };
    }
    let valid = match name.as_str() {
        "VTO" => true,
        "TNOM" => v > -273.15,
        "PHI" | "PB" | "IS" | "TOX" | "AF" => v > 0.,
        "FC" | "MJ" | "MJSW" => (0.0..1.).contains(&v),
        _ => v >= 0.,
    };
    let caps = &mut model.capacitances;
    match name.as_str() {
        "VTO" => model.vto = v,
        "TNOM" => model.kelvin = v + 273.15,
        "KP" => model.kp = Some(v),
        "KF" => model.flicker_coefficient = v,
        "AF" => model.flicker_exponent = v,
        "NLEV" => {
            model.flicker_law = Some(match v {
                0. => Mos1Flicker::Length,
                1. => Mos1Flicker::Area,
                2. | 3. => Mos1Flicker::Transconductance,
                _ => return Err(invalid("MOS1 NLEV must be 0, 1, 2 or 3.".into())),
            });
        }
        "GAMMA" => model.gamma = v,
        "PHI" => model.phi = v,
        "LAMBDA" => model.lambda = v,
        "LD" => model.ld = v,
        "TOX" => model.tox = v,
        "UO" => model.mobility = v,
        "RD" => model.rd = Some(v),
        "RS" => model.rs = Some(v),
        "RSH" => model.rsh = v,
        "IS" => model.saturation_current = v,
        "JS" => model.js = v,
        "CGSO" => caps.cgso = v,
        "CGDO" => caps.cgdo = v,
        "CGBO" => caps.cgbo = v,
        "CBD" => caps.cbd = Some(v),
        "CBS" => caps.cbs = Some(v),
        "CJ" => caps.cj = v,
        "CJSW" => caps.cjsw = v,
        "PB" => caps.pb = v,
        "FC" => caps.fc = v,
        "MJ" => caps.mj = v,
        "MJSW" => caps.mjsw = v,
        _ => {
            return Err(Diagnostic {
                bytes: p.name.bytes.clone(),
                message: format!("Unsupported Level 1 MOSFET parameter {name}."),
            });
        }
    }
    if !valid || !v.is_finite() {
        return Err(invalid(format!("Invalid MOSFET {name} value.")));
    }
    Ok(())
}

impl Model {
    pub(super) fn mos1(&self) -> Result<Mos1Model, Diagnostic> {
        let channel = match self.family.text.to_ascii_uppercase().as_str() {
            "NMOS" => Channel::N,
            "PMOS" => Channel::P,
            _ => {
                return Err(Diagnostic {
                    bytes: self.family.bytes.clone(),
                    message: "Expected NMOS or PMOS.".into(),
                });
            }
        };
        let mut model = Mos1Model {
            kelvin: self.default_nominal_kelvin,
            junction_shunt: self.junction_shunt,
            channel,
            ..Default::default()
        };
        // Report the level before trying to interpret parameters from a different family.
        for p in self
            .parameters
            .iter()
            .filter(|p| p.name.text.eq_ignore_ascii_case("LEVEL"))
        {
            parameter(&mut model, p)?;
        }
        for p in self
            .parameters
            .iter()
            .filter(|p| !p.name.text.eq_ignore_ascii_case("LEVEL"))
        {
            parameter(&mut model, p)?;
        }
        // Several dialects use incompatible KF units and default laws.
        // Check the whole model before diagnosing a missing companion field.
        if model.flicker_coefficient > 0.
            && (model.flicker_law.is_none() || model.tox == 0.)
            && let Some(p) = self
                .parameters
                .iter()
                .find(|p| p.name.text.eq_ignore_ascii_case("KF"))
        {
            return Err(Diagnostic {
                bytes: p.name.bytes.clone(),
                message: "Nonzero MOS1 KF requires explicit NLEV and positive TOX.".into(),
            });
        }
        Ok(model)
    }
}

impl Instance {
    pub(super) fn at(&self, name: &super::Name, ambient: f64) -> Result<Mos1Model, Diagnostic> {
        let celsius = self.local.unwrap_or(ambient + self.offset);
        self.model
            .at_temperature(celsius + 273.15)
            .map_err(|why| Diagnostic {
                bytes: name.bytes.clone(),
                message: format!("{} at {celsius} °C: {why}.", name.text),
            })
    }

    pub(super) fn read(
        head: &Token<'_>,
        binding: &Model,
        args: &[Token<'_>],
        words: &mut Vec<String>,
    ) -> Result<Self, Diagnostic> {
        let mut model = binding.mos1()?;
        let mut initial = None;
        let mut local = None;
        let mut offset = 0.;
        let mut length = head.bytes.clone();
        let mut seen = BTreeSet::new();
        for assignment in assignments(args).map_err(problem)? {
            let key = &assignment.name;
            let name = key.text.to_ascii_uppercase();
            if !seen.insert(name.clone()) {
                return Err(Diagnostic::at(
                    key,
                    format!("Duplicate MOSFET instance parameter {name}."),
                ));
            }
            if name == "IC" {
                let mut voltages = [0.; 3];
                let mut formatted = Vec::new();
                for (field, index) in assignment.values.iter().zip([1, 0, 2]) {
                    let value = number(field)?;
                    voltages[index] = value;
                    formatted.push(format!("{value:e}"));
                }
                initial = Some(voltages);
                words.push(format!("IC={}", formatted.join(",")));
                continue;
            }
            let value = &assignment.values[0];
            let v = number(value)?;
            if matches!(name.as_str(), "TEMP" | "DTEMP") {
                if name == "DTEMP" {
                    offset = v;
                } else if v <= -273.15 {
                    return Err(Diagnostic::at(
                        value,
                        "MOSFET TEMP must be above absolute zero.",
                    ));
                } else {
                    local = Some(v);
                }
                words.push(format!("{name}={v:e}"));
                continue;
            }
            let g = &mut model.geometry;
            let field = match name.as_str() {
                "W" => &mut g.width,
                "L" => {
                    length = value.bytes.clone();
                    &mut g.length
                }
                "M" => &mut g.multiplier,
                "AD" => &mut g.area[0],
                "AS" => &mut g.area[1],
                "PD" => &mut g.perimeter[0],
                "PS" => &mut g.perimeter[1],
                "NRD" => &mut g.squares[0],
                "NRS" => &mut g.squares[1],
                _ => {
                    return Err(Diagnostic::at(
                        key,
                        format!("Unsupported MOSFET instance parameter {name}."),
                    ));
                }
            };
            if v < 0. || (v == 0. && matches!(name.as_str(), "W" | "L" | "M")) {
                return Err(Diagnostic::at(
                    value,
                    format!("Invalid MOSFET {name} value."),
                ));
            }
            *field = v;
            words.push(format!("{name}={v:e}"));
        }
        if model.geometry.length <= 2. * model.ld {
            return Err(Diagnostic {
                bytes: length,
                message: format!(
                    "{} requires positive effective channel length (L - 2 LD).",
                    head.text
                ),
            });
        }
        if !model.valid() {
            return Err(Diagnostic::at(
                head,
                "MOSFET parameters exceed the solver's numeric range.",
            ));
        }
        Ok(Self {
            model,
            local,
            offset,
            initial,
        })
    }
}
