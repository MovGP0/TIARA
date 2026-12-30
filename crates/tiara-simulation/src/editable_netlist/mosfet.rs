//! Map Level 1 and 2 MOSFET declarations and instance dimensions.
use super::{Diagnostic, Model, Parameter, Token, number, problem};
use crate::dc_solver::MosModel;
use spicesharp::{Channel, Mos1Flicker, Mos1Model, Mos2Model, Mos2Process};
use std::collections::BTreeSet;
use tiara_format_spice::mosfet::assignments;

#[derive(Debug)]
pub(super) struct Instance {
    model: MosModel,
    local: Option<f64>,
    offset: f64,
    /// Intrinsic voltages in solver order VGS, VDS, VBS.
    pub initial: Option<[f64; 3]>,
}

fn parameter(model: &mut Mos1Model, name: &str, p: &Parameter) -> Result<(), Diagnostic> {
    let v = p.value;
    let invalid = |message: String| Diagnostic {
        message,
        bytes: p.bytes.clone(),
    };
    let valid = match name {
        "VTO" => true,
        "TNOM" => v > -273.15,
        "PHI" | "PB" | "IS" | "TOX" | "AF" => v > 0.,
        "FC" | "MJ" | "MJSW" => (0.0..1.).contains(&v),
        _ => v >= 0.,
    };
    let caps = &mut model.capacitances;
    match name {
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
                _ => return Err(invalid("MOSFET NLEV must be 0, 1, 2 or 3.".into())),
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
                message: format!("Unsupported MOSFET parameter {name} for this level."),
            });
        }
    }
    if !valid || !v.is_finite() {
        return Err(invalid(format!("Invalid MOSFET {name} value.")));
    }
    Ok(())
}

fn level_two(
    model: &mut Mos2Model,
    process: &mut Mos2Process,
    name: &str,
    p: &Parameter,
) -> Result<(), Diagnostic> {
    let v = p.value;
    let invalid = || Diagnostic {
        message: format!("Invalid Level 2 MOSFET {name} value."),
        bytes: p.bytes.clone(),
    };
    if !v.is_finite() {
        return Err(invalid());
    }
    let (field, valid) = match name {
        "DELTA" => (&mut model.delta, true),
        "UCRIT" => (&mut model.ucrit, v > 0.),
        "NEFF" => (&mut model.neff, v > 0.),
        "UO" => (&mut model.common.mobility, v > 0.),
        "UEXP" => (&mut model.uexp, v >= 0.),
        "VMAX" => (&mut model.vmax, v >= 0.),
        "NFS" => (&mut model.nfs, v >= 0.),
        "XJ" => (&mut model.xj, v >= 0.),
        "NSUB" => (&mut model.nsub, v > 1.45e10 && (v * 1e6).is_finite()),
        "NSS" => (&mut process.nss, v >= 0.),
        "TPG" => {
            process.gate_type = match v {
                -1. => -1,
                0. => 0,
                1. => 1,
                _ => return Err(invalid()),
            };
            return Ok(());
        }
        _ => {
            parameter(&mut model.common, name, p)?;
            // Presence matters even for zero-valued overrides.
            match name {
                "PHI" => process.phi = Some(v),
                "GAMMA" => process.gamma = Some(v),
                "VTO" => process.vto = Some(v),
                "CJ" => process.cj = Some(v),
                _ => {}
            }
            return Ok(());
        }
    };
    if !valid {
        return Err(invalid());
    }
    *field = v;
    Ok(())
}

impl Model {
    fn field(&self, name: &str) -> Option<&Parameter> {
        self.parameters
            .iter()
            .find(|p| p.name.text.eq_ignore_ascii_case(name))
    }

