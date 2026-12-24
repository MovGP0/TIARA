//! Conversion is a new electrical drawing. A source contact is always identified
//! by object offset and pin index, even when two visible names coincide.
use super::{Contact, Network, invalid, networks, terminal_name};
use std::collections::{BTreeMap, BTreeSet};
use std::io;
use tiara_format_pdsprj::{Component, Schematic};
use tiara_formats::numeric_format::parse_engineering_number;

/// One entry per source component followed by explicit terminals and generators.
pub struct Device<'a> {
    pub reference: &'a str,
    pub device: &'a str,
    pub value: &'a str,
    pub pins: Vec<Connection<'a>>,
    pub model: Result<&'static str, &'static str>,
}

pub struct Connection<'a> {
    pub name: &'a str,
    pub number: &'a str,
    pub net: Option<usize>,
}

/// Net indices refer to first wire appearances in the DSN stream.
pub struct Inspection<'a> {
    pub devices: Vec<Device<'a>>,
    pub nets: Vec<&'a str>,
    pub issues: Vec<&'static str>,
}

pub(super) fn nominal<'a>(kind: &str, text: &'a str) -> Option<&'a str> {
    let text = text.trim();
    let unit = match kind {
        "VS" => "V",
        "C" => "F",
        "L" => "H",
        _ => "Ohm",
    };
    let scalar = text.strip_suffix(unit).unwrap_or(text).trim_end();
    let value = parse_engineering_number(scalar).ok()?;
    (scalar.len() <= 16 && value.is_finite() && (kind == "VS" || value > 0.)).then_some(scalar)
}

fn model(part: &Component) -> Result<&'static str, &'static str> {
    let kind = match part.device.as_str() {
        "BATTERY" => "VS",
        "RES" => "R",
        "CAP" => "C",
        "INDUCTOR" => "L",
        _ => return Err("No verified native model"),
    };
    if !part.subcircuit.text.is_empty()
        || !part.properties.text.is_empty()
        || part.property_block.as_ref().is_some_and(|s| !s.is_empty())
    {
        return Err("Custom properties or subcircuit require review");
    }
    let [a, b] = part.pins.as_slice() else {
        return Err("Expected two pins");
    };
    if a.wire == 0 || b.wire == 0 {
        return Err("Unconnected pin");
    }
    match (kind, a.name.as_deref(), b.name.as_deref()) {
        ("VS", Some("+"), Some("-")) | ("VS", Some("-"), Some("+")) => (),
        ("VS", _, _) => return Err("Battery polarity is missing or ambiguous"),
        (_, Some("1"), Some("2")) | (_, Some("2"), Some("1")) => (),
        _ => return Err("Expected cached pins 1 and 2"),
    }
    nominal(kind, &part.value.text).ok_or("Unsupported or missing value")?;
    Ok(kind)
}

