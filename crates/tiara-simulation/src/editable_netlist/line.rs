//! Map SPICE electrical length to propagation time at the editor boundary.
use super::{Diagnostic, Element, Model, Name, Parameter, Record, Symbols, Token, number, problem};
use crate::dc_solver::BoundLine;
use spicesharp::Rlgc;
use tiara_format_spice::line::{self, Timing};
use tiara_format_spice::lossy_line::{self, Card};

fn positive(t: &Token<'_>) -> Result<f64, Diagnostic> {
    let value = number(t)?;
    if !value.is_finite() || value <= 0. {
        return Err(Diagnostic::at(
            t,
            "Expected a positive finite line parameter.",
        ));
    }
    Ok(value)
}
impl Symbols {
    pub(super) fn transmission_line(
        &mut self,
        record: &Record<'_>,
        reference: Name,
    ) -> Result<(Element, String), Diagnostic> {
        let card = line::parse(record).map_err(problem)?;
        let (nodes, mut words) = self.terminals(&reference, card.terminals)?;
        let impedance = positive(&card.impedance)?;
        words.push(format!("Z0={impedance:e}"));
        let delay = match card.timing {
            Timing::Delay(t) => {
                let td = positive(&t)?;
                words.push(format!("TD={td:e}"));
                td
            }
            Timing::Electrical {
                frequency,
                wavelengths,
            } => {
                let hz = positive(&frequency)?;
                words.push(format!("F={hz:e}"));
                let length = if let Some(w) = wavelengths {
                    let nl = positive(&w)?;
                    words.push(format!("NL={nl:e}"));
                    nl
                } else {
                    0.25
                };
                let td = length / hz;
                if !td.is_finite() || td <= 0. {
                    return Err(Diagnostic::at(&frequency, "Unrepresentable line delay."));
                }
                td
            }
        };
        let line = BoundLine {
            name: reference.text.clone(),
            nodes: std::array::from_fn(|i| words[1 + i].clone()),
            impedance,
            delay,
            distributed: None,
        };
        Ok((
            Element {
                reference,
                nodes,
                model: None,
                switch: None,
                line: Some(Box::new(Binding::Ideal(line))),
                bipolar: None,
                mosfet: None,
                diode: super::diode::Instance::default(),
                jfet: None,
                arguments: record.fields[4..].iter().map(|t| t.bytes.clone()).collect(),
                bytes: record.bytes(),
            },
            words.join(" "),
        ))
    }
}

#[derive(Debug)]
pub(super) enum Binding {
    Ideal(BoundLine),
    Distributed {
        name: String,
        nodes: [String; 4],
        model: Rlgc,
    },
}

impl Binding {
    pub(super) fn device(&self) -> (&str, &str, &str, spicesharp::Element<'_>) {
        match self {
            Self::Ideal(line) => line.device(),
            Self::Distributed { name, nodes, model } => (
                name,
                &nodes[0],
                &nodes[1],
                spicesharp::Element::DistributedLine([&nodes[2], &nodes[3]], *model),
            ),
        }
    }

    pub(super) fn transient(&self, reference: &Name) -> Result<BoundLine, Diagnostic> {
        match self {
            Self::Ideal(line) => Ok(line.clone()),
            Self::Distributed { name, nodes, model } => {
                let Some((wave, _)) = model.distortionless([&nodes[2], &nodes[3]]) else {
                    return Err(Diagnostic {
                        bytes: reference.bytes.clone(),
                        message: format!(
                            "{} needs positive L and C with R/L = G/C for transient analysis. DC and AC are available.",
                            reference.text
                        ),
                    });
                };
                Ok(BoundLine {
                    name: name.clone(),
                    nodes: nodes.clone(),
                    impedance: wave.impedance,
                    delay: wave.delay,
                    distributed: Some(*model),
                })
            }
        }
    }
}

// Read the effective numbers by source location. A model sweep may have
// changed the value while preserving the original token and units.
pub(super) fn map_model(
    card: &lossy_line::Model<'_, '_>,
    parameters: &[Parameter],
) -> Result<Rlgc, Diagnostic> {
    let value = |t: &Token<'_>| {
        let v = parameters
            .iter()
            .find(|p| p.bytes == t.bytes)
            .ok_or_else(|| Diagnostic::at(t, "Missing distributed line parameter."))?
            .value;
        if !v.is_finite() || v < 0. {
            return Err(Diagnostic::at(
                t,
                "Expected a finite nonnegative distributed line parameter.",
            ));
        }
        Ok(v)
    };
    let optional = |t: Option<&Token<'_>>| t.map(value).transpose().map(Option::unwrap_or_default);
    let line = Rlgc {
        resistance: optional(card.resistance)?,
        inductance: optional(card.inductance)?,
        conductance: optional(card.conductance)?,
        capacitance: optional(card.capacitance)?,
        length: value(card.length)?,
    };
    if line.length == 0. {
        return Err(Diagnostic::at(card.length, "Line length must be positive."));
    }
    if !line.is_valid() {
        return Err(Diagnostic::at(
            card.name,
            "A distributed line needs nonzero, representable R, L, G or C.",
        ));
    }
    Ok(line)
}

impl Symbols {
    pub(super) fn distributed_line(
        &mut self,
        record: &Record<'_>,
        reference: Name,
        models: &[Model],
    ) -> Result<(Element, String), Diagnostic> {
        let (terminals, token, length, family) = match lossy_line::parse(record).map_err(problem)? {
            Card::Ltra { terminals, model } => (terminals, model, None, "LTRA"),
            Card::Txl {
                terminals,
                model,
                length,
            } => (terminals, model, length, "TXL"),
        };
        let index = self
            .models
            .get(&token.text.to_ascii_uppercase())
            .ok_or_else(|| Diagnostic::at(token, format!("Unknown local {family} model.")))?;
        let binding = &models[*index];
        let mut model = binding
            .distributed
            .filter(|_| binding.family.text.eq_ignore_ascii_case(family))
            .ok_or_else(|| Diagnostic::at(token, format!("Expected a {family} model.")))?;
        let (nodes, mut words) = self.terminals(&reference, terminals)?;
        words.push(binding.name.text.clone());
        if let Some(len) = length {
            model.length = positive(&len)?;
            if !model.is_valid() {
                return Err(Diagnostic::at(
                    &len,
                    "Unrepresentable distributed line parameters at this length.",
                ));
            }
            words.push(format!("LEN={:e}", model.length));
        }
        let line = Binding::Distributed {
            name: reference.text.clone(),
            nodes: std::array::from_fn(|i| words[1 + i].clone()),
            model,
        };
        Ok((
            Element {
                reference,
                nodes,
                model: Some(Name::read(token)?),
                line: Some(Box::new(line)),
                switch: None,
                bipolar: None,
                mosfet: None,
                diode: super::diode::Instance::default(),
                jfet: None,
                arguments: record.fields[4..].iter().map(|t| t.bytes.clone()).collect(),
                bytes: record.bytes(),
            },
            words.join(" "),
        ))
    }
}
