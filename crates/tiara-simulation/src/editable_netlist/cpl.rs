//! Bind lossless P lines without exposing modal nodes as authored terminals.
use super::{Analyses, Diagnostic, Element, Model, Name, Record, Symbols, Token, number, problem};
use crate::dc_solver::BoundLine;
use std::sync::Arc;
use tiara_format_spice::cpl;

impl super::Program {
    pub(super) fn modal_owner(&self, name: &str) -> Option<&Name> {
        let (offset, _) = name.strip_prefix("#P")?.split_once("#mode")?;
        let start = offset.parse::<usize>().ok()?;
        self.elements
            .iter()
            .map(|e| &e.reference)
            .find(|r| r.bytes.start == start)
    }
}

#[derive(Debug)]
pub(super) struct Matrices {
    inductance: Vec<f64>,
    capacitance: Vec<f64>,
    length: f64,
}

fn zero_loss(tokens: &[Token<'_>], n: usize) -> Result<(), Diagnostic> {
    let Some(first) = tokens.first() else {
        return Ok(());
    };
    if ![1, n, n * (n + 1) / 2].contains(&tokens.len()) {
        return Err(Diagnostic::at(
            first,
            "CPL R and G require zero, a diagonal or a packed triangle.",
        ));
    }
    for t in tokens {
        if number(t)? != 0. {
            return Err(Diagnostic::at(
                t,
                "Only lossless CPL lines are supported. R and G must be zero.",
            ));
        }
    }
    Ok(())
}

impl Matrices {
    pub(super) fn declared(record: &Record<'_>) -> bool {
        record
            .fields
            .get(1)
            .and_then(|t| tiara_format_spice::source::parts(t).next())
            .is_some_and(|t| t.text.eq_ignore_ascii_case("CPL"))
    }

    pub(super) fn model(record: &Record<'_>, analyses: &Analyses) -> Result<Model, Diagnostic> {
        let card = cpl::model(record).map_err(problem)?;
        let name = Name::read(&card.name)?;
        let family = Name::read(&card.family)?;
        let length = number(&card.length)?;
        let inductance = card
            .inductance
            .iter()
            .map(number)
            .collect::<Result<Vec<_>, _>>()?;
        let capacitance = card
            .capacitance
            .iter()
            .map(number)
            .collect::<Result<Vec<_>, _>>()?;
        let modes = tiara_spice::cpl::modes(&inductance, &capacitance, length).map_err(|why| {
            let t = match why.field() {
                "L" => card.inductance.first(),
                "C" => card.capacitance.first(),
                _ => Some(&card.length),
            };
            Diagnostic::at(t.unwrap_or(&card.family), why.to_string())
        })?;
        zero_loss(&card.resistance, modes.len())?;
        zero_loss(&card.conductance, modes.len())?;
        Ok(Model {
            distributed: None,
            coupled: Some(Box::new(Self {
                inductance,
                capacitance,
                length,
            })),
            default_nominal_kelvin: analyses.temperatures.nominal() + 273.15,
            junction_shunt: analyses
                .numerical
                .junction_shunt
                .unwrap_or(tiara_spice::DEFAULT_JUNCTION_SHUNT),
            name,
            family,
            parameters: Vec::new(),
            bytes: record.bytes(),
        })
    }

    pub(super) fn card(&self, name: &str) -> String {
        let triangle = |entries: &[f64]| {
            entries
                .iter()
                .map(|v| format!("{v:e}"))
                .collect::<Vec<_>>()
                .join(" ")
        };
        format!(
            ".MODEL {name} CPL LENGTH={:e} L={} C={}",
            self.length,
            triangle(&self.inductance),
            triangle(&self.capacitance)
        )
    }
}

impl Symbols {
    pub(super) fn coupled_line(
        &mut self,
        record: &Record<'_>,
        reference: Name,
        declarations: &[Model],
    ) -> Result<(Element, String), Diagnostic> {
        let card = cpl::parse(record).map_err(problem)?;
        let key = card.model.text.to_ascii_uppercase();
        let index = self
            .models
            .get(&key)
            .ok_or_else(|| Diagnostic::at(card.model, "Unknown local CPL model."))?;
        let binding = &declarations[*index];
        let model = binding
            .coupled
            .as_ref()
            .ok_or_else(|| Diagnostic::at(card.model, "Expected a CPL model."))?;
        let length = card
            .length
            .as_ref()
            .map(number)
            .transpose()?
            .unwrap_or(model.length);
        let channels = tiara_spice::cpl::modes(&model.inductance, &model.capacitance, length)
            .map_err(|why| {
                Diagnostic::at(card.length.as_ref().unwrap_or(card.model), why.to_string())
            })?;
        if card.terminals.len() != 2 * (channels.len() + 1) {
            return Err(Diagnostic::at(
                card.model,
                format!(
                    "CPL model {} requires {} signals and a return at each end.",
                    binding.name.text,
                    channels.len()
                ),
            ));
        }
        let (nodes, mut words) = self.terminals(&reference, card.terminals)?;
        let pins: Arc<[String]> = Arc::from(&words[1..]);
        let mut lines = Vec::with_capacity(channels.len());
        for (i, mode) in channels.iter().enumerate() {
            // Offsets are unique and bounded, even for long authored names.
            // '#' cannot occur in an authored node or device identifier.
            let name = format!("#P{}#mode{i}", reference.bytes.start);
            let line = BoundLine::modal(name, Arc::clone(&pins), mode);
            self.modal_unknowns += line.unknowns();
            if self.modal_unknowns > tiara_spice::MAX_SPARSE_UNKNOWNS {
                return Err(Diagnostic::at(
                    &record.head,
                    tiara_spice::Error::TooLarge(self.modal_unknowns).to_string(),
                ));
            }
            lines.push(line);
        }
        words.push(binding.name.text.clone());
        if card.length.is_some() {
            words.push(format!("LEN={length:e}"));
        }
        Ok((
            Element {
                reference,
                nodes,
                model: Some(Name::read(card.model)?),
                lines,
                switch: None,
                bipolar: None,
                mosfet: None,
                jfet: None,
                diode: super::diode::Instance::default(),
                arguments: record.fields[card.terminals.len()..]
                    .iter()
                    .map(|t| t.bytes.clone())
                    .collect(),
                bytes: record.bytes(),
            },
            words.join(" "),
        ))
    }
}
