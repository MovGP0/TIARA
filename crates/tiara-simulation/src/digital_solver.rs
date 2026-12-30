//! Working out what a circuit of gates does.
//!
//! Nothing here is about voltages. A net is high or low, a gate makes its
//! answer from what is on its inputs, and the whole thing is settled by
//! doing that over and over until nothing changes.
//!
//! **Everything it needs is known now.** What each gate computes and how
//! many inputs it takes come from the class the component bar names it by
//! ([`crate::logic_gate::of_class`]); which pin carries the answer comes
//! from the facing, measured across every gate the bar offers
//! ([`crate::logic_gate::output_pin`]); and which nets the pins sit on come
//! from [`crate::netlist`].
//!
//! **A circuit that never settles is said not to, rather than stopped at
//! wherever it had reached.** Two inverters nose to tail are a circuit with
//! no answer, and a ring of three is an oscillator; both are real things
//! someone may draw, and returning the state of the last go round as though
//! it were the answer would be worse than saying there is none.

use std::collections::BTreeMap;

use crate::logic_gate::{self, Gate};
use crate::netlist;
use crate::schematic_document::{Document, Id};

pub mod timing;

/// How many times round before a circuit is called unsettled.
///
/// A settling circuit takes at most one go per gate, since each go carries
/// an answer at least one gate further; anything past that is going round.
pub const GOES: usize = 2;

/// What can go wrong.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// An unresolved virtual path would silently omit an electrical edge.
    InvalidConnection(String),
    /// Nothing on the sheet is a gate.
    NothingDigital,
    /// The circuit never settles. The text names a net that keeps
    /// changing, which is where someone would start looking.
    NeverSettles(String),
    /// A part looks like a gate but its pins do not say which is the
    /// output. The text names it.
    NoOutput(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidConnection(message) => f.write_str(message),
            Self::NothingDigital => write!(f, "there are no gates on this sheet"),
            Self::NeverSettles(net) => {
                write!(f, "the circuit never settles - {net} keeps changing")
            }
            Self::NoOutput(part) => write!(f, "{part}'s pins do not say which is its output"),
        }
    }
}

impl std::error::Error for Error {}

/// One gate, as the solver holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wired {
    /// Which part it is.
    pub part: Id,
    /// What it computes.
    pub gate: Gate,
    /// The nets its inputs sit on, in the order the pins are drawn.
    pub inputs: Vec<u32>,
    /// The net its answer goes to.
    pub output: u32,
}

/// What every net settled to.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Settled {
    /// Each net and whether it is high.
    pub nets: BTreeMap<u32, bool>,
    /// How many goes it took.
    pub goes: usize,
}

impl Settled {
    /// Whether a net is high.
    #[must_use]
    pub fn high(&self, net: u32) -> bool {
        self.nets.get(&net).copied().unwrap_or_default()
    }
}

/// The gates on a sheet, wired to the nets they sit on.
///
/// `class_of` says what class a part's kind is built from - the component
/// registry answers that - and anything it does not call a gate is passed
/// over, so a sheet of resistors gives nothing rather than a mistake.
///
/// # Errors
///
/// [`Error::NoOutput`] where a part is a gate by its class but its pins do
/// not say which one carries the answer.
pub fn wired(
    document: &Document,
    class_of: &impl Fn(&str) -> Option<String>,
) -> Result<Vec<Wired>, Error> {
    if let Some(message) = document.virtual_connection_errors().into_iter().next() {
        return Err(Error::InvalidConnection(message));
    }
    let nets = netlist::nets(document);
    let net_at = |at: crate::schematic_document::Point| -> Option<u32> {
        nets.iter().find(|net| net.holds(at)).map(|net| net.number)
    };

    let mut found = Vec::new();
    for part in document.parts() {
        if part.hidden
            || document.is_jumper(part)
            || document.is_power_marker(part)
            || crate::draft_symbols::is_bench_instrument(part)
        {
            continue;
        }
        let Some(gate) = class_of(&part.kind).and_then(|class| logic_gate::of_class(&class)) else {
            continue;
        };

        let facings: Vec<crate::ddb_device::Facing> =
            part.pins.iter().map(|pin| pin.facing).collect();
        let Some(which) = logic_gate::output_pin(&facings) else {
            return Err(Error::NoOutput(part.label.clone()));
        };

        let places = part.pin_places();
        let Some(output) = places.get(which).and_then(|(_, at)| net_at(*at)) else {
            continue;
        };
        let inputs: Vec<u32> = places
            .iter()
            .enumerate()
            .filter(|(at, _)| *at != which)
            .filter_map(|(_, (_, at))| net_at(*at))
            .collect();

        found.push(Wired {
            part: part.id,
            gate,
            inputs,
            output,
        });
    }
    Ok(found)
}

fn gate_outputs(gates: &[Wired]) -> Result<std::collections::BTreeSet<u32>, String> {
    let mut outputs = std::collections::BTreeSet::new();
    for gate in gates {
        if gate.inputs.len() != gate.gate.inputs {
            return Err(format!(
                "Gate {:?} has missing input connections",
                gate.part
            ));
        }
        if !outputs.insert(gate.output) {
            return Err(format!("N{} has multiple gate outputs", gate.output));
        }
    }
    Ok(outputs)
}

