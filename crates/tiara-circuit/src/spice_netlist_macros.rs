//! Flatten SPICE definitions and editable blocks per placement. The result
//! is shared by the draft netlist view, SPICE text export and solver inputs.
//! No path stored in an imported draft grants access to a model library.
use super::{BTreeMap, BTreeSet, Document, Net, Part, nodes_of};
use crate::global_parameters::Bindings;
use crate::macro_interface::{Interface, Source};
use crate::spice_commands::library_number as number;
#[path = "spice_netlist_blocks.rs"]
mod blocks;
#[path = "spice_netlist_macro_parameters.rs"]
mod parameters;
#[path = "spice_netlist_subcircuits.rs"]
mod subcircuits;
pub use subcircuits::expand_transient_subcircuits;
use tiara_format_spice_library::body::{Body, Call, CurrentTable, Definition, Statement, select};

/// Flatten the visible macro instances with the solver's node numbers and
/// reference namespace. The caller handles the remaining stock components.
///
/// # Errors
/// A single invalid or unresolved instance refuses the entire expansion.
pub fn placed_macro_cards(document: &Document) -> Result<Vec<String>, String> {
    let nets = super::netlist::nets(document);
    let numbers = super::number_the_nodes(document, &nets);
    let mut names = super::draft_references(document, &super::element_references(document));
    let bindings = super::bindings_for_case(document, None)?;
    let mut cards = Vec::new();
    for part in document
        .parts()
        .iter()
        .filter(|p| !p.hidden && p.kind == "Macro")
    {
        cards.extend(
            expand(document, part, &nets, &numbers, &bindings, &mut names, None)
                .map_err(|why| format!("{}: {why}", part.label))?,
        );
    }
    Ok(cards)
}

pub(super) fn expand(
    document: &Document,
    part: &Part,
    nets: &[Net],
    numbers: &BTreeMap<u32, String>,
    bindings: &Bindings,
    names: &mut BTreeSet<String>,
    switching: Option<bool>,
) -> Result<Vec<String>, String> {
    let mut expansion = Expansion::new(part.id.number());
    expansion.switching = switching;
    expansion.placement(document, part, nets, numbers, bindings)?;
    expansion.finish(names)
}

fn declares_mode(defaults: &str) -> bool {
    defaults.split_inclusive('=').any(|field| {
        field
            .strip_suffix('=')
            .and_then(|lhs| lhs.split_whitespace().next_back())
            .is_some_and(|key| key.eq_ignore_ascii_case("TR_Mode"))
    })
}

/// Whether an active placement explicitly declares the transient model selector.
#[must_use]
pub fn has_transient_model(document: &Document) -> bool {
    document.parts().iter().any(|part| {
        !part.hidden && document.macro_body(part.id).and_then(Document::macro_interface)
            .is_some_and(|interface| matches!(&interface.source, Source::Spice { defaults, .. } if declares_mode(defaults)))
    })
}

// Only the placed macro has an exposed property. A nested subcircuit may
// have its own private parameter of the same name.
fn mode_overrides(
    root: &Definition,
    switching: Option<bool>,
) -> Result<BTreeMap<String, f64>, String> {
    let mut overrides = BTreeMap::new();
    if let Some(enabled) = switching
        && declares_mode(&root.signature.defaults)
    {
        parameters::check_mode(&root.signature.defaults)?;
        if !root.cards.iter().any(|card| {
            card.text
                .split_whitespace()
                .any(|word| word.eq_ignore_ascii_case("{TR_Mode}"))
        }) {
            return Err("The macro declares TR_Mode without a supported scalar binding.".into());
        }
        overrides.insert("TR_MODE".to_owned(), f64::from(enabled));
    }
    Ok(overrides)
}

fn spice_model(interface: &Interface) -> Result<Body, String> {
    let Source::Spice {
        model,
        link,
        embedded,
        ..
    } = &interface.source
    else {
        return Err("Only a SPICE macro can have model parameters.".into());
    };
    let text = embedded
        .as_deref()
        .or_else(|| link.as_ref()?.snapshot.as_deref())
        .ok_or("Linked SPICE model is unresolved. Select its library in Properties or rebuild older links with the macro wizard.")?;
    let selected = select(text, model).map_err(|why| why.to_string())?;
    if !interface.matches_spice(&selected.root().signature) {
        return Err(format!(
            ".SUBCKT {model} differs from its saved declaration."
        ));
    }
    Ok(selected)
}

