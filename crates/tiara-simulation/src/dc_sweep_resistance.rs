//! Temporary resistive controls in the schematic DC Transfer dialog.
//! The SPICE command parser continues to treat a named axis as a source.

use super::SourceAxis;
use crate::schematic_document::Document;
use crate::spice_netlist::{Netlist, potentiometer_legs, resistive_sweep_targets};

#[derive(Debug)]
pub(super) enum ResistiveTarget {
    Resistor(String),
    Potentiometer { first: String, second: String },
}

pub fn validate_resistive_bounds(
    name: &str,
    start: f64,
    stop: f64,
    nested: bool,
) -> Result<(), String> {
    if name.starts_with("POT ") {
        if nested {
            return Err(format!("{name} cannot be used for a nested sweep."));
        }
        if ![start, stop]
            .into_iter()
            .all(|v| (0.0..=100.0).contains(&v))
        {
            return Err(format!(
                "{name} position must be between 0 and 100 percent."
            ));
        }
    } else if name.starts_with(['R', 'r'])
        && ![start, stop].into_iter().all(|v| v.is_finite() && v > 0.0)
    {
        return Err(format!("{name} resistance must be positive in ohms."));
    }
    Ok(())
}

impl ResistiveTarget {
    pub(super) fn capture(
        axis: &SourceAxis,
        document: &Document,
        nested: bool,
    ) -> Result<Option<Self>, String> {
        let name = &axis.name;
        if !name.starts_with(['R', 'r']) && !name.starts_with("POT ") {
            return Ok(None);
        }
        let targets = resistive_sweep_targets(document);
        let mut matches = targets.into_iter().filter(|s| s.eq_ignore_ascii_case(name));
        let (Some(selected), None) = (matches.next(), matches.next()) else {
            return Err(format!(
                "{name} must identify exactly one available resistive control."
            ));
        };
        let (Some(&start), Some(&stop)) = (axis.values.first(), axis.values.last()) else {
            return Err(format!("{name} sweep is empty."));
        };
        validate_resistive_bounds(&selected, start, stop, nested)?;
        Ok(Some(selected.strip_prefix("POT ").map_or_else(
            || Self::Resistor(selected.clone()),
            |label| Self::Potentiometer {
                first: format!("R{label}_A"),
                second: format!("R{label}_B"),
            },
        )))
    }

    pub(super) fn apply(&self, deck: &mut Netlist, value: f64) -> Result<(), String> {
        match self {
            Self::Resistor(name) => {
                let part = Resistor::find(deck, name)?;
                part.set(deck, value)?;
            }
            Self::Potentiometer { first, second } => {
                let a = Resistor::find(deck, first)?;
                let b = Resistor::find(deck, second)?;
                if !a.end.eq_ignore_ascii_case(&b.start) {
                    return Err(format!(
                        "{first} and {second} do not share the expected wiper."
                    ));
                }
                let total = a.ohms + b.ohms;
                if !total.is_finite() || !(0.0..=100.0).contains(&value) {
                    return Err(format!(
                        "Invalid total resistance or position for {first} and {second}."
                    ));
                }
                // Match the compiler's minimum leg of 1e-10 times the
                // track resistance at either stop. The solver rejects zero.
                let (left, right) = potentiometer_legs(total, value);
                a.set(deck, left)?;
                b.set(deck, right)?;
            }
        }
        Ok(())
    }
}

struct Resistor {
    line: usize,
    name: String,
    start: String,
    end: String,
    ohms: f64,
}

impl Resistor {
    fn find(deck: &Netlist, reference: &str) -> Result<Self, String> {
        let mut depth = 0_usize;
        let mut found = None;
        for (line, card) in deck.lines.iter().enumerate() {
            let mut fields = card.split_ascii_whitespace();
            let Some(name) = fields.next() else { continue };
            if name.eq_ignore_ascii_case(".subckt") {
                depth += 1;
            } else if name.eq_ignore_ascii_case(".ends") {
                depth = depth.saturating_sub(1);
            } else if depth == 0 && name.eq_ignore_ascii_case(reference) {
                if found.is_some() {
                    return Err(format!(
                        "{reference} is ambiguous in the generated circuit."
                    ));
                }
                let (Some(start), Some(end), Some(value), None) =
                    (fields.next(), fields.next(), fields.next(), fields.next())
                else {
                    return Err(format!(
                        "{reference} needs an ordinary two-terminal resistor."
                    ));
                };
                let ohms = tiara_formats::numeric_format::parse_engineering_number(value)
                    .ok()
                    .filter(|v| v.is_finite() && *v > 0.0)
                    .ok_or_else(|| format!("{reference} has invalid resistance {value}."))?;
                found = Some(Self {
                    line,
                    name: name.into(),
                    start: start.into(),
                    end: end.into(),
                    ohms,
                });
            }
        }
        found.ok_or_else(|| format!("{reference} is missing from the generated circuit."))
    }

    fn set(&self, deck: &mut Netlist, ohms: f64) -> Result<(), String> {
        if !ohms.is_finite() || ohms <= 0.0 || !ohms.recip().is_finite() {
            return Err(format!(
                "{} sweep resistance is unrepresentable.",
                self.name
            ));
        }
        deck.lines[self.line] = format!("{} {} {} {ohms:e}", self.name, self.start, self.end);
        Ok(())
    }
}
