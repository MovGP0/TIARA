//! Text PCB interchange for single-token, numeric physical pad identifiers.
//! Keep physical identities intact. Truncating a reference or dropping a pad
//! could connect different nets when a layout tool reads the file.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::{self, Write};
use tiara_circuit::pcb::Board;

#[cfg(test)]
mod tests;

type Output = (Vec<u8>, Option<Vec<u8>>);
type Connections<'a> = BTreeMap<(&'a str, &'a str), Option<&'a str>>;

/// The mode numbers belong to the netlist writer, independent of menu order.
/// REDAC splits connectivity (.NET) and the component list (.CMP). No mode
/// attempts to synthesize schematic back-annotation (.HID) from physical pads.
pub(super) fn encode(board: &Board, mode: u8) -> Result<Output, String> {
    if !(1..=7).contains(&mode) {
        return Err(format!("Unsupported legacy PCB netlist mode {mode}."));
    }
    let connections = validate(board, mode)?;
    let mut net = File::default();
    let mut cmp = File::default();
    match mode {
        1 => orcad(board, &connections, &mut net),
        3 => redac(board, &mut net, &mut cmp),
        4 => pcad(board, &connections, &mut net),
        _ => brackets(board, mode == 5, &mut net),
    }
    .map_err(|_| "The PCB netlist exceeds the legacy export size limit.")?;
    Ok((net.0, (mode == 3).then_some(cmp.0)))
}

// Limit each output independently, including repeated identifiers on large nets.
#[derive(Default)]
struct File(Vec<u8>);

impl Write for File {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        if self.0.len().saturating_add(text.len()) > 64 * 1024 * 1024 {
            return Err(fmt::Error);
        }
        self.0.extend_from_slice(text.as_bytes());
        Ok(())
    }
}

fn identifier(text: &str) -> bool {
    !text.is_empty()
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_+.-/:$#%".contains(&b))
}

fn validate(board: &Board, mode: u8) -> Result<Connections<'_>, String> {
    if board.parts.is_empty() {
        return Err("The PCB netlist requires at least one physical component.".into());
    }
    let mut references = BTreeSet::new();
    let mut connections = BTreeMap::new();
    for part in &board.parts {
        let reference = part.reference.as_str();
        if !identifier(reference)
            || (mode == 3 && reference.starts_with('.'))
            || (mode == 5 && reference.contains('-'))
        {
            return Err(format!(
                "Unsupported component reference {reference:?} for this PCB format."
            ));
        }
        if mode == 3 && reference.len() > 10 {
            return Err(format!(
                "REDAC requires a reference of at most 10 characters for {reference}."
            ));
        }
        if !references.insert(reference.to_ascii_uppercase()) {
            return Err(format!("Duplicate PCB reference {reference}."));
        }
        if !identifier(&part.footprint) {
            return Err(format!(
                "{reference} needs a single ASCII footprint name without format delimiters."
            ));
        }
        if !part
            .value
            .bytes()
            .all(|b| b == b' ' || b.is_ascii_graphic())
            || part.value.contains(['[', ']', '(', ')', '{', '}'])
            || (mode == 1 && (part.value.is_empty() || part.value.contains(' ')))
        {
            return Err(format!(
                "{reference} has an unsupported value for this PCB format."
            ));
        }
        if part.pads.is_empty() {
            return Err(format!("{reference} has no physical pads."));
        }
        for number in &part.pads {
            if number.starts_with('0')
                || !number.bytes().all(|b| b.is_ascii_digit())
                || number.parse::<i32>().is_err()
            {
                return Err(format!(
                    "{reference} pad {number:?} needs a positive decimal PCB pad number without leading zeros."
                ));
            }
            if connections
                .insert((reference, number.as_str()), None)
                .is_some()
            {
                return Err(format!("{reference} repeats physical pad {number}."));
            }
        }
    }
    let mut names = BTreeSet::new();
    for net in &board.nets {
        if !identifier(&net.name) || net.pads.is_empty() {
            return Err(format!("Invalid or empty PCB net {:?}.", net.name));
        }
        if !names.insert(net.name.to_ascii_uppercase()) {
            return Err(format!("Duplicate PCB net name {}.", net.name));
        }
        for pad in &net.pads {
            let key = (pad.reference.as_str(), pad.number.as_str());
            let Some(slot) = connections.get_mut(&key) else {
                return Err(format!(
                    "Net {} refers to unknown pad {}.{}.",
                    net.name, pad.reference, pad.number
                ));
            };
            if slot.replace(net.name.as_str()).is_some() {
                return Err(format!(
                    "{}.{} occurs more than once in PCB connections.",
                    pad.reference, pad.number
                ));
            }
        }
    }
    Ok(connections)
}