    pub(super) fn mosfet(&self) -> Result<(MosModel, Mos2Process), Diagnostic> {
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
        // The level applies to the whole card, even on a continuation.
        let mut model = match self.field("LEVEL") {
            None | Some(Parameter { value: 1., .. }) => MosModel::One(Mos1Model::default()),
            Some(Parameter { value: 2., .. }) => MosModel::Two(Mos2Model::default()),
            Some(p) => {
                return Err(Diagnostic {
                    bytes: p.bytes.clone(),
                    message: format!(
                        "Unsupported MOSFET LEVEL={}. Use LEVEL=1 or LEVEL=2.",
                        p.value
                    ),
                });
            }
        };
        let common = model.common_mut();
        common.kelvin = self.default_nominal_kelvin;
        common.junction_shunt = self.junction_shunt;
        common.channel = channel;
        let mut process = Mos2Process::default();
        for p in self
            .parameters
            .iter()
            .filter(|p| !p.name.text.eq_ignore_ascii_case("LEVEL"))
        {
            let name = super::model::canonical_fet(&p.name.text);
            match &mut model {
                MosModel::One(m) => parameter(m, &name, p)?,
                MosModel::Two(m) => level_two(m, &mut process, &name, p)?,
            }
        }
        // Several dialects use incompatible KF units and default laws.
        // Check the whole model before diagnosing a missing companion field.
        if let MosModel::One(m) = &model
            && m.flicker_coefficient > 0.
            && (m.flicker_law.is_none() || m.tox == 0.)
            && let Some(p) = self.field("KF")
        {
            return Err(Diagnostic {
                bytes: p.name.bytes.clone(),
                message: "Nonzero MOS1 KF requires explicit NLEV and positive TOX.".into(),
            });
        }
        if let MosModel::Two(m) = &model
            && m.nsub == 0.
            && let Some(p) = self.field("TPG").or_else(|| self.field("NSS"))
        {
            return Err(Diagnostic {
                bytes: p.name.bytes.clone(),
                message: format!("MOSFET {} requires NSUB.", p.name.text),
            });
        }
        Ok((model, process))
    }

    // Apply process defaults only after the actual W and L are known.
    // The card's LD may exceed half the default length.
    fn finish_mosfet(
        &self,
        head: &Token<'_>,
        model: &mut MosModel,
        process: Mos2Process,
    ) -> Result<(), Diagnostic> {
        let valid = match model {
            MosModel::One(m) => m.valid(),
            MosModel::Two(m) => {
                if !m.valid()
                    && let Some(p) = self.field("DELTA")
                    && (Mos2Model { delta: 0., ..*m }).valid()
                {
                    return Err(Diagnostic {
                        bytes: p.bytes.clone(),
                        message: format!("Invalid DELTA for {} channel width.", head.text),
                    });
                }
                if let Some(p) = self.field("NSUB") {
                    *m = m.with_process(process).map_err(|why| Diagnostic {
                        bytes: p.bytes.clone(),
                        message: format!("{}: {why}.", head.text),
                    })?;
                }
                m.valid()
            }
        };
        if valid {
            Ok(())
        } else {
            Err(Diagnostic::at(
                head,
                "MOSFET parameters exceed the solver's numeric range.",
            ))
        }
    }
}

impl Instance {
    pub(super) fn at(&self, name: &super::Name, ambient: f64) -> Result<MosModel, Diagnostic> {
        let celsius = self.local.unwrap_or(ambient + self.offset);
        let kelvin = celsius + 273.15;
        match &self.model {
            MosModel::One(m) => m.at_temperature(kelvin).map(MosModel::One),
            MosModel::Two(m) => m.at_temperature(kelvin).map(MosModel::Two),
        }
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
        let (mut model, process) = binding.mosfet()?;
        let common = model.common_mut();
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
            let g = &mut common.geometry;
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
        if common.geometry.length <= 2. * common.ld {
            return Err(Diagnostic {
                bytes: length,
                message: format!(
                    "{} requires positive effective channel length (L - 2 LD).",
                    head.text
                ),
            });
        }
        binding.finish_mosfet(head, &mut model, process)?;
        Ok(Self {
            model,
            local,
            offset,
            initial,
        })
    }
}
