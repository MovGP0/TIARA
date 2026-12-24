//! Conversion is a new electrical drawing. A source contact is always identified
//! by object offset and pin index, even when two visible names coincide.
use super::{Contact, Network, invalid, networks, terminal_name};
use std::collections::{BTreeMap, BTreeSet};
use std::io;
use tiara_format_pdsprj::{Component, Schematic};
use tiara_formats::numeric_format::parse_engineering_number;

/// One entry per source component followed by explicit terminals and generators.
#[derive(Clone)]
pub struct Device<'a> {
    pub reference: &'a str,
    pub device: &'a str,
    pub value: &'a str,
    pub pins: Vec<Connection<'a>>,
    pub model: Result<&'static str, &'static str>,
}

#[derive(Clone)]
pub struct Connection<'a> {
    pub name: &'a str,
    pub number: &'a str,
    pub net: Option<usize>,
}

/// Net indices refer to first wire appearances in the DSN stream.
pub struct Inspection<'a> {
    pub devices: Vec<Device<'a>>,
    pub requirements: Vec<super::ModelGroup<'a>>,
    pub gates: Vec<super::GatePreview>,
    pub dc: Vec<super::DcContact<'a>>,
    pub meters: BTreeMap<usize, super::Meter<'a>>,
    pub wipers: BTreeMap<usize, super::Wiper<'a>>,
    pub drawing: Option<super::LogicDrawing<'a>>,
    pub nets: Vec<&'a str>,
    pub issues: Vec<&'static str>,
}

pub(super) fn nominal<'a>(kind: &str, text: &'a str) -> Option<&'a str> {
    let text = text.trim();
    let unit = match kind {
        "VS" => "V",
        "IS" => "A",
        "C" => "F",
        "L" => "H",
        _ => "Ohm",
    };
    let scalar = text.strip_suffix(unit).unwrap_or(text).trim_end();
    let value = parse_engineering_number(scalar).ok()?;
    (scalar.len() <= 16 && value.is_finite() && (matches!(kind, "VS" | "IS") || value > 0.))
        .then_some(scalar)
}

fn model(part: &Component) -> Result<&'static str, &'static str> {
    if part.device == "$IDC VOLTMETER" {
        return super::voltmeter::model(part);
    }
    if part.linear_pot().is_some() {
        return Ok("POT_LIN");
    }
    let standard = match part.device.as_str() {
        "BATTERY" => Some("VS"),
        "RES" => Some("R"),
        "CAP" => Some("C"),
        "INDUCTOR" => Some("L"),
        _ => None,
    };
    let kind = if let Some(fields) = part.primitive() {
        let passive = match (fields.primitive, fields.prim_type) {
            ("ANALOG", Some("RESISTOR")) => "R",
            ("ANALOGUE,CAPACITOR", None) => "C",
            _ => return Err("Unsupported primitive declaration"),
        };
        if standard.is_some_and(|kind| kind != passive) {
            return Err("Device conflicts with primitive declaration");
        }
        passive
    } else {
        if !part.subcircuit.text.is_empty()
            || !part.properties.text.is_empty()
            || part.property_block.as_ref().is_some_and(|s| !s.is_empty())
        {
            return Err("Custom properties or subcircuit require review");
        }
        standard.ok_or("No verified native model")?
    };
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

fn components<'a>(
    source: &'a Schematic,
    connections: &BTreeMap<Contact, usize>,
) -> Vec<Device<'a>> {
    let mut names = BTreeSet::new();
    let mut devices = vec![];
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
        let anonymous = reference.is_empty() && part.device == "$IDC VOLTMETER";
        let model = if (reference.is_empty() && !anonymous)
            || !reference
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_')
        {
            Err("Missing or unsupported reference")
        } else if !anonymous && !names.insert(reference.to_ascii_uppercase()) {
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
    devices
}