impl Expansion {
    fn placement(
        &mut self,
        document: &Document,
        part: &Part,
        nets: &[Net],
        numbers: &BTreeMap<u32, String>,
        bindings: &Bindings,
    ) -> Result<(), String> {
        let body = document.macro_body(part.id).ok_or("Missing macro body.")?;
        let interface = body
            .macro_interface()
            .ok_or("Missing macro terminal mapping.")?;
        interface.validate(body)?;
        if !interface.matches_pins(&part.pins) {
            return Err("The macro symbol no longer matches its saved pins.".into());
        }
        if nets
            .iter()
            .any(|net| net.is_a_bus && net.parts.contains(&part.id))
        {
            return Err("A macro terminal connects to a bus.".into());
        }
        let (visual, loose) = nodes_of(part, nets, numbers);
        if !loose.is_empty() {
            return Err(format!("Unconnected macro pins: {}.", loose.join(", ")));
        }
        let ordered = interface.in_terminal_order(&visual)?;
        if let Source::Block { ports, .. } | Source::Schematic { ports } = &interface.source {
            return self.block(body, ports, &ordered, bindings);
        }
        if interface.source.is_hdl() {
            return Err("Use Digital Timing Analysis for HDL macros.".into());
        }
        let selected = spice_model(interface)?;
        let mut overrides = parameters::placement(body.macro_parameters(), bindings)?;
        if self.path.is_empty() {
            // An explicit transient analysis choice wins for this run only.
            overrides.extend(mode_overrides(selected.root(), self.switching)?);
        }
        self.instantiate(
            &selected,
            selected.root(),
            ordered.into_iter().cloned().collect(),
            overrides,
            bindings,
        )
    }
}

/// Validate a replacement before editing the document, even when the
/// instance has not yet been wired. Only the external node numbers differ.
///
/// # Errors
/// Returns the first invalid binding, element or parameter.
pub fn validate_linked_model(body: &Body) -> Result<(), String> {
    standalone_model_cards(body).map(drop)
}

/// Flatten a standalone model with external nodes numbered from one
/// in declaration order. Use this for a model test before placement.
///
/// # Errors
/// Returns the first invalid binding, element or parameter.
pub fn standalone_model_cards(body: &Body) -> Result<Vec<String>, String> {
    let nodes = (1..=body.root().signature.terminals.len()).map(|n| n.to_string());
    compile(body, 0, nodes, &mut BTreeSet::new())
}

/// Validate a replacement library against the owning sheet's globals.
///
/// # Errors
/// Rejects invalid assignments, unsupported cards and unresolved references.
pub fn validate_linked_model_in(body: &Body, document: &Document) -> Result<(), String> {
    validate_instance(body, document, "")
}

/// Check a staged placement against its original SPICE declaration and
/// the owning sheet's globals, even if its pins have not yet been wired.
///
/// # Errors
/// Rejects missing or changed sources, invalid arguments and invalid cards.
pub fn validate_macro_parameters(document: &Document, body: &Document) -> Result<(), String> {
    let interface = body
        .macro_interface()
        .ok_or("Missing macro terminal mapping.")?;
    interface.validate(body)?;
    let selected = spice_model(interface)?;
    validate_instance(&selected, document, body.macro_parameters())
}

fn validate_instance(body: &Body, document: &Document, parameters: &str) -> Result<(), String> {
    let nodes = (1..=body.root().signature.terminals.len())
        .map(|n| n.to_string())
        .collect();
    let globals = super::bindings_for_case(document, None)?;
    let overrides = parameters::placement(parameters, &globals)?;
    Expansion::new(0).instantiate(body, body.root(), nodes, overrides, &globals)
}

fn compile(
    selected: &Body,
    instance: u32,
    ordered: impl Iterator<Item = String>,
    names: &mut BTreeSet<String>,
) -> Result<Vec<String>, String> {
    compile_with_overrides(
        selected,
        instance,
        ordered.collect(),
        BTreeMap::new(),
        names,
    )
}

