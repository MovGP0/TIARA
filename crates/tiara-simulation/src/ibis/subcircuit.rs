//! Generate a standalone analog load for an IBIS input. The circuit uses
//! ngspice behavioral current sources. Its specified operating range ends
//! at the outermost measured points of each clamp.
use std::io;
use tiara_format_spice::{Deck, Spice};
use tiara_formats::ibis::{IvTable, Parasitics, Receiver, SelectedPin};

/// Form a SPICE library entry. SIG is the package pin and LO is the return.
///
/// Connect HI when present. Bias the rails at the selected references.
/// No strings from an input library become executable SPICE text.
///
/// # Errors
/// Rejects invalid subcircuit identifiers or invalid deck structure.
pub fn receiver_deck(rx: &Receiver<'_>, name: &str) -> io::Result<Deck> {
    validate_name(name)?;
    let power = !rx.power().is_empty();
    let extra = if power { " HI" } else { "" };
    let mut lines = vec![format!(".SUBCKT {name} SIG LO{extra}")];
    let die = package(&mut lines, rx.parasitics(), rx.die_capacitance);
    if !rx.ground().is_empty() {
        lines.push(format!("Bgnd {die} LO I=pwl(v({die},LO)"));
        append_table(&mut lines, &rx.selected, IvTable::GroundClamp);
    }
    if power {
        lines.push(format!("Bpwr {die} HI I=pwl(v(HI,{die})"));
        append_table(&mut lines, &rx.selected, IvTable::PowerClamp);
    }
    let deck = Deck::assemble(
        Spice,
        "* TIARA IBIS input receiver",
        lines.iter().map(String::as_str),
        &[],
        false,
        Some(".ENDS"),
    );
    deck.validate()?;
    Ok(deck)
}

pub(super) fn validate_name(name: &str) -> io::Result<()> {
    if name.len() > 64
        || !name.as_bytes().first().is_some_and(u8::is_ascii_alphabetic)
        || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Invalid IBIS subcircuit name.",
        ));
    }
    Ok(())
}

pub(super) fn package(
    lines: &mut Vec<String>,
    pkg: Parasitics,
    die_capacitance: f64,
) -> &'static str {
    // Lump the pin capacitance on the board side of the series R and L.
    // Zero-valued series elements collapse into a node, never a zero resistor.
    if pkg.capacitance > 0.0 {
        lines.push(format!("Cpin SIG LO {:e}", pkg.capacitance));
    }
    let after_resistor = if pkg.resistance > 0.0 {
        lines.push(format!("Rpin SIG NR {:e}", pkg.resistance));
        "NR"
    } else {
        "SIG"
    };
    let die = if pkg.inductance > 0.0 {
        lines.push(format!("Lpin {after_resistor} NL {:e}", pkg.inductance));
        "NL"
    } else {
        after_resistor
    };
    if die_capacitance > 0.0 {
        lines.push(format!("Cdie {die} LO {die_capacitance:e}"));
    }
    die
}

pub(super) fn append_table(lines: &mut Vec<String>, selected: &SelectedPin<'_>, kind: IvTable) {
    // The source tables are already in rail-relative order. Both currents
    // are positive from the die into their respective reference rails.
    let points = selected.model.table(kind);
    for (i, p) in points.iter().enumerate() {
        let end = if i + 1 == points.len() { ")" } else { "" };
        let current = selected.corner.value(p.current);
        lines.push(format!("+ , {:e}, {current:e}{end}", p.voltage));
    }
}
