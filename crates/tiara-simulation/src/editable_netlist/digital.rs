//! Bind the digital subset of `PSpice` U cards directly to the shared timing
//! solver.
//!
//! No analog threshold or mixed-mode bridge is inferred.
//! See the `PSpice` Reference Guide, Standard gates and Stimulus devices.
use super::{Diagnostic, identifier, parse_number, source, strict};
use crate::digital_solver::{
    Wired,
    timing::{self, Delay, PulseLevel, Signal, TimedGate, Transition},
};
use crate::logic_gate::{Gate, Logic};
use source::{Record, Token};
use std::collections::{BTreeMap, BTreeSet};

mod stimulus;
#[cfg(test)]
mod tests;

#[derive(Debug)]
pub struct Diagram {
    pub start_ps: u64,
    pub end_ps: u64,
    pub lanes: Vec<(String, Vec<Transition>)>,
}

#[derive(Default)]
struct Network {
    names: Vec<String>,
    numbers: BTreeMap<String, u32>,
    gates: Vec<TimedGate>,
    drivers: Vec<Signal>,
    points: usize,
}

impl Network {
    fn net(&mut self, token: &Token<'_>) -> Result<u32, Diagnostic> {
        let key = name(token)?;
        if key == "0" || key.starts_with("$G_") {
            return Err(Diagnostic::at(
                token,
                "Expected a digital signal, not a supply.",
            ));
        }
        if let Some(id) = self.numbers.get(&key) {
            return Ok(*id);
        }
        let id = u32::try_from(self.names.len() + 1)
            .ok()
            .filter(|n| *n <= 256)
            .ok_or_else(|| Diagnostic::at(token, "More than 256 digital signal lanes."))?;
        self.numbers.insert(key, id);
        self.names.push(token.text.into());
        Ok(id)
    }

    fn bind(
        &mut self,
        record: &Record<'_>,
        models: &BTreeMap<String, Delay>,
        end_ps: u64,
        ideal: bool,
    ) -> Result<(), Diagnostic> {
        let fields: Vec<_> = record.fields.iter().flat_map(source::parts).collect();
        let Some((device, args)) = fields.split_first() else {
            return Err(Diagnostic::at(&record.head, "Missing digital primitive."));
        };
        let (parameters, pins) = params(args, device)?;
        let [power, ground, rest @ ..] = pins else {
            return Err(Diagnostic::at(device, "Missing digital supply pins."));
        };
        if !power.text.eq_ignore_ascii_case("$G_DPWR")
            || !ground.text.eq_ignore_ascii_case("$G_DGND")
        {
            return Err(Diagnostic::at(
                power,
                "Digital gates require $G_DPWR and $G_DGND.",
            ));
        }
        if device.text.eq_ignore_ascii_case("STIM") {
            return self.stimulus(device, parameters, rest, end_ps);
        }
        let logic = match device.text.to_ascii_uppercase().as_str() {
            "INV" => Logic::Not,
            "BUF" => Logic::Buffer,
            "AND" => Logic::And,
            "NAND" => Logic::Nand,
            "OR" => Logic::Or,
            "NOR" => Logic::Nor,
            "XOR" => Logic::Xor,
            _ => return Err(Diagnostic::at(device, "Unsupported digital primitive.")),
        };
        let count = match (logic, parameters) {
            (Logic::Buffer | Logic::Not, []) => 1,
            (Logic::Xor, []) => 2,
            (Logic::And | Logic::Or | Logic::Nand | Logic::Nor | Logic::Xor, [arity]) => {
                width(arity, 2)?
            }
            _ => return Err(Diagnostic::at(device, "Invalid gate input count.")),
        };
        if rest.len() != count + 3 {
            return Err(Diagnostic::at(
                device,
                format!("Expected {count} inputs, output, UGATE model and I/O model."),
            ));
        }
        let model = &rest[count + 1];
        let delay = models
            .get(&name(model)?)
            .ok_or_else(|| Diagnostic::at(model, "Unknown UGATE timing model."))?;
        name(&rest[count + 2])?;
        let inputs = rest[..count]
            .iter()
            .map(|pin| self.net(pin))
            .collect::<Result<_, _>>()?;
        let output = self.net(&rest[count])?;
        self.gates.push(TimedGate {
            wired: Wired {
                part: crate::schematic_document::Id::none(),
                gate: Gate {
                    logic,
                    inputs: count,
                },
                inputs,
                output,
            },
            delay: if ideal { Delay::default() } else { *delay },
        });
        Ok(())
    }
}