pub(super) fn compile_with_overrides(
    selected: &Body,
    instance: u32,
    ordered: Vec<String>,
    overrides: BTreeMap<String, f64>,
    names: &mut BTreeSet<String>,
) -> Result<Vec<String>, String> {
    let mut expansion = Expansion::new(instance);
    expansion.instantiate(
        selected,
        selected.root(),
        ordered,
        overrides,
        &Bindings::default(),
    )?;
    expansion.finish(names)
}

// Limits apply across the entire call tree of one placement, including
// repeated visits to the same small definition in a high-fanout library.
struct Expansion {
    prefix: String,
    switching: Option<bool>,
    // A schematic block has no SPICE declaration line.
    path: Vec<Option<usize>>,
    instances: usize,
    bytes: usize,
    names: BTreeSet<String>,
    lines: Vec<String>,
}

fn brief(text: &str) -> &str {
    &text[..text.floor_char_boundary(128)]
}

impl Expansion {
    fn new(instance: u32) -> Self {
        Self {
            prefix: format!("XM{instance}_"),
            switching: None,
            path: Vec::new(),
            instances: 0,
            bytes: 16 * 1024 * 1024,
            names: BTreeSet::new(),
            lines: Vec::new(),
        }
    }

    fn finish(mut self, names: &mut BTreeSet<String>) -> Result<Vec<String>, String> {
        if let Some(id) = names.intersection(&self.names).next() {
            return Err(format!("Duplicate element {id}."));
        }
        names.append(&mut self.names);
        Ok(self.lines)
    }

    fn enter(&mut self, line: Option<usize>) -> Result<String, String> {
        if self.path.len() >= 32 || self.instances >= 8192 {
            return Err("SPICE expansion exceeds 32 levels or 8192 instances.".into());
        }
        let prefix = if self.path.is_empty() {
            self.prefix.clone()
        } else {
            format!("{}X{}_", self.prefix, self.instances)
        };
        self.instances += 1;
        self.path.push(line);
        Ok(prefix)
    }

    fn emit(&mut self, line: String) -> Result<(), String> {
        if self.lines.len() >= 65_536 {
            return Err("More than 65,536 expanded cards.".into());
        }
        self.charge(line.len())?;
        self.lines.push(line);
        Ok(())
    }

    fn charge(&mut self, bytes: usize) -> Result<(), String> {
        self.bytes = self
            .bytes
            .checked_sub(bytes)
            .ok_or("SPICE expansion exceeds 16 MiB.")?;
        Ok(())
    }

    fn instantiate(
        &mut self,
        library: &Body,
        definition: &Definition,
        nodes: Vec<String>,
        overrides: BTreeMap<String, f64>,
        globals: &Bindings,
    ) -> Result<(), String> {
        let model = brief(&definition.signature.name);
        if self.path.contains(&Some(definition.line)) {
            return Err(format!(
                "Recursive call to {model} at line {}.",
                definition.line
            ));
        }
        if definition
            .cards
            .iter()
            .all(|card| parameters::declaration(card).is_some())
        {
            return Err(format!("Empty .SUBCKT {model}."));
        }
        self.charge(definition.header_bytes)?;
        let prefix = self.enter(Some(definition.line))?;
        let mut scope = Scope::new(definition, prefix, nodes, overrides, globals)
            .map_err(|why| format!("{model} line {}: {}", definition.line, brief(&why)))?;
        // Resolve forward references before expanding any device. Only the
        // typed model importer can produce declarations in the flat deck.
        for card in definition.cards.iter().filter(|card| is_model(card)) {
            self.charge(card.text.len())?;
            let generated = format!("TIARA_{}D{}", scope.prefix, scope.diodes.len());
            let (key, line) = super::LocalModel::scoped_diode(&card.text, &generated)
                .map_err(|why| format!("{model} line {}: {}", card.line, brief(&why)))?;
            if !token(&key)
                || scope
                    .diodes
                    .insert(key.to_ascii_uppercase(), generated)
                    .is_some()
            {
                return Err(format!("Invalid or duplicate diode model {}.", brief(&key)));
            }
            self.emit(line)?;
        }
        let mut calls = BTreeSet::new();
        for card in definition.cards.iter().filter(|card| !is_model(card)) {
            self.charge(card.text.len())?;
            if parameters::declaration(card).is_some() {
                continue;
            }
            if card.text.starts_with(['X', 'x']) {
                self.child(library, definition, &mut scope, &mut calls, &card.text)
                    .map_err(|why| {
                        format!(
                            "{model} line {} {}: {why}",
                            card.line,
                            brief(card.text.split_whitespace().next().unwrap_or_default())
                        )
                    })?;
            } else {
                let line = scope
                    .element(card, &mut self.names)
                    .map_err(|why| format!("{model} line {}: {}", card.line, brief(&why)))?;
                self.emit(line)?;
            }
        }
        self.path.pop();
        Ok(())
    }

