//! Compile an immutable snapshot of an edited deck. No schematic, filesystem
//! or solver state participates in name binding or validation.
mod ac;
mod ac_transfer;
pub use ac::AcNodeVoltage;
pub use ac_transfer::{AcResponse, AcTransfer};
mod bipolar;
mod coupling;
mod cpl;
pub use coupling::CouplingCard;
mod device;
pub mod digital;
mod diode;
mod jfet;
mod line;
mod mosfet;
pub(crate) use diode::selected_diode;
mod nodal;
mod noise;
mod passive;
mod schematic;
pub use noise::NoiseRun;
pub(crate) use schematic::schematic_models;
mod switch;
mod transfer;
mod transient;

// Cards bound directly by the editor bypass the legacy device reader.
const DIRECT: [char; 18] = [
    'P', 'p', 'T', 't', 'O', 'o', 'Y', 'y', 'J', 'j', 'M', 'm', 'Q', 'q', 'S', 's', 'W', 'w',
];
pub use nodal::NodeVoltage;
pub use transfer::{DcTransfer, TemperatureRun};
pub use transient::TransientRun;
mod model;
mod model_axes;
pub use crate::spice_commands::strict::Diagnostic;
use crate::spice_commands::{
    dc::Target,
    identifier, parse_number,
    strict::{self, Analyses, Temperatures},
};
use crate::spice_netlist::{Analysis, Netlist};
pub use model::{Model, Parameter};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use tiara_format_spice::source::{self, Problem, Record, Token};

#[derive(Debug)]
pub struct Program {
    pub netlist: Netlist,
    pub elements: Vec<Element>,
    /// One entry per authored K card, even when the solver needs several pairs.
    pub coupling_cards: Vec<CouplingCard>,
    pub models: Vec<Model>,
    pub analyses: Analyses,
    axes: model_axes::Axes,
    couplings: tiara_spice::Couplings,
    passive_values: BTreeMap<String, passive::Passive>,
    resistor_temperatures: BTreeMap<String, f64>,
}

impl Program {
    fn pivoting(&self) -> Result<tiara_spice::Pivoting, Diagnostic> {
        let options = self.analyses.numerical;
        tiara_spice::Pivoting::new(options.pivot_relative, options.pivot_absolute)
            .map_err(|why| self.solve_error(&why))
    }

    const fn tolerances(&self) -> tiara_spice::Tolerances {
        let options = self.analyses.numerical;
        tiara_spice::Tolerances {
            relative: options.relative,
            voltage: options.absolute_voltage,
            current: options.absolute_current,
        }
    }
}

#[derive(Debug)]
pub struct Name {
    pub text: String,
    pub bytes: Range<usize>,
}
impl Element {
    // Passive model references are retained for source navigation. Their
    // values have already been evaluated in the normalized device cards.
    fn runtime_model(&self) -> Option<&Name> {
        if self
            .reference
            .text
            .starts_with(['R', 'r', 'L', 'l', 'C', 'c'])
        {
            None
        } else {
            self.model.as_ref()
        }
    }
}

impl Name {
    fn read(token: &Token<'_>) -> Result<Self, Diagnostic> {
        if !identifier(token.text) {
            return Err(Diagnostic::at(token, "Invalid identifier."));
        }
        Ok(Self {
            text: token.text.into(),
            bytes: token.bytes.clone(),
        })
    }
}

#[derive(Debug)]
pub struct Element {
    pub reference: Name,
    pub nodes: Vec<Name>,
    pub model: Option<Name>,
    switch: Option<Box<crate::dc_solver::BoundSwitch>>,
    lines: Vec<line::BoundLine>,
    bipolar: Option<Box<bipolar::Device>>,
    mosfet: Option<Box<mosfet::Instance>>,
    diode: diode::Instance,
    jfet: Option<Box<jfet::Device>>,
    pub arguments: Vec<Range<usize>>,
    pub bytes: Range<usize>,
}

fn number(t: &Token<'_>) -> Result<f64, Diagnostic> {
    parse_number(t.text).map_err(|why| Diagnostic::at(t, why))
}

fn problem(e: Problem) -> Diagnostic {
    Diagnostic {
        bytes: e.bytes,
        message: e.message.into(),
    }
}

#[derive(Default)]
struct Symbols {
    temperatures: Temperatures,
    passive_values: BTreeMap<String, passive::Passive>,
    resistor_temperatures: BTreeMap<String, f64>,
    windings: Vec<passive::Winding>,
    passives: BTreeMap<String, passive::Parameters>,
    references: BTreeSet<String>,
    modal_unknowns: usize,
    voltage_sources: BTreeMap<String, (String, usize)>,
    nodes: BTreeMap<String, String>,
    models: BTreeMap<String, usize>,
}

impl Symbols {
    fn validate_input(
        &self,
        card: &Record<'_>,
        name: &str,
        allow_resistor: bool,
    ) -> Result<(), Diagnostic> {
        let key = name.to_ascii_uppercase();
        if (key.starts_with(['V', 'I']) || (allow_resistor && key.starts_with('R')))
            && self.references.contains(&key)
        {
            return Ok(());
        }
        let bytes = if card.head.text.eq_ignore_ascii_case(".NOISE") {
            // A terminal can have the same spelling as the unavailable drive.
            card.fields
                .iter()
                .flat_map(source::parts)
                .skip_while(|part| part.text != ")")
                .nth(1)
                .map(|part| part.bytes)
        } else {
            card.fields
                .iter()
                .find(|t| t.text.eq_ignore_ascii_case(name))
                .map(|token| token.bytes.clone())
        };
        Err(Diagnostic {
            bytes: bytes.unwrap_or_else(|| card.head.bytes.clone()),
            message: if allow_resistor {
                format!("Expected an independent source or resistor, found {name}.")
            } else {
                format!("Expected an independent source, found {name}.")
            },
        })
    }

