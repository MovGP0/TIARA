//! Expose internal storage to the transient adapter before it computes
//! capacitor voltages and inductor currents for the initial sample.
use super::{BTreeSet, Call, Expansion, number, select, token};
use crate::spice_netlist::Netlist;

/// Flatten embedded X instances under the same bounded grammar as schematic
/// macro placements. Returns `None` if no declarations need expansion.
///
/// # Errors
/// Names unresolved instances and unsupported library cards. External files
/// are never opened from these netlist strings.
pub fn expand_transient_subcircuits(deck: &Netlist) -> Result<Option<Netlist>, String> {
    let head = |line: &String| {
        line.split_whitespace()
            .next()
            .unwrap_or_default()
            .to_ascii_uppercase()
    };
    if !deck.lines.iter().any(|line| head(line) == ".SUBCKT") {
        return Ok(None);
    }
    let mut depth = 0_usize;
    let mut library = String::new();
    let mut top = Vec::new();
    let mut names = BTreeSet::new();
    for line in &deck.lines {
        let name = head(line);
        if matches!(name.as_str(), ".INC" | ".INCLUDE" | ".LIB") {
            return Err(format!(
                "{name}: include the verified model text in the transient deck."
            ));
        }
        if name == ".SUBCKT" {
            depth += 1;
        }
        if depth > 0 {
            library.push_str(line);
            library.push('\n');
        } else {
            if line.to_ascii_uppercase().contains("XTIARA_START_") {
                return Err(format!("{name}: reserved transient instance namespace."));
            }
            if !name.starts_with(['.', '*', ';', '+'])
                && !name.is_empty()
                && !names.insert(name.clone())
            {
                return Err(format!("{name}: duplicate transient device."));
            }
            top.push(line);
        }
        if name == ".ENDS" {
            depth = depth
                .checked_sub(1)
                .ok_or("Unexpected .ENDS in transient deck.")?;
        }
    }
    if depth != 0 {
        return Err("Missing .ENDS in transient deck.".into());
    }
    // Resolve each top-level X against the same global scope. Nested X cards
    // are resolved relative to their enclosing declarations by Expansion.
    let first = library
        .split_whitespace()
        .nth(1)
        .ok_or("Missing .SUBCKT name.")?;
    let definitions = select(&library, first).map_err(|why| why.to_string())?;
    let mut expansion = Expansion::new(0);
    for (index, line) in top.into_iter().enumerate() {
        let name = head(line);
        if !name.starts_with('X') {
            expansion.emit(line.clone())?;
            continue;
        }
        let text = line.split_once(';').map_or(line.as_str(), |(text, _)| text);
        let call = Call::parse(text).map_err(|why| format!("{name}: {why}"))?;
        if !token(call.instance) || !call.nodes.iter().all(|node| token(node)) {
            return Err(format!("{name}: unsupported instance name or terminal."));
        }
        let definition = definitions
            .global(call.model)
            .ok_or_else(|| format!("{name}: unresolved transient model {}.", call.model))?;
        let overrides = call
            .overrides
            .into_iter()
            .map(|(key, value)| number(value).map(|value| (key, value)))
            .collect::<Result<_, _>>()
            .map_err(|why| format!("{name}: {why}"))?;
        expansion.prefix = format!("XTIARA_START_{index}_");
        expansion
            .instantiate(
                &definitions,
                definition,
                call.nodes.into_iter().map(str::to_owned).collect(),
                overrides,
                &super::Bindings::default(),
            )
            .map_err(|why| format!("{name}: {why}"))?;
    }
    Ok(Some(Netlist {
        lines: expansion.finish(&mut names)?,
        ..deck.clone()
    }))
}