    fn child(
        &mut self,
        library: &Body,
        parent: &Definition,
        scope: &mut Scope<'_>,
        calls: &mut BTreeSet<String>,
        text: &str,
    ) -> Result<(), String> {
        let call = Call::parse(text)?;
        if !token(call.instance) || !calls.insert(call.instance.to_ascii_uppercase()) {
            return Err("Invalid or duplicate instance.".into());
        }
        let target = library
            .resolve(parent, call.model)
            .ok_or_else(|| format!("Unknown subcircuit {}.", brief(call.model)))?;
        let nodes = call
            .nodes
            .into_iter()
            .map(|name| scope.node(name))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|why| brief(&why).to_owned())?;
        let mut overrides = BTreeMap::new();
        for (key, value) in call.overrides {
            overrides.insert(
                key,
                parameters::scalar(value, &scope.parameters, Some(scope.globals))
                    .map_err(|why| brief(&why).to_owned())?,
            );
        }
        self.instantiate(library, target, nodes, overrides, scope.globals)
    }
}

fn token(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= 128
        && text
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'.' | b'+' | b'-'))
}

fn is_model(card: &Statement) -> bool {
    card.text
        .split_whitespace()
        .next()
        .is_some_and(|s| s.eq_ignore_ascii_case(".MODEL"))
}

struct Scope<'a> {
    globals: &'a Bindings,
    diodes: BTreeMap<String, String>,
    prefix: String,
    nodes: BTreeMap<String, String>,
    parameters: BTreeMap<String, f64>,
}

impl<'g> Scope<'g> {
    fn new(
        definition: &Definition,
        prefix: String,
        nodes: Vec<String>,
        overrides: BTreeMap<String, f64>,
        globals: &'g Bindings,
    ) -> Result<Self, String> {
        let signature = &definition.signature;
        let required = signature.terminals.len();
        let total = required + signature.optional_terminals.len();
        if !(required..=total).contains(&nodes.len()) {
            return Err(format!(
                "Expected {required} to {total} terminals, got {}.",
                nodes.len()
            ));
        }
        let mut scope = Self {
            globals,
            prefix,
            nodes: BTreeMap::from([("0".into(), "0".into())]),
            parameters: parameters::bind(definition, overrides, globals)?,
            diodes: BTreeMap::new(),
        };
        let mut supplied = nodes.into_iter();
        for terminal in &signature.terminals {
            scope.bind(terminal, supplied.next().ok_or("Missing terminal value.")?)?;
        }
        for (pin, default) in &signature.optional_terminals {
            let node = supplied
                .next()
                .or_else(|| scope.nodes.get(&default.to_ascii_uppercase()).cloned())
                .ok_or_else(|| format!("Unresolved optional terminal {pin}={default}."))?;
            scope.bind(pin, node)?;
        }
        Ok(scope)
    }

    fn bind(&mut self, pin: &str, node: String) -> Result<(), String> {
        if !token(pin) || self.nodes.insert(pin.to_ascii_uppercase(), node).is_some() {
            return Err(format!("Invalid SPICE terminal {pin}."));
        }
        Ok(())
    }

    fn node(&mut self, key: &str) -> Result<String, String> {
        if !token(key) {
            return Err(format!("Unsupported node {key}."));
        }
        let next = self.nodes.len();
        Ok(self
            .nodes
            .entry(key.to_ascii_uppercase())
            .or_insert_with(|| format!("{}N{next}", self.prefix))
            .clone())
    }

    fn value(&self, word: &str) -> Result<f64, String> {
        parameters::scalar(word, &self.parameters, None)
    }