fn membership(rows: &[Network<'_>]) -> BTreeMap<Contact, usize> {
    rows.iter()
        .enumerate()
        .flat_map(|(i, row)| row.contacts.iter().map(move |&key| (key, i)))
        .collect()
}

fn check_size(source: &Schematic) -> io::Result<()> {
    if source.components.len() + source.terminals.len() + source.generators.len() > 4096
        || source
            .components
            .iter()
            .map(|p| p.pins.len())
            .sum::<usize>()
            > 32768
        || source.wires.len() + source.junctions.len() > 32768
    {
        return Err(invalid("Proteus project exceeds the inspection limits"));
    }
    Ok(())
}

/// Report exact pin membership and all unresolved devices before conversion.
///
/// # Errors
/// Invalid network labels, unsupported terminal types or excessive record counts.
pub fn inspect(source: &Schematic) -> io::Result<Inspection<'_>> {
    check_size(source)?;
    let rows = networks(source)?;
    let connections = membership(&rows);
    let mut names = BTreeSet::new();
    let mut devices = vec![];
    let mut issues = vec![];
    for part in &source.components {
        let reference = part.reference.text.as_str();
        let pins: Vec<_> = part
            .pins
            .iter()
            .enumerate()
            .map(|(i, pin)| Connection {
                name: pin.name.as_deref().unwrap_or_default(),
                number: pin.number.as_deref().unwrap_or_default(),
                net: connections.get(&(part.offset, i)).copied(),
            })
            .collect();
        let model = if reference.is_empty()
            || !reference
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_')
        {
            Err("Missing or unsupported reference")
        } else if !names.insert(reference.to_ascii_uppercase()) {
            Err("Repeated reference")
        } else if matches!(&pins[..],[a,b] if a.net.is_some() && a.net==b.net) {
            Err("Both pins share a net")
        } else {
            model(part)
        };
        devices.push(Device {
            reference,
            device: &part.device,
            value: &part.value.text,
            pins,
            model,
        });
    }
    let mut grounded = false;
    for terminal in &source.terminals {
        let reference = terminal_name(terminal)?;
        let net = connections.get(&(terminal.offset, 0)).copied();
        let model = if terminal.symbol == "$TERGROUND" && reference == "GND" && net.is_some() {
            grounded = true;
            Ok("GND")
        } else {
            Err("Only connected GND terminals can become native ground")
        };
        devices.push(Device {
            reference,
            device: &terminal.symbol,
            value: "",
            model,
            pins: vec![Connection {
                name: "port",
                number: "",
                net,
            }],
        });
    }
    for generator in &source.generators {
        devices.push(Device {
            reference: &generator.name,
            device: &generator.symbol,
            value: &generator.label.text,
            pins: vec![Connection {
                name: "port",
                number: "",
                net: connections.get(&(generator.offset, 0)).copied(),
            }],
            model: Err("Generator return path requires review"),
        });
    }
    if !grounded {
        issues.push("No explicit connected GND terminal");
    }
    if source.components.is_empty() {
        issues.push("No components to convert");
    }
    if devices.len() > 64 {
        issues.push("Native conversion supports up to 64 devices including terminals");
    }
    if rows.iter().any(|row| row.contacts.len() < 2) {
        issues.push("A net has fewer than two contacts");
    }
    Ok(Inspection {
        devices,
        nets: rows.iter().map(|r| r.name.unwrap_or_default()).collect(),
        issues,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tiara_format_pdsprj::{Label, Pin};
    #[test]
    fn models_need_evidence_for_both_pins_and_the_value() {
        let label = |text: &str| Label {
            text: text.into(),
            position: [0, 0],
            visible: true,
            font: String::new(),
            kind: String::new(),
        };
        let pin = |name: &str, wire| Pin {
            name: Some(name.into()),
            number: None,
            wire,
        };
        let mut part = Component {
            offset: 1,
            index: 0,
            reference: label("BAT1"),
            value: label("9V"),
            device: "BATTERY".into(),
            property_block: None,
            properties: label(""),
            subcircuit: label(""),
            position: [0, 0],
            angle_tenths: 0,
            pins: vec![pin("-", 10), pin("+", 20)],
        };
        assert_eq!(model(&part), Ok("VS"));
        part.pins[1].name = None;
        assert!(model(&part).is_err());
        part.pins = vec![pin("2", 10), pin("1", 20)];
        assert!(model(&part).is_err());
        for (device, kind, value, expected) in [
            ("CAP", "C", "1uF", "1u"),
            ("INDUCTOR", "L", "3mH", "3m"),
            ("RES", "R", "4.7kOhm", "4.7k"),
        ] {
            part.device = device.into();
            part.value = label(value);
            assert_eq!(model(&part), Ok(kind));
            assert_eq!(nominal(kind, value), Some(expected));
        }
        for bad in ["", "NaN", "inf", "0", "-1k", "{R}", "12V"] {
            assert!(nominal("R", bad).is_none());
        }
        part.property_block = Some("model=X".into());
        assert!(model(&part).is_err());
    }
}