    fn validate(&self, card: &Record<'_>, analyses: &Analyses) -> Result<(), Diagnostic> {
        if card.head.text.eq_ignore_ascii_case(".DC")
            && let Some(dc) = &analyses.requests.dc
        {
            let mut first: Option<&str> = None;
            for sweep in std::iter::once(&dc.main).chain(&dc.nested) {
                let name = match &sweep.target {
                    Target::Named(name) => {
                        self.validate_input(card, name, true)?;
                        name.as_str()
                    }
                    Target::ModelParameter { .. } => continue,
                    Target::Temperature => crate::temperature::SWEPT,
                    Target::GlobalParameter(_) => {
                        return Err(Diagnostic::at(
                            &card.head,
                            "Global parameter sweeps require a captured schematic.",
                        ));
                    }
                };
                if first.is_some_and(|s| s.eq_ignore_ascii_case(name)) {
                    return Err(Diagnostic::at(
                        &card.head,
                        "Nested sweeps require different targets.",
                    ));
                }
                first = Some(name);
            }
        }
        if card.head.text.eq_ignore_ascii_case(".NOISE")
            && let Some(noise) = &analyses.requests.noise
        {
            self.validate_input(card, &noise.source, false)?;
            for node in std::iter::once(&noise.node).chain(&noise.reference) {
                if !self.nodes.contains_key(&node.to_ascii_uppercase()) {
                    // A continued differential selector can put the missing
                    // terminal on a different physical line than the V prefix.
                    let selector = &card.fields[0];
                    let token = if selector.text.contains(')') {
                        None
                    } else {
                        card.fields
                            .iter()
                            .flat_map(source::parts)
                            .skip_while(|part| part.text != "(")
                            .take_while(|part| part.text != ")")
                            .find(|part| part.text == node)
                    };
                    return Err(Diagnostic::at(
                        token.as_ref().unwrap_or(selector),
                        format!("Unknown noise terminal {node}."),
                    ));
                }
            }
        }
        Ok(())
    }
}

/// Compile supported cards with case-insensitive binding.
///
/// The source map retains the original spellings. Solver cards use the first node spelling.
/// Multiple analysis requests remain available separately for scheduling.
///
/// # Errors
/// Return the source range of an invalid or unsupported card. No partially
/// compiled deck is returned, even for an error after the last device.
pub fn compile(text: &str) -> Result<Program, Diagnostic> {
    let source = source::scan(text).map_err(problem)?;
    let analyses = strict::parse(&source)?;
    let mut program = bind_cards(&source, analyses, &[])?;
    program.axes = model_axes::Axes::bind(text, &program)?;
    Ok(program)
}

fn bind_cards(
    source: &source::Source<'_>,
    analyses: Analyses,
    changes: &[(usize, f64)],
) -> Result<Program, Diagnostic> {
    let mut symbols = Symbols {
        temperatures: analyses.temperatures,
        ..Symbols::default()
    };
    let mut models = Vec::new();
    for card in &source.records {
        if card.head.text.starts_with(['v', 'V']) {
            let index = symbols.voltage_sources.len();
            symbols.voltage_sources.insert(
                card.head.text.to_ascii_uppercase(),
                (card.head.text.to_owned(), index),
            );
        }
        if card.head.text.eq_ignore_ascii_case(".MODEL") {
            let model = Model::read_case(card, changes, &analyses)?;
            if symbols
                .models
                .insert(model.name.text.to_ascii_uppercase(), models.len())
                .is_some()
            {
                return Err(Diagnostic {
                    bytes: model.name.bytes,
                    message: "Duplicate model.".into(),
                });
            }
            if matches!(model.device_kind(), b'R' | b'C' | b'L') {
                symbols.passives.insert(
                    model.name.text.to_ascii_uppercase(),
                    passive::Parameters::read(&model)?,
                );
            }
            models.push(model);
        }
    }
    let mut netlist = Netlist {
        title: source.title.text.into(),
        asking: (analyses.operating_point && analyses.locations.len() == 1)
            .then_some(Analysis::OperatingPoint),
        ..Netlist::default()
    };
    let mut elements = Vec::new();
    for card in &source.records {
        if card.head.text.starts_with(['K', 'k']) {
            if !symbols
                .references
                .insert(card.head.text.to_ascii_uppercase())
            {
                return Err(Diagnostic::at(&card.head, "Duplicate device."));
            }
        } else if !card.head.text.starts_with('.') {
            let (element, line) = symbols.device(card, &models)?;
            netlist.lines.push(line);
            elements.push(element);
        }
    }
    let (couplings, coupling_cards) =
        coupling::bind(&source.records, &symbols.windings, &mut netlist.lines)?;
    if elements.is_empty() {
        return Err(Diagnostic::at(&source.title, "No devices in the circuit."));
    }
    for card in &source.records {
        symbols.validate(card, &analyses)?;
    }
    // Never strip a declaration. A backend unable to apply a named model
    // must decline the deck instead of solving a default diode.
    netlist.lines.extend(models.iter().map(Model::card));
    Ok(Program {
        axes: model_axes::Axes::default(),
        netlist,
        elements,
        coupling_cards,
        models,
        analyses,
        couplings,
        passive_values: symbols.passive_values,
        resistor_temperatures: symbols.resistor_temperatures,
    })
}
