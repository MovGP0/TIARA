use super::{Analyses, Diagnostic, Name, number, problem};
use std::ops::Range;
use tiara_format_spice::{model, source::Record};

#[derive(Debug)]
pub struct Parameter {
    pub name: Name,
    pub value: f64,
    pub bytes: Range<usize>,
}

#[derive(Debug)]
pub struct Model {
    pub(super) default_nominal_kelvin: f64,
    pub(super) junction_shunt: f64,
    pub(super) distributed: Option<tiara_spice::Rlgc>,
    pub(super) coupled: Option<Box<super::cpl::Matrices>>,
    pub name: Name,
    pub family: Name,
    pub parameters: Vec<Parameter>,
    pub bytes: Range<usize>,
}

pub(super) fn canonical_fet(key: &str) -> String {
    match key.to_ascii_uppercase().as_str() {
        "TREF" => "TNOM",
        "U0" => "UO",
        "VT0" => "VTO",
        "DELVTO" => "DELVT0",
        name => name,
    }
    .into()
}

impl Model {
    pub(super) fn read(record: &Record<'_>) -> Result<Self, Diagnostic> {
        Self::read_case(record, &[], &Analyses::default())
    }

    pub(super) fn read_case(
        record: &Record<'_>,
        changes: &[(usize, f64)],
        analyses: &Analyses,
    ) -> Result<Self, Diagnostic> {
        // CPL uses packed vectors instead of scalar assignments.
        if super::cpl::Matrices::declared(record) {
            return super::cpl::Matrices::model(record, analyses);
        }
        let declaration = model::parse(record).map_err(problem)?;
        let name = Name::read(&declaration.name)?;
        let family = match declaration.family.text.to_ascii_uppercase().as_str() {
            "R" | "C" | "L" => "passive",
            "SW" | "CSW" => "switch",
            "LTRA" | "TXL" => "distributed line",
            "NPN" | "PNP" => "bipolar",
            "D" => "diode",
            "NJF" | "PJF" => "JFET",
            "NMOS" | "PMOS" => "MOSFET",
            _ => {
                return Err(Diagnostic::at(
                    &declaration.family,
                    "Supported local models are R, C, L, D, NJF, PJF, NMOS, PMOS, NPN, PNP, SW, CSW, LTRA, TXL and CPL.",
                ));
            }
        };
        let line = (family == "distributed line")
            .then(|| tiara_format_spice::lossy_line::model(&declaration))
            .transpose()
            .map_err(problem)?;
        let mut parameters: Vec<Parameter> = Vec::new();
        for (key, token) in &declaration.assignments {
            if parameters.iter().any(|p| {
                if family == "diode" {
                    super::diode::canonical(&p.name.text) == super::diode::canonical(key.text)
                } else if matches!(family, "JFET" | "MOSFET") {
                    canonical_fet(&p.name.text) == canonical_fet(key.text)
                } else if family == "bipolar" {
                    super::bipolar::canonical(&p.name.text) == super::bipolar::canonical(key.text)
                } else {
                    p.name.text.eq_ignore_ascii_case(key.text)
                }
            }) {
                return Err(Diagnostic::at(
                    key,
                    format!("Duplicate {family} parameter."),
                ));
            }
            let value = if let Some((_, value)) = changes
                .iter()
                .find(|(offset, _)| *offset == token.bytes.start)
            {
                *value
            } else {
                number(token)?
            };
            if family == "diode" {
                let valid = match key.text.to_ascii_uppercase().as_str() {
                    "IS" | "N" | "VJ" | "BV" | "IBV" | "AF" => value > 0.,
                    "RS" | "CJO" | "TT" | "KF" | "EG" => value >= 0.,
                    "TNOM" => value > -273.15,
                    "XTI" | "TRS" | "TRS1" | "TRS2" | "TCV" | "TBV1" => value.is_finite(),
                    "M" => (0.0..1.0).contains(&value),
                    _ => return Err(Diagnostic::at(key, "Unsupported diode parameter.")),
                };
                if !valid {
                    return Err(Diagnostic::at(
                        token,
                        format!("Invalid diode {} value.", key.text),
                    ));
                }
            }
            parameters.push(Parameter {
                name: Name::read(key)?,
                value,
                bytes: token.bytes.clone(),
            });
        }
        let model = Self {
            coupled: None,
            distributed: line
                .map(|card| super::line::map_model(&card, &parameters))
                .transpose()?,
            default_nominal_kelvin: analyses.temperatures.nominal() + 273.15,
            junction_shunt: analyses
                .numerical
                .junction_shunt
                .unwrap_or(tiara_spice::DEFAULT_JUNCTION_SHUNT),
            name,
            family: Name::read(&declaration.family)?,
            parameters,
            bytes: record.bytes(),
        };
        if family == "JFET" {
            model.jfet()?;
        } else if family == "MOSFET" {
            model.mosfet()?;
        } else if family == "bipolar" {
            model.bipolar()?;
        } else if family == "switch" {
            model.switch_model()?;
        }
        Ok(model)
    }

    pub(super) fn device_kind(&self) -> u8 {
        match self.family.text.to_ascii_uppercase().as_str() {
            "NPN" | "PNP" => b'Q',
            "SW" => b'S',
            "CSW" => b'W',
            "LTRA" => b'O',
            "TXL" => b'Y',
            "CPL" => b'P',
            "R" => b'R',
            "C" => b'C',
            "L" => b'L',
            "D" => b'D',
            "NJF" | "PJF" => b'J',
            "NMOS" | "PMOS" => b'M',
            _ => 0,
        }
    }

    pub(super) fn card(&self) -> String {
        if let Some(coupled) = &self.coupled {
            return coupled.card(&self.name.text);
        }
        let family = self.family.text.to_ascii_uppercase();
        let assignments = self
            .parameters
            .iter()
            .map(|p| format!("{}={:e}", p.name.text, p.value))
            .collect::<Vec<_>>()
            .join(" ");
        if assignments.is_empty() {
            format!(".MODEL {} {family}", self.name.text)
        } else {
            format!(".MODEL {} {family}({assignments})", self.name.text)
        }
    }
}