    // A regulator may embed its injection source beside the two probes.
    // Preserve the DC bias and AC phase as separate source clauses.
    fn ac_source<'a>(
        &self,
        line: &str,
        bias: f64,
        mut fields: impl Iterator<Item = &'a str>,
    ) -> Result<String, String> {
        let invalid = || format!("Expected AC magnitude and optional phase on {line}.");
        let magnitude = self.value(fields.next().ok_or_else(invalid)?)?;
        let phase = fields
            .next()
            .map(|value| self.value(value))
            .transpose()?
            .unwrap_or(0.0);
        if fields.next().is_some() {
            return Err(invalid());
        }
        Ok(format!("{line} DC {bias:e} AC {magnitude:e} {phase:e}"))
    }

    fn element(
        &mut self,
        card: &Statement,
        names: &mut BTreeSet<String>,
    ) -> Result<String, String> {
        let mut words = card.text.split_whitespace();
        let name = words.next().unwrap_or_default();
        let kind = name.chars().next().unwrap_or_default().to_ascii_uppercase();
        if !token(name) || !matches!(kind, 'R' | 'C' | 'L' | 'I' | 'V' | 'G' | 'E' | 'B' | 'D') {
            return Err(format!("Unsupported SPICE card {name}."));
        }
        let id = format!("{kind}{}{name}", self.prefix);
        if !names.insert(id.to_ascii_uppercase()) {
            return Err(format!("Duplicate element {name}."));
        }
        let invalid = || format!("Unsupported or incomplete {name} card.");
        let a = words.next().ok_or_else(invalid)?;
        let b = words.next().ok_or_else(invalid)?;
        let from = self.node(a)?;
        let to = self.node(b)?;
        let mut line = format!("{id} {from} {to}");
        if kind == 'D' {
            let model = words.next().ok_or_else(invalid)?;
            if words.next().is_some() {
                return Err(invalid());
            }
            let diode = self
                .diodes
                .get(&model.to_ascii_uppercase())
                .ok_or_else(|| format!("Unknown local diode model {}.", brief(model)))?;
            return Ok(format!("{line} {diode}"));
        }
        if kind == 'B' {
            let expression = words.collect::<Vec<_>>().join(" ");
            let mut law = CurrentTable::parse(a, b, &expression)?;
            for factor in &mut law.factors {
                factor.positive = self.node(&factor.positive)?;
                factor.negative = self.node(&factor.negative)?;
            }
            return Ok(format!("{line} {}", law.expression(&from, &to)));
        }
        if matches!(kind, 'G' | 'E') {
            for _ in 0..2 {
                line.push(' ');
                line.push_str(&self.node(words.next().ok_or_else(invalid)?)?);
            }
        }
        let mut word = words.next().ok_or_else(invalid)?;
        if matches!(kind, 'V' | 'I') {
            if word.eq_ignore_ascii_case("AC") {
                return self.ac_source(&line, 0.0, words);
            }
            if word.eq_ignore_ascii_case("DC") {
                word = words.next().ok_or_else(invalid)?;
            }
        }
        let value = self.value(word)?;
        if matches!(kind, 'R' | 'C' | 'L') && value <= 0.0 {
            return Err(invalid());
        }
        if matches!(kind, 'V' | 'I') {
            return match words.next() {
                Some(ac) if ac.eq_ignore_ascii_case("AC") => self.ac_source(&line, value, words),
                Some(_) => Err(invalid()),
                // TIARA also uses bare schematic sources as AC drives.
                // A SPICE subcircuit bias must stay silent in AC analysis.
                None => Ok(format!("{line} DC {value:e} AC 0")),
            };
        }
        let line = format!("{line} {value:e}");
        if let Some(clause) = words.next() {
            let (key, preset) = clause.split_once('=').ok_or_else(invalid)?;
            if !matches!(kind, 'C' | 'L')
                || !key.eq_ignore_ascii_case("IC")
                || words.next().is_some()
            {
                return Err(invalid());
            }
            let initial = self.value(preset)?;
            return Ok(format!("{line} IC={initial:e}"));
        }
        Ok(line)
    }
}

#[cfg(test)]
#[path = "spice_netlist_macro_tests.rs"]
mod tests;