fn name(token: &Token<'_>) -> Result<String, Diagnostic> {
    if !identifier(token.text) {
        return Err(Diagnostic::at(token, "Invalid digital identifier."));
    }
    Ok(token.text.to_ascii_uppercase())
}

fn width(token: &Token<'_>, minimum: usize) -> Result<usize, Diagnostic> {
    token
        .text
        .parse()
        .ok()
        .filter(|n| (minimum..=64).contains(n))
        .ok_or_else(|| Diagnostic::at(token, format!("Expected {minimum} to 64 digital pins.")))
}

type Fields<'a, 'b> = &'a [Token<'b>];

fn params<'a, 'b>(
    args: Fields<'a, 'b>,
    device: &Token<'_>,
) -> Result<(Fields<'a, 'b>, Fields<'a, 'b>), Diagnostic> {
    if args.first().is_none_or(|t| t.text != "(") {
        return Ok((&[], args));
    }
    let end = args
        .iter()
        .position(|t| t.text == ")")
        .ok_or_else(|| Diagnostic::at(device, "Unclosed digital parameters."))?;
    Ok((&args[1..end], &args[end + 1..]))
}

fn time(input: &str, at: &Token<'_>) -> Result<u64, Diagnostic> {
    let seconds = parse_number(input).map_err(|why| Diagnostic::at(at, why))?;
    let ticks = timing::picoseconds(seconds).map_err(|why| Diagnostic::at(at, why))?;
    if ticks == 0 && seconds > 0. {
        return Err(Diagnostic::at(
            at,
            "Time is below the digital picosecond resolution.",
        ));
    }
    Ok(ticks)
}

fn model(record: &Record<'_>) -> Result<(String, Delay), Diagnostic> {
    let fields: Vec<_> = record.fields.iter().flat_map(source::parts).collect();
    let [id, kind, args @ ..] = fields.as_slice() else {
        return Err(Diagnostic::at(&record.head, "Missing UGATE model."));
    };
    if !kind.text.eq_ignore_ascii_case("UGATE") {
        return Err(Diagnostic::at(kind, "Expected a UGATE timing model."));
    }
    let args = if args.first().is_some_and(|t| t.text == "(") {
        let (body, rest) = params(args, kind)?;
        if let Some(extra) = rest.first() {
            return Err(Diagnostic::at(extra, "Unexpected field after UGATE model."));
        }
        body
    } else {
        args
    };
    let mut values = BTreeMap::new();
    let mut fields = args;
    while let Some(key) = fields.first() {
        let [_, eq, value, rest @ ..] = fields else {
            return Err(Diagnostic::at(key, "Expected a delay assignment."));
        };
        let prop = key.text.to_ascii_uppercase();
        if eq.text != "="
            || !matches!(
                prop.as_str(),
                "TPLHMN" | "TPLHTY" | "TPLHMX" | "TPHLMN" | "TPHLTY" | "TPHLMX"
            )
        {
            return Err(Diagnostic::at(key, "Unsupported UGATE delay field."));
        }
        if values.insert(prop, time(value.text, value)?).is_some() {
            return Err(Diagnostic::at(key, "Duplicate UGATE delay."));
        }
        fields = if rest.first().is_some_and(|t| t.text == ",") {
            &rest[1..]
        } else {
            rest
        };
    }
    let typical = |key: &str| {
        values
            .get(key)
            .copied()
            .ok_or_else(|| Diagnostic::at(kind, format!("Provide the typical delay {key}.")))
    };
    Ok((
        name(id)?,
        Delay {
            rise_ps: typical("TPLHTY")?,
            fall_ps: typical("TPHLTY")?,
        },
    ))
}

