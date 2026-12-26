//! Explicit semiconductor terminal order and separation of instance and model
//! fields. The simulation crate validates the resulting model's physical domain.
use super::{Binding, Element, Params, scalar};
use std::fmt::Write;

use super::Symbol;
#[path = "spice_netlist_local_model.rs"]
mod local;
pub use local::LocalModel;

struct Family {
    prefix: char,
    model: &'static str,
    terminals: &'static [&'static str],
    model_keys: &'static str,
    instance_keys: &'static str,
}

impl Family {
    const fn diode() -> Self {
        Self {
            prefix: 'D',
            model: "D",
            terminals: &["A", "K"],
            model_keys: "IS N RS CJO TT VJ BV IBV KF AF EG TNOM XTI TRS1 TRS2 TCV",
            instance_keys: "TEMP DTEMP",
        }
    }

    fn select(binding: &Binding<'_>) -> Result<Self, String> {
        let device = binding.device;
        let kind = binding.kind;
        Ok(match (device, kind) {
            ("D", "") => Self::diode(),
            ("NPN" | "PNP", "" | "GUMMELPOON") => Self {
                prefix: 'Q',
                model: if device == "NPN" { "NPN" } else { "PNP" },
                terminals: if binding.pads.len() == 4 {
                    &["C", "B", "E", "<S>"]
                } else {
                    &["C", "B", "E"]
                },
                model_keys: concat!(
                    "IS BF BR NF NR VAF VAR IKF IKR ISE ISC NE NC RC RE RB RBM IRB ",
                    "CJE CJC VJE VJC MJE MJC XCJC FC TF TR XTF VTF ITF PTF CJS VJS MJS ",
                    "KF AF TNOM EG XTI XTB TRB1 TRB2 TRE1 TRE2 TRC1 TRC2 TRM1 TRM2 TIRB1 TIRB2 TBF1 TBF2 TBR1 TBR2"
                ),
                instance_keys: "AREA M TEMP DTEMP",
            },
            ("NJFET" | "PJFET", "SHICHMANHODGES") => Self {
                prefix: 'J',
                model: if device == "NJFET" { "NJF" } else { "PJF" },
                terminals: &["D", "G", "S"],
                model_keys: concat!(
                    "TNOM EG XTI BEX BETATCE VTOTC TCV N VTO BETA LAMBDA ",
                    "RD RS IS KF AF PB CGS CGD FC B"
                ),
                instance_keys: "AREA M TEMP DTEMP",
            },
            ("NMOS" | "PMOS", "MOS1") => Self {
                prefix: 'M',
                model: if device == "NMOS" { "NMOS" } else { "PMOS" },
                terminals: &["D", "G", "S", "B"],
                model_keys: concat!(
                    "VTO TNOM KP KF AF NLEV GAMMA PHI LAMBDA LD TOX UO RD RS RSH IS JS ",
                    "CGSO CGDO CGBO CBD CBS CJ CJSW MJ MJSW PB FC"
                ),
                instance_keys: "L W M AD AS PD PS NRD NRS TEMP DTEMP",
            },
            _ => {
                return Err(format!(
                    "Unsupported Sim.Device {device} with Sim.Type {kind}"
                ));
            }
        })
    }

    fn cards(&self, params: Params<'_>, name: &str) -> Result<(String, String), String> {
        let mut instance = name.to_owned();
        let mut model = if self.prefix == 'M' {
            String::from("LEVEL=1")
        } else {
            String::new()
        };
        for (key, raw) in params.0 {
            let key = key.to_ascii_uppercase();
            let tag = key.as_str();
            let value = scalar(tag, raw, unit(tag))?;
            if self
                .instance_keys
                .split_ascii_whitespace()
                .any(|k| k == tag)
            {
                if matches!(tag, "W" | "L" | "AREA" | "M") && value <= 0.0 {
                    return Err(format!("{} requires a positive {tag}", self.model));
                }
                let _ = write!(instance, " {tag}={value:e}");
            } else if self.model_keys.split_ascii_whitespace().any(|k| k == tag) {
                if !model.is_empty() {
                    model.push(' ');
                }
                let _ = write!(model, "{tag}={value:e}");
            } else {
                return Err(format!("Unsupported {} parameter {tag}", self.model));
            }
        }
        let mut declaration = format!(".MODEL {name} {}", self.model);
        if !model.is_empty() {
            let _ = write!(declaration, " ({model})");
        }
        Ok((instance, declaration))
    }
}

fn unit(key: &str) -> &'static str {
    match key {
        "TEMP" | "TNOM" | "DTEMP" => "°C",
        "CJO" | "CJE" | "CJC" | "CJS" | "CGS" | "CGD" | "CBD" | "CBS" => "F",
        "RS" | "RB" | "RC" | "RE" | "RD" | "RBM" | "RSH" => "Ω",
        "IS" | "IBV" | "IKF" | "IKR" | "ISE" | "ISC" | "IRB" | "ITF" => "A",
        "VJ" | "BV" | "VAF" | "VAR" | "VJE" | "VJC" | "VJS" | "VTF" | "VTO" | "PB" | "PHI" => "V",
        "TT" | "TF" | "TR" => "s",
        _ => "",
    }
}

pub(super) fn element<'a>(
    binding: &Binding<'a>,
    params: Params<'_>,
    id: u32,
) -> Result<Element<'a>, String> {
    let family = Family::select(binding)?;
    let pads = binding.ordered(family.terminals)?;
    let name = format!("TIARA_K{id}");
    let (value, card) = family.cards(params, &name)?;
    Ok(Element {
        prefix: family.prefix,
        pads,
        value,
        model: Some((name, card)),
    })
}
