//! Map Level 1–3 MOSFET declarations and instance dimensions.
use super::{Diagnostic, Model, Parameter, Token, number, problem};
use crate::dc_solver::MosModel;
use std::collections::BTreeSet;
use tiara_format_spice::mosfet::assignments;
use tiara_spice::{Channel, Mos1Flicker, Mos1Model, Mos2Model, Mos3Model, MosProcess};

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

fn process_parameter(
    model: &mut MosModel,
    process: &mut MosProcess,
    name: &str,
    p: &Parameter,
) -> Result<(), Diagnostic> {
    let v = p.value;
    let invalid = || Diagnostic {
        message: format!("Invalid MOSFET {name} value."),
        bytes: p.bytes.clone(),
    };
    if !v.is_finite() {
        return Err(invalid());
    }
    let (field, valid) = match (model, name) {
        (MosModel::Two(m), "UCRIT") => (&mut m.ucrit, v > 0.),
        (MosModel::Two(m), "NEFF") => (&mut m.neff, v > 0.),
        (MosModel::Two(m), "UEXP") => (&mut m.uexp, v >= 0.),
        (MosModel::Three(m), "ETA") => (&mut m.eta, true),
        (MosModel::Three(m), "THETA") => (&mut m.theta, v >= 0.),
        (MosModel::Three(m), "KAPPA") => (&mut m.kappa, v >= 0.),
        (MosModel::Three(m), "NGSPICE" | "BADMOS") => {
            let enabled = match v {
                0. => false,
                1. => true,
                _ => return Err(invalid()),
            };
            if name == "NGSPICE" {
                m.ngspice = enabled;
            } else {
                m.bad_mos = enabled;
            }
            return Ok(());
        }
        // These offsets are applied together, once per instance, after W and L.
        (MosModel::Three(_), "XL" | "WD" | "XW" | "DELVT0") => return Ok(()),
        (MosModel::Three(_), "LAMBDA") => return Err(Diagnostic {
            bytes: p.name.bytes.clone(),
            message:
                "Level 3 MOSFETs use KAPPA and NSUB for channel shortening. LAMBDA is unsupported."
                    .into(),
        }),
        (MosModel::Two(m), "DELTA") => (&mut m.delta, true),
        (MosModel::Three(m), "DELTA") => (&mut m.delta, true),
        (MosModel::Two(m), "VMAX") => (&mut m.vmax, v >= 0.),
        (MosModel::Three(m), "VMAX") => (&mut m.vmax, v >= 0.),
        (MosModel::Two(m), "NFS") => (&mut m.nfs, v >= 0.),
        (MosModel::Three(m), "NFS") => (&mut m.nfs, v >= 0.),
        (MosModel::Two(m), "XJ") => (&mut m.xj, v >= 0.),
        (MosModel::Three(m), "XJ") => (&mut m.xj, v >= 0.),
        (MosModel::Two(m), "NSUB") => (&mut m.nsub, v > 1.45e10 && (v * 1e6).is_finite()),
        (MosModel::Three(m), "NSUB") => (&mut m.nsub, v > 0. && (v * 1e6).is_finite()),
        (m, "UO") => (&mut m.common_mut().mobility, v > 0.),
        (_, "NSS") => (&mut process.nss, v >= 0.),
        (_, "TPG") => {
            process.gate_type = match v {
                -1. => -1,
                0. => 0,
                1. => 1,
                _ => return Err(invalid()),
            };
            return Ok(());
        }
        (m, _) => {
            parameter(m.common_mut(), name, p)?;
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

    pub(super) fn mosfet(&self) -> Result<(MosModel, MosProcess), Diagnostic> {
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
            Some(Parameter { value: 3., .. }) => MosModel::Three(Mos3Model::default()),
            Some(p) => {
                return Err(Diagnostic {
                    bytes: p.bytes.clone(),
                    message: format!(
                        "Unsupported MOSFET LEVEL={}. Use LEVEL=1, LEVEL=2 or LEVEL=3.",
                        p.value
                    ),
                });
            }
        };
        let common = model.common_mut();
        common.kelvin = self.default_nominal_kelvin;
        common.junction_shunt = self.junction_shunt;
        common.channel = channel;
        let mut process = MosProcess::default();
        for p in self
            .parameters
            .iter()
            .filter(|p| !p.name.text.eq_ignore_ascii_case("LEVEL"))
        {
            let name = super::model::canonical_fet(&p.name.text);
            match &mut model {
                MosModel::One(m) => parameter(m, &name, p)?,
                m => process_parameter(m, &mut process, &name, p)?,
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
        if !matches!(model, MosModel::One(_))
            && self.field("NSUB").is_none()
            && let Some(p) = self.field("TPG").or_else(|| self.field("NSS"))
        {
            return Err(Diagnostic {
                bytes: p.name.bytes.clone(),
                message: format!("MOSFET {} requires NSUB.", p.name.text),
            });
        }
        if let MosModel::Three(m) = &model
            && let Some(p) = self.field("NSUB")
            && !m.valid_doping()
        {
            return Err(Diagnostic {
                bytes: p.bytes.clone(),
                message: "Level 3 NSUB must exceed the intrinsic carrier density at the nominal temperature.".into(),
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
        process: MosProcess,
        length: std::ops::Range<usize>,
    ) -> Result<(), Diagnostic> {
        let adjusted = matches!(model, MosModel::Three(_));
        let common = model.common_mut();
        if !adjusted && common.geometry.length <= 2. * common.ld {
            return Err(Diagnostic {
                bytes: length,
                message: format!(
                    "{} requires positive effective channel length (L - 2 LD).",
                    head.text
                ),
            });
        }
        let valid = match model {
            MosModel::One(m) => m.valid(),
            MosModel::Three(m) => return self.finish_three(head, m, process, length),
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

    fn finish_three(
        &self,
        head: &Token<'_>,
        model: &mut Mos3Model,
        process: MosProcess,
        length: std::ops::Range<usize>,
    ) -> Result<(), Diagnostic> {
        let offset = |key| self.field(key).map_or(0., |p| p.value);
        let xl = offset("XL");
        let wd = offset("WD");
        let xw = offset("XW");
        let threshold = self.field("DELVT0").or_else(|| self.field("DELVTO"));
        let delvt0 = threshold.map_or(0., |p| p.value);
        let m = &model.common;
        if m.geometry.length + xl <= 2. * m.ld {
            return Err(Diagnostic {
                bytes: self
                    .field("XL")
                    .filter(|p| p.value < 0.)
                    .map_or(length, |p| p.bytes.clone()),
                message: format!(
                    "{} requires positive effective length (L + XL - 2 LD).",
                    head.text
                ),
            });
        }
        if m.geometry.width + (-2_f64).mul_add(wd, xw) <= 0. {
            let culprit = self
                .field("XW")
                .filter(|p| p.value < 0.)
                .or_else(|| self.field("WD"));
            return Err(Diagnostic {
                bytes: culprit.map_or_else(|| head.bytes.clone(), |p| p.bytes.clone()),
                message: format!(
                    "{} requires positive effective width (W + XW - 2 WD).",
                    head.text
                ),
            });
        }
        // The native flicker law uses the drawn length before XL, even
        // when XL restores a positive electrical length for the channel.
        if m.geometry.length <= 2. * m.ld
            && m.flicker_law.is_none()
            && let Some(p) = self.field("KF").filter(|p| p.value > 0.)
        {
            return Err(Diagnostic {
                bytes: p.name.bytes.clone(),
                message: format!(
                    "{} requires positive L - 2 LD for Level 3 flicker noise.",
                    head.text
                ),
            });
        }
        *model = model.with_adjustments(xl, wd, xw, delvt0).map_err(|why| {
            if let Some(p) = self.field("DELTA")
                && (Mos3Model {
                    delta: 0.,
                    ..*model
                })
                .with_adjustments(xl, wd, xw, delvt0)
                .is_ok()
            {
                return Diagnostic {
                    bytes: p.bytes.clone(),
                    message: format!("Invalid DELTA for {} channel width.", head.text),
                };
            }
            Diagnostic::at(head, format!("{}: {why}.", head.text))
        })?;
        if let Some(p) = self.field("NSUB") {
            *model = model.with_process(process).map_err(|why| Diagnostic {
                bytes: p.bytes.clone(),
                message: format!("{}: {why}.", head.text),
            })?;
        }
        Ok(())
    }
}

impl Instance {
    pub(super) fn at(&self, name: &super::Name, ambient: f64) -> Result<MosModel, Diagnostic> {
        let celsius = self.local.unwrap_or(ambient + self.offset);
        let kelvin = celsius + 273.15;
        match &self.model {
            MosModel::One(m) => m.at_temperature(kelvin).map(MosModel::One),
            MosModel::Two(m) => m.at_temperature(kelvin).map(MosModel::Two),
            MosModel::Three(m) => m.at_temperature(kelvin).map(MosModel::Three),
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
        binding.finish_mosfet(head, &mut model, process, length)?;
        Ok(Self {
            model,
            local,
            offset,
            initial,
        })
    }
}