/// Settles a circuit of gates.
///
/// # Errors
/// Returns named wiring, driver, device or settling failures.
pub fn table(
    document: &Document,
    class_of: &impl Fn(&str) -> Option<String>,
) -> Result<crate::simulator::Table, String> {
    let gates = wired(document, class_of).map_err(|why| why.to_string())?;
    if gates.is_empty() {
        return Err(Error::NothingDigital.to_string());
    }
    let nets = netlist::nets(document);
    let net_at = |at| nets.iter().find(|net| net.holds(at)).map(|net| net.number);
    let mut driven = BTreeMap::new();
    let mut ground = std::collections::BTreeSet::new();
    for part in document
        .parts()
        .iter()
        .filter(|part| !part.hidden && crate::spice_netlist::is_reference(document, part))
    {
        for (_, at) in part.pin_places() {
            if let Some(net) = net_at(at) {
                ground.insert(net);
                driven.insert(net, false);
            }
        }
    }
    let outputs = gate_outputs(&gates)?;
    for part in document.parts().iter().filter(|part| !part.hidden) {
        if document.is_jumper(part) || document.is_power_marker(part) {
            netlist::validate_jumper(part, &nets)?;
            continue;
        }
        if crate::spice_netlist::is_reference(document, part)
            || gates.iter().any(|gate| gate.part == part.id)
            || crate::draft_symbols::is_bench_instrument(part)
        {
            continue;
        }
        if !part.label.starts_with(['V', 'v']) || part.pins.len() != 2 {
            return Err(format!(
                "{} is not supported by the digital solver",
                part.label
            ));
        }
        let places = part.pin_places();
        let input =
            net_at(places[0].1).ok_or_else(|| format!("{} is not connected", part.label))?;
        let reference =
            net_at(places[1].1).ok_or_else(|| format!("{} has no ground reference", part.label))?;
        if !ground.contains(&reference) {
            return Err(format!(
                "{} needs a grounded negative terminal for Digital mode",
                part.label
            ));
        }
        let value = crate::expression::evaluate(&part.value)
            .map_err(|_| format!("{} needs a logical 0 or 1 value", part.label))?;
        let high = if value == 0.0 {
            false
        } else if value.to_bits() == 1.0_f64.to_bits() {
            true
        } else {
            return Err(format!(
                "{} needs a logical 0 or 1 value; analogue thresholds are not supported",
                part.label
            ));
        };
        if driven.insert(input, high).is_some() {
            return Err(format!("N{input} has conflicting external drivers"));
        }
    }
    for output in &outputs {
        if driven.contains_key(output) {
            return Err(format!(
                "N{output} has both a gate output and an external driver"
            ));
        }
    }
    for gate in &gates {
        for input in &gate.inputs {
            if !driven.contains_key(input) && !outputs.contains(input) {
                return Err(format!("N{input} is a floating digital input"));
            }
        }
    }
    ensure_combinational(&gates, outputs)?;
    let settled = settle(&gates, &driven).map_err(|why| why.to_string())?;
    let mut columns = vec!["sample".to_owned()];
    let mut row = vec![0.0];
    for (net, high) in settled.nets {
        columns.push(format!("Logic(N{net})"));
        row.push(f64::from(u8::from(high)));
    }
    Ok(crate::simulator::Table {
        columns,
        rows: vec![row],
    })
}

fn ensure_combinational(
    gates: &[Wired],
    mut pending: std::collections::BTreeSet<u32>,
) -> Result<(), String> {
    loop {
        let before = pending.len();
        for gate in gates {
            if gate.inputs.iter().all(|input| !pending.contains(input)) {
                pending.remove(&gate.output);
            }
        }
        if pending.is_empty() {
            return Ok(());
        }
        if pending.len() == before {
            return Err("Digital feedback and sequential state are not supported".to_owned());
        }
    }
}

/// Settles a circuit of gates.
///
/// `driven` says which nets are held high from outside - what a signal
/// generator or a switch would put there. Everything else starts low.
///
/// # Errors
///
/// [`Error::NothingDigital`] where there are no gates, and
/// [`Error::NeverSettles`] where the circuit goes round for ever.
pub fn settle(gates: &[Wired], driven: &BTreeMap<u32, bool>) -> Result<Settled, Error> {
    if gates.is_empty() {
        return Err(Error::NothingDigital);
    }

    let mut nets: BTreeMap<u32, bool> = driven.clone();
    for gate in gates {
        nets.entry(gate.output).or_insert(false);
        for net in &gate.inputs {
            nets.entry(*net).or_insert(false);
        }
    }

    // At most one go per gate, plus one to see that nothing changed.
    let most = gates.len() * GOES + 1;
    for went in 1..=most {
        let mut changed: Option<u32> = None;
        for gate in gates {
            // A net held from outside is not something a gate may change.
            if driven.contains_key(&gate.output) {
                continue;
            }
            let inputs: Vec<bool> = gate
                .inputs
                .iter()
                .map(|net| nets.get(net).copied().unwrap_or_default())
                .collect();
            let answer = gate.gate.of(&inputs);
            if nets.insert(gate.output, answer) != Some(answer) {
                changed = Some(gate.output);
            }
        }
        if changed.is_none() {
            return Ok(Settled { nets, goes: went });
        }
        if went == most {
            return Err(Error::NeverSettles(format!(
                "N{}",
                changed.unwrap_or_default()
            )));
        }
    }
    Err(Error::NeverSettles("something".to_owned()))
}

#[cfg(test)]
#[path = "digital_solver_tests.rs"]
mod digital_solver_tests;