// Tango, EDS and TINA use commas. Protel separates component and pad with a dash.
// Three unused component fields follow the value in all four variants.
fn brackets(board: &Board, protel: bool, file: &mut File) -> fmt::Result {
    let separator = if protel { '-' } else { ',' };
    for part in &board.parts {
        write!(file, "[\r\n{}\r\n{}\r\n", part.reference, part.footprint)?;
        if protel {
            file.write_str(&part.value)?;
        } else {
            for segment in part.value.split(' ') {
                file.write_str(segment)?;
            }
        }
        file.write_str("\r\n\r\n\r\n\r\n]\r\n")?;
    }
    for net in &board.nets {
        write!(file, "(\r\n{}\r\n", net.name)?;
        for pad in &net.pads {
            write!(file, "{}{separator}{}\r\n", pad.reference, pad.number)?;
        }
        file.write_str(")\r\n")?;
    }
    file.write_str("\r\n")
}

// REDAC's eight-pair lines overlap by one contact. Without the repeated
// eighth contact the next line describes a separate electrical net.
fn redac(board: &Board, net: &mut File, cmp: &mut File) -> fmt::Result {
    const HEADER: &str = ".PCB\r\n.REM CREATED BY TIARA\r\n";
    write!(cmp, "{HEADER}.REF\r\n\r\n")?;
    for part in &board.parts {
        write!(
            cmp,
            ".REM {}\r\n{:<10}{}\r\n",
            part.value, part.reference, part.footprint
        )?;
    }
    cmp.write_str(".EOD\r\n\r\n")?;
    write!(net, "{HEADER}.CON\r\n.COD 2\r\n\r\n")?;
    for group in &board.nets {
        write!(net, "\r\n.REM {}\r\n", group.name)?;
        let mut count = 0;
        for (i, pad) in group.pads.iter().enumerate() {
            if count == 8 {
                let prior = &group.pads[i - 1];
                write!(net, "\r\n{} {} ", prior.reference, prior.number)?;
                count = 1;
            }
            write!(net, "{} {} ", pad.reference, pad.number)?;
            count += 1;
        }
    }
    net.write_str("\r\n.EOD\r\n")
}

// The OrCAD/PCB II instance stamp is a stable eight-digit identifier.
// Leave the human-readable creation time empty for reproducible exports.
fn orcad(board: &Board, connections: &Connections<'_>, file: &mut File) -> fmt::Result {
    file.write_str(
        "( { OrCAD/PCB II NetList Format\r\n  Revised:\r\n  Revision:\r\n  Time Stamp - }\r\n",
    )?;
    let mut stamp = 12_345_678;
    for part in &board.parts {
        stamp += 10;
        write!(
            file,
            " ( {stamp} {} {} {}\r\n",
            part.footprint, part.reference, part.value
        )?;
        for number in &part.pads {
            if let Some(name) = connections[&(part.reference.as_str(), number.as_str())] {
                write!(file, "  ( {number} {name} )\r\n")?;
            }
        }
        file.write_str(" )\r\n")?;
    }
    file.write_str(")\r\n")
}

// P-CAD with the binary LAYS.PCB environment (OrCAD/SDT III, 6-54).
// Only connected contacts belong in the CN list. Full net names prevent
// collisions between signals sharing the same five-character suffix.
fn pcad(board: &Board, connections: &Connections<'_>, file: &mut File) -> fmt::Result {
    file.write_str(
        "{COMPONENT TIARA.PCB\r\n {ENVIRONMENT LAYS.PCB}\r\n {DETAIL\r\n  {SUBCOMP\r\n",
    )?;
    for part in &board.parts {
        write!(
            file,
            "   {{I {}.PRT {}\r\n    {{CN\r\n",
            part.footprint, part.reference
        )?;
        for number in &part.pads {
            if let Some(name) = connections[&(part.reference.as_str(), number.as_str())] {
                write!(file, "{number:>5} {name}\r\n")?;
            }
        }
        file.write_str("    }\r\n   }\r\n")?;
    }
    file.write_str("  }\r\n }\r\n}\r\n")
}
