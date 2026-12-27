//! TLD lists model identities and terminal names. Physical pads and drawing
//! coordinates come from the referenced DDB symbol, never the model order.
use std::collections::{BTreeMap, BTreeSet};

use tiara_circuit::symbol_library::DEFAULT_LIBRARY;
use tiara_format_tld::{Entry, File, Kind, Row, Symbol};
use tiara_parts::{Component, Field};

#[cfg(test)]
mod tests;

type Resolve<'a> = dyn FnMut(&str, &str) -> Result<Option<Component>, String> + 'a;

fn parse(bytes: &[u8]) -> Result<(String, Vec<Row>), String> {
    if bytes.len() > 16 * 1024 * 1024 {
        return Err("TINA catalogue exceeds 16 MiB.".into());
    }
    // The strict parser owns every row and pin. Bound allocation counts before
    // building them, then use the codec's strict encoding and declaration checks.
    let mut budget = 1_000_000_usize;
    for (index, line) in tiara_format_tld::decode_lossy(bytes).lines().enumerate() {
        if index > 100_000 || line.len() > 65_536 {
            return Err("TINA catalogue exceeds 100,000 rows or 64 KiB per line.".into());
        }
        budget = budget
            .checked_sub(line.split_whitespace().count())
            .ok_or("TINA catalogue exceeds one million words.")?;
    }
    let file = File::parse(bytes).map_err(|why| why.to_string())?;
    if file.maker.len() > 1024 {
        return Err("TINA manufacturer name exceeds 1 KiB.".into());
    }
    // Release the codec's full original text before resolving symbol bodies.
    Ok((file.maker, file.rows))
}

pub(super) fn visit(
    bytes: &[u8],
    resolve: &mut Resolve<'_>,
    emit: &mut dyn FnMut(Component) -> Result<(), String>,
) -> Result<(), String> {
    let (maker, rows) = parse(bytes)?;
    let mut seen = BTreeSet::new();
    for (index, row) in rows.into_iter().enumerate() {
        let Row::Part(entry) = row else { continue };
        let line = index + 2;
        if entry.pins.len() > 4096 {
            return Err(format!(
                "TINA catalogue line {line} exceeds 4,096 terminals."
            ));
        }
        let (reference, mut part) = drawing(&entry.symbol, resolve)?;
        // A TLD name is one token, so a suffix containing whitespace can
        // never shadow a literal catalogue name. Preserve the model verbatim.
        if seen.insert(entry.name.to_ascii_lowercase()) {
            part.name.clone_from(&entry.name);
        } else {
            part.name = format!("{} [line {line}]", entry.name);
        }
        properties(&mut part, &entry, &maker, &reference, line);
        emit(part)?;
    }
    if seen.is_empty() {
        return Err("No readable TINA catalogue devices found.".into());
    }
    Ok(())
}

fn unavailable(reason: &str) -> Component {
    Component {
        name: String::new(),
        fields: vec![Field {
            name: "TINA.Unavailable".into(),
            value: reason.into(),
        }],
        pins: Vec::new(),
        artwork: tiara_parts::drawing::Artwork::default(),
        body_styles: Vec::new(),
        power: None,
        bonds: Vec::new(),
        package_bonds: Vec::new(),
        simulation: None,
        include_in_bom: true,
        on_board: false,
        exclude_from_sim: false,
    }
}

fn drawing(symbol: &Symbol, resolve: &mut Resolve<'_>) -> Result<(String, Component), String> {
    // Match tiara_circuit::symbol_library even for numeric and drawn symbols.
    let drawn;
    let (library, device, reference) = match symbol {
        Symbol::Stored { library, device } => {
            let stem = library
                .rsplit_once('.')
                .filter(|(_, suffix)| suffix.eq_ignore_ascii_case("ddb"))
                .map_or(library.as_str(), |(stem, _)| stem);
            (stem, device.as_str(), format!("{library}:{device}"))
        }
        Symbol::Number(code) => (DEFAULT_LIBRARY, code.as_str(), code.clone()),
        Symbol::Drawn(shape) => {
            drawn = format!("<{}>", shape.trim_matches(['<', '>']));
            ("TinaICs", drawn.as_str(), drawn.clone())
        }
        Symbol::Unresolved(message) => {
            return Ok((
                message.clone(),
                unavailable("TINA reports an unresolved symbol pinout."),
            ));
        }
    };
    let Some(mut part) = resolve(library, device)? else {
        let reason =
            format!("Import {library}.ddb with symbol {device}, then reimport the catalogue.");
        return Ok((reference, unavailable(&reason)));
    };
    if part.pins.is_empty() {
        part.body_styles.clear();
        set(
            &mut part,
            "TINA.Unavailable",
            "The referenced DDB symbol has no terminals.",
        );
    }
    Ok((reference, part))
}

fn set(part: &mut Component, key: &str, value: &str) {
    if let Some(field) = part.fields.iter_mut().find(|f| f.name == key) {
        value.clone_into(&mut field.value);
    } else {
        part.fields.push(Field {
            name: key.into(),
            value: value.into(),
        });
    }
}

fn properties(part: &mut Component, entry: &Entry, maker: &str, reference: &str, line: usize) {
    set(part, "Manufacturer", maker);
    set(part, "Value", &entry.name);
    set(part, "TINA.Kind", entry.kind.word());
    set(part, "TINA.Model", &entry.name);
    set(part, "TINA.Category", &entry.category);
    set(part, "TINA.Symbol", reference);
    set(part, "TINA.Line", &line.to_string());
    if !entry.pins.is_empty() {
        set(part, "TINA.Pins", &entry.pins.join(" "));
    }
    if !entry.suffix.trim().is_empty() {
        set(part, "TINA.Suffix", entry.suffix.trim());
    }
    if let Some(comment) = &entry.comment {
        set(part, "TINA.Comment", comment.trim());
    }
    if matches!(entry.kind, Kind::Model | Kind::Subcircuit) {
        set(part, "Sim.Name", &entry.name);
    }
    if entry.kind == Kind::Subcircuit {
        set(part, "Sim.Device", "SUBCKT");
        if let Some(map) = assignments(part, &entry.pins) {
            set(part, "Sim.Pins", &map);
        } else if !part.pins.is_empty() {
            set(
                part,
                "TINA.PinMapping",
                "Model terminals do not uniquely match the DDB pin names.",
            );
        }
    }
    part.simulation = tiara_format_kicad_symbol::simulation(part);
}

fn assignments(part: &Component, names: &[String]) -> Option<String> {
    if names.is_empty() || names.len() != part.pins.len() {
        return None;
    }
    let mut physical = BTreeMap::new();
    let mut numbers = BTreeSet::new();
    for pin in &part.pins {
        if !numbers.insert(pin.number.as_str())
            || physical
                .insert(pin.name.to_ascii_lowercase(), pin.number.as_str())
                .is_some()
        {
            return None;
        }
    }
    let mut pairs = Vec::with_capacity(names.len());
    for name in names {
        let number = physical.remove(&name.to_ascii_lowercase())?;
        if name.contains('=')
            || number.is_empty()
            || number.contains('=')
            || number.contains(char::is_whitespace)
        {
            return None;
        }
        pairs.push(format!("{number}={name}"));
    }
    Some(pairs.join(" "))
}
