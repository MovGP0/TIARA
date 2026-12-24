//! Flatten one validated local SPICE definition per placement. The result
//! is shared by the draft netlist view, SPICE text export and solver inputs.
//! No path stored in an imported draft grants access to a model library.
use super::{BTreeMap, BTreeSet, Document, Net, Part, nodes_of};
use crate::macro_interface::Source;
use tiara_format_spice_library::body::{CurrentTable, Statement, select};

/// Flatten the visible SPICE instances with the solver's node numbers and
/// reference namespace. The caller handles the remaining stock components.
///
/// # Errors
/// A single invalid or unresolved instance refuses the entire expansion.
pub fn placed_macro_cards(document: &Document) -> Result<Vec<String>, String> {
    let nets = super::netlist::nets(document);
    let numbers = super::number_the_nodes(document, &nets);
    let mut names = super::draft_references(document);
    let mut cards = Vec::new();
    for part in document
        .parts()
        .iter()
        .filter(|p| !p.hidden && p.kind == "Macro")
    {
        cards.extend(
            expand(document, part, &nets, &numbers, &mut names)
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
    names: &mut BTreeSet<String>,
) -> Result<Vec<String>, String> {
    let body = document.macro_body(part.id).ok_or("Missing macro body.")?;
    let interface = body
        .macro_interface()
        .ok_or("Missing macro terminal mapping.")?;
    interface.validate(body)?;
    if !interface.matches_pins(&part.pins) {
        return Err("The macro symbol no longer matches its saved pins.".into());
    }
    let Source::Spice {
        model,
        link,
        embedded,
        ..
    } = &interface.source
    else {
        return Err("Hierarchical schematic macro simulation is unsupported.".into());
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
    compile(
        &selected,
        part.id.number(),
        ordered.into_iter().cloned(),
        names,
    )
}

/// Validate a replacement before editing the document, even when the
/// instance has not yet been wired. Only the external node numbers differ.
///
/// # Errors
/// Returns the first invalid binding, element or parameter.
pub fn validate_linked_model(body: &tiara_format_spice_library::body::Body) -> Result<(), String> {
    let nodes = (1..=body.root().signature.terminals.len()).map(|n| n.to_string());
    compile(body, 0, nodes, &mut BTreeSet::new()).map(drop)
}

fn compile(
    selected: &tiara_format_spice_library::body::Body,
    instance: u32,
    ordered: impl Iterator<Item = String>,
    names: &mut BTreeSet<String>,
) -> Result<Vec<String>, String> {
    let signature = &selected.root().signature;
    let model = &signature.name;
    let mut scope = Scope {
        prefix: format!("XM{instance}_"),
        nodes: BTreeMap::from([("0".into(), "0".into())]),
        parameters: parameters(&signature.defaults)?,
    };
    for (terminal, node) in signature.terminals.iter().zip(ordered) {
        scope.bind(terminal, node)?;
    }
    for (pin, default) in &signature.optional_terminals {
        let node = scope
            .nodes
            .get(&default.to_ascii_uppercase())
            .ok_or_else(|| format!("Unresolved optional terminal {pin}={default}."))?
            .clone();
        scope.bind(pin, node)?;
    }
    let mut lines = Vec::new();
    for card in &selected.root().cards {
        let line = scope
            .element(card, names)
            .map_err(|why| format!("{model} line {}: {why}", card.line))?;
        lines.push(line);
    }
    Ok(lines)
}

fn token(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= 128
        && text
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'.' | b'+' | b'-'))
}

fn number(text: &str) -> Result<f64, String> {
    // Embedded libraries use SPICE numeric literals, not the legacy editor's
    // special digit-infix notation. Render values as SI numbers on output.
    let numeric = text.trim_end_matches(|c: char| c.is_ascii_alphabetic());
    if numeric.parse::<f64>().is_err() {
        return Err(format!("Unsupported SPICE value {text}."));
    }
    crate::spice_commands::parse_number(text)
}

fn parameters(text: &str) -> Result<BTreeMap<String, f64>, String> {
    let mut values = BTreeMap::new();
    for pair in text.split_whitespace() {
        let (key, literal) = pair
            .split_once('=')
            .ok_or_else(|| format!("Expected a scalar parameter assignment, found {pair}."))?;
        if !token(key)
            || !key.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
            || values
                .insert(key.to_ascii_uppercase(), number(literal)?)
                .is_some()
        {
            return Err(format!("Invalid or repeated parameter {key}."));
        }
    }
    Ok(values)
}

struct Scope {
    prefix: String,
    nodes: BTreeMap<String, String>,
    parameters: BTreeMap<String, f64>,
}

impl Scope {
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
        if let Some(key) = word.strip_prefix('{').and_then(|s| s.strip_suffix('}')) {
            return self
                .parameters
                .get(&key.to_ascii_uppercase())
                .copied()
                .ok_or_else(|| format!("Unknown scalar parameter {word}."));
        }
        number(word)
    }

    fn element(
        &mut self,
        card: &Statement,
        names: &mut BTreeSet<String>,
    ) -> Result<String, String> {
        let mut words = card.text.split_whitespace();
        let name = words.next().unwrap_or_default();
        let kind = name.chars().next().unwrap_or_default().to_ascii_uppercase();
        if !token(name) || !matches!(kind, 'R' | 'C' | 'L' | 'I' | 'V' | 'G' | 'B') {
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
        if kind == 'B' {
            let expression = words.collect::<Vec<_>>().join(" ");
            let law = CurrentTable::parse(a, b, &expression)?;
            return Ok(format!("{line} {}", law.expression(&from, &to)));
        }
        if kind == 'G' {
            for _ in 0..2 {
                line.push(' ');
                line.push_str(&self.node(words.next().ok_or_else(invalid)?)?);
            }
        }
        let mut word = words.next().ok_or_else(invalid)?;
        if matches!(kind, 'V' | 'I') && word.eq_ignore_ascii_case("DC") {
            word = words.next().ok_or_else(invalid)?;
        }
        let value = self.value(word)?;
        if words.next().is_some() || (matches!(kind, 'R' | 'C' | 'L') && value <= 0.0) {
            return Err(invalid());
        }
        Ok(format!("{line} {value:e}"))
    }
}