/// Report exact pin membership and all unresolved devices before conversion.
///
/// # Errors
/// Invalid network labels, unsupported terminal types or excessive record counts.
pub fn inspect(source: &Schematic) -> io::Result<Inspection<'_>> {
    check_size(source)?;
    let rows = networks(source)?;
    let connections = membership(&rows);
    let mut devices = components(source, &connections);
    let requirements = super::requirements::review(source, &mut devices);
    let mut issues = vec![];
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
    let dc = super::generators::review(source, &connections, &mut devices);
    let gates = super::logic::preview(source, &rows, &connections).unwrap_or_default();
    if gates.is_empty() && !grounded {
        issues.push("No explicit connected GND terminal");
    }
    if source.components.is_empty() {
        issues.push("No components to convert");
    }
    let meters = super::voltmeter::plan(source, &devices);
    let wipers = super::wiper::review(source, &mut devices, &meters);
    let additional = wipers
        .values()
        .filter(|w| w.arms.iter().all(Option::is_some))
        .count()
        + meters.values().filter(|m| m.shunt.is_some()).count();
    if devices.len() + additional > 64 {
        issues.push("Native conversion supports up to 64 devices including terminals");
    }
    if rows.iter().any(|row| row.contacts.len() < 2) {
        issues.push("A net has fewer than two contacts");
    }
    let mut report = Inspection {
        requirements,
        drawing: issues
            .is_empty()
            .then(|| super::combinational::project(source, &devices, &rows))
            .flatten(),
        gates,
        meters,
        wipers,
        dc,
        devices,
        nets: rows.iter().map(|r| r.name.unwrap_or_default()).collect(),
        issues,
    };
    if !report.gates.is_empty() {
        super::digital::resolve(&mut report);
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tiara_format_pdsprj::{Label, Pin};
    fn label(text: &str) -> Label {
        Label {
            text: text.into(),
            position: [0, 0],
            visible: true,
            font: String::new(),
            kind: String::new(),
        }
    }
    fn pin(name: &str, wire: u32) -> Pin {
        Pin {
            name: Some(name.into()),
            number: Some(name.into()),
            wire,
        }
    }
    fn part(device: &str, value: &str, block: &str, [a, b]: [&str; 2]) -> Component {
        Component {
            offset: 1,
            index: 0,
            reference: label("X1"),
            value: label(value),
            device: device.into(),
            property_block: Some(block.into()),
            properties: label(""),
            subcircuit: label(device),
            position: [0, 0],
            angle_tenths: 0,
            pins: vec![pin(a, 10), pin(b, 20)],
        }
    }

    #[test]
    fn library_parts_map_only_from_an_exact_primitive_block() {
        const RES: &str = "{PRIMITIVE=ANALOG}\n{PRIMTYPE=RESISTOR}\n\n{PACKAGE=RES40}\n";
        let res = || part("MINRES10K", "10k", RES, ["1", "2"]);
        assert_eq!(model(&res()), Ok("R"));
        assert_eq!(res().primitive().map(|p| p.package), Some("RES40"));
        let cap = "{PRIMITIVE=ANALOGUE,CAPACITOR}\n{PACKAGE=0402_CAP}\n";
        assert_eq!(
            model(&part("AVX0402X7R10N", "10nF", cap, ["2", "1"])),
            Ok("C")
        );
        for extra in [
            "{PACKAGE\n",
            "PACKAGE=RES40\n",
            "{PACKAGE=RES40}\n",
            "{MODEL=R1}\n",
            "{MODFILE=r.mdf}\n",
            "{PRIMTYPE=CAPACITOR}\n",
            "{PRIMITIVE=ANALOGUE,CAPACITOR}\n",
        ] {
            let mut p = res();
            p.property_block = Some(format!("{RES}{extra}"));
            assert!(model(&p).is_err(), "{extra:?}");
        }
        let mut p = res();
        p.properties = label("{PACKAGE=RES40}");
        assert!(model(&p).is_err());
        let mut p = res();
        p.subcircuit = label("MINRES1K");
        assert!(model(&p).is_err());
        assert!(model(&part("CAP", "10k", RES, ["1", "2"])).is_err());
    }

    #[test]
    fn models_need_evidence_for_both_pins_and_the_value() {
        let mut part = part("BATTERY", "9V", "", ["-", "+"]);
        part.subcircuit = label("");
        part.property_block = None;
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