/// Simulate the captured digital deck at exact event times.
///
/// An explicit stop
/// overrides the authored stop for this invocation only. The optional .TRAN
/// display start does not discard the earlier circuit history.
///
/// # Errors
/// Returns byte-located card errors and diagnostics for unsolvable networks.
pub fn transient(text: &str, stop: Option<&str>, ideal: bool) -> Result<Diagram, Diagnostic> {
    let cards = source::scan_digital(text).map_err(|error| Diagnostic {
        bytes: error.bytes,
        message: error.message.into(),
    })?;
    let analysis = strict::parse(&cards)?;
    let mut models = BTreeMap::new();
    let mut names = BTreeSet::new();
    let mut parts = Vec::new();
    let mut location = &cards.title;
    for record in &cards.records {
        let head = &record.head;
        match head.text.to_ascii_uppercase().as_str() {
            ".END" => (),
            ".TRAN" => location = head,
            ".MODEL" => {
                let (key, delay) = model(record)?;
                if models.insert(key, delay).is_some() {
                    return Err(Diagnostic::at(&record.fields[0], "Duplicate timing model."));
                }
            }
            key if key.starts_with('U') && key.len() > 1 => {
                if !names.insert(name(head)?) {
                    return Err(Diagnostic::at(head, "Duplicate digital instance."));
                }
                parts.push(record);
            }
            _ => {
                return Err(Diagnostic::at(
                    head,
                    "Digital Transient requires digital U cards, UGATE models and an optional .TRAN. Mixed analog cards are unsupported.",
                ));
            }
        }
    }
    let tran = analysis.requests.transient;
    if tran.is_some_and(|t| t.startup_requested || t.step_ceiling.is_some()) {
        return Err(Diagnostic::at(
            location,
            "Digital timing does not use analog startup or integration limits.",
        ));
    }
    let start_ps = timing::picoseconds(tran.map_or(0., |t| t.no_print_until))
        .map_err(|e| Diagnostic::at(location, e))?;
    let end_ps = match stop {
        Some(duration) => time(duration, location)?,
        None => timing::picoseconds(tran.map_or(1e-6, |t| t.final_time))
            .map_err(|e| Diagnostic::at(location, e))?,
    };
    if end_ps <= start_ps {
        return Err(Diagnostic::at(
            location,
            "Stop must follow the display start.",
        ));
    }
    let mut network = Network::default();
    for part in &parts {
        network.bind(part, &models, end_ps, ideal)?;
    }
    if network.gates.is_empty() {
        return Err(Diagnostic::at(
            location,
            "Add a digital U gate before running Digital Transient.",
        ));
    }
    let mut waves = timing::simulate(&network.gates, &network.drivers, end_ps).map_err(|why| {
        let token = parts.iter().flat_map(|r| &r.fields).find(|t| {
            network
                .numbers
                .get(&t.text.to_ascii_uppercase())
                .is_some_and(|id| why.starts_with(&format!("N{id} ")))
        });
        Diagnostic::at(token.unwrap_or(&parts[0].head), why)
    })?;
    let lanes = network
        .names
        .into_iter()
        .zip(1_u32..)
        .map(|(name, id)| {
            let mut edges = waves.remove(&id).unwrap_or_default();
            let first = edges
                .partition_point(|edge| edge.at_ps <= start_ps)
                .saturating_sub(1);
            edges.drain(..first);
            if let Some(edge) = edges.first_mut() {
                edge.at_ps = start_ps;
            }
            (name, edges)
        })
        .collect();
    Ok(Diagram {
        start_ps,
        end_ps,
        lanes,
    })
}
