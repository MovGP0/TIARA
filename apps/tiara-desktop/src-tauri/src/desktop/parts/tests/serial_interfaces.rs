//! Exercise native `KiCad` pin roles, polarity, contact geometry and both wired views.
use super::{Asset, Fixture, Item, files, wiring::probe_unit};
use std::{collections::BTreeMap, path::Path};
use tiara_parts::drawing::{Drawing, Geometry};

type Xy = [i32; 2];
type Package = BTreeMap<String, (String, &'static str)>;

const HOT_SWAP: &str = "EN:i SCLOUT:b SCLIN:b GND:p READY:c SDAIN:b SDAOUT:b VCC:p";
const REPEATER: &str = "NC:n SCL0:b SDA0:b GND:p EN:i SDA1:b SCL1:b VCC:p";
const TRANSLATOR: &str = "VCCA:p SCLA:b SDAA:b GND:p EN:i SDAB:b SCLB:b VCCB:p";
const UART_BRIDGE: &str = "GPIO0:b GPIO1:b ~{RST}:i VSS:p GPIO2:b GPIO3:b SDA:b SCL:c \
    RX:i TX:o GPIO6:b VDD:p ~{WKUP}:i GPIO5:b GPIO4:b GPIO7:b";
// Contacts without a role code are passive.
const DVI_1_TO_7: &str = "D2- D2+ D2/4S D4- D4+ DDCCL DDCIO";
const DVI_9_TO_24: &str = "D1- D1+ D1/3S D3- D3+ +5V GND HPD \
    D0- D0+ D0/5S D5- D5+ CKS CK+ CK-";
const DVI_ANALOG: [(&str, &str); 5] = [
    ("C1", "Red"),
    ("C2", "Green"),
    ("C3", "Blue"),
    ("C4", "HSYNC"),
    ("C5", "GNDA"),
];

fn package(name: &str) -> Result<Option<Package>, String> {
    let list = match name {
        "PCA9510AD" | "PCA9513A" => HOT_SWAP.to_owned(),
        "PCA9515" => REPEATER.to_owned(),
        "PCA9517AD" | "TCA9509" | "TCA9517" => TRANSLATOR.to_owned(),
        "TCA9517 [alt]" => TRANSLATOR.replace("SCL", "SCL_").replace("SDA", "SDA_"),
        "SC18IM700" => UART_BRIDGE.to_owned(),
        "DVI-D_Dual_Link" => format!("{DVI_1_TO_7} NC:n {DVI_9_TO_24}"),
        "DVI-I_Dual_Link" => format!("{DVI_1_TO_7} VSYNC {DVI_9_TO_24}"),
        _ => return Ok(None),
    };
    let mut pins = Package::new();
    for (number, entry) in (1_u8..).zip(list.split_whitespace()) {
        let (label, code) = entry.rsplit_once(':').unwrap_or((entry, "s"));
        let role = match code {
            "b" => "bidirectional",
            "c" => "open_collector",
            "i" => "input",
            "n" => "no_connect",
            "o" => "output",
            "p" => "power_in",
            "s" => "passive",
            _ => return Err(format!("unknown role code {code}")),
        };
        pins.insert(number.to_string(), (label.to_owned(), role));
    }
    if name == "DVI-I_Dual_Link" {
        for (number, label) in DVI_ANALOG {
            pins.insert(number.to_owned(), (label.to_owned(), "passive"));
        }
    }
    if name.starts_with("DVI") {
        pins.insert("SH".to_owned(), ("SH".to_owned(), "passive"));
    }
    Ok(Some(pins))
}

fn shapes(drawing: &Drawing) -> impl Iterator<Item = &Geometry> {
    drawing
        .artwork
        .graphics
        .iter()
        .map(|graphic| &graphic.geometry)
}

// The keyed connector face is shared between the standard and IEC drawings.
// Its filled contacts are independent of the wireable socket arcs.
fn verify_face(name: &str, drawing: &Drawing) {
    let integrated = name == "DVI-I_Dual_Link";
    let mut holes = 0;
    let mut outlines = 0;
    let mut blade = 0;
    for graphic in &drawing.artwork.graphics {
        match &graphic.geometry {
            Geometry::Rectangle { .. } if graphic.fill == tiara_parts::drawing::Fill::Outline => {
                holes += 1;
            }
            Geometry::Polyline { points } if points.len() == 7 => {
                assert_eq!(points.first(), points.last(), "{name} open outline");
                outlines += 1;
            }
            Geometry::Polyline { points } if points.len() == 2 => blade += 1,
            _ => (),
        }
    }
    assert_eq!(
        holes,
        if integrated { 28 } else { 24 },
        "{name} dual-link face"
    );
    assert_eq!(outlines, 1, "{name} keyed outline");
    assert_eq!(blade, if integrated { 2 } else { 1 }, "{name} blade");
}

fn verify_sockets(name: &str, drawing: &Drawing) -> Result<(), String> {
    let mut contacts: Vec<Xy> = Vec::new();
    for pin in drawing.pins.iter().filter(|pin| pin.number != "SH") {
        let [x, y] = pin.position_nm;
        contacts.push(match pin.angle {
            0 => [x + pin.length_nm, y],
            90 => [x, y + pin.length_nm],
            180 => [x - pin.length_nm, y],
            270 => [x, y - pin.length_nm],
            _ => return Err(format!("invalid pin angle on {name}")),
        });
    }
    let mut sockets: Vec<Xy> = shapes(drawing)
        .filter_map(|shape| match shape {
            Geometry::Arc { mid, .. } => Some(*mid),
            _ => None,
        })
        .collect();
    contacts.sort_unstable();
    sockets.sort_unstable();
    // Equality also rejects a stray socket for the hidden DVI-D contact.
    assert_eq!(sockets, contacts, "{name} sockets");
    let shells = shapes(drawing)
        .filter(|shape| matches!(shape, Geometry::Circle { .. }))
        .count();
    assert_eq!(shells, 1, "{name} shell");
    Ok(())
}

fn check_bidirectional(lines: &[&[Xy]], x: i32, row: i32, name: &str) {
    let (left, right) = (x - 1_240_000, x + 1_240_000);
    let shaft = [[left, row], [right, row]];
    assert!(lines.contains(&shaft.as_slice()), "{name} shaft at {row}");
    for (tip, wing) in [(left, left + 760_000), (right, right - 760_000)] {
        let head = [[wing, row + 520_000], [tip, row], [wing, row - 520_000]];
        assert!(
            lines.contains(&head.as_slice()),
            "{name} arrowhead at {row}"
        );
    }
}

fn check_sink(lines: &[&[Xy]], x: i32, y: i32, name: &str) {
    let r = 650_000;
    let diamond = [[x - r, y], [x, y + r], [x + r, y], [x, y - r], [x - r, y]];
    let bar = [[x - r, y - r], [x + r, y - r]];
    assert!(
        lines.contains(&diamond.as_slice()),
        "{name} open-drain diamond"
    );
    assert!(lines.contains(&bar.as_slice()), "{name} low-side bar");
}

fn verify_interface(name: &str, drawing: &Drawing) -> Result<(), String> {
    let lines: Vec<&[Xy]> = shapes(drawing)
        .filter_map(|shape| match shape {
            Geometry::Polyline { points } => Some(points.as_slice()),
            _ => None,
        })
        .collect();
    let bridge = name == "SC18IM700";
    for pin in &drawing.pins {
        let row = pin.position_nm[1];
        if pin.electrical == "open_collector" {
            check_sink(
                &lines,
                if bridge { 12_000_000 } else { 13_000_000 },
                row,
                name,
            );
        }
        if bridge && pin.electrical == "bidirectional" {
            let x = if pin.name == "SDA" {
                12_000_000
            } else {
                9_650_000
            };
            check_bidirectional(&lines, x, row, name);
        }
    }
    if bridge {
        return Ok(());
    }
    let mut rows = Vec::new();
    for signal in ["SDA", "SCL"] {
        let sides: Vec<_> = drawing
            .pins
            .iter()
            .filter(|pin| pin.name.starts_with(signal))
            .map(|pin| pin.position_nm[1])
            .collect();
        let [row, other] = sides[..] else {
            return Err(format!("{name} needs two {signal} pins"));
        };
        assert_eq!(row, other, "{name} {signal} alignment");
        check_bidirectional(&lines, 10_160_000, row, name);
        rows.push(row);
    }
    assert_ne!(rows[0], rows[1], "{name} channels must be independent");
    Ok(())
}

fn verify(item: &Item, expected: &Package, iec: &str, saved: &Path) -> Result<(), String> {
    let name = item.name.as_str();
    let Asset::Symbol(symbol) = &item.asset else {
        return Err(format!("{name} is not a symbol"));
    };
    assert_eq!(symbol.body_styles, ["Standard", iec], "{name}");
    let mut placements = Vec::new();
    for style in [1, 2] {
        let source: Vec<_> = symbol
            .pins
            .iter()
            .filter(|pin| pin.unit <= 1 && (pin.style == 0 || pin.style == style))
            .collect();
        assert_eq!(source.len(), expected.len(), "{name} style {style}");
        let mut visible = Vec::new();
        for pin in source {
            let number = pin.number.as_str();
            let (label, role) = expected
                .get(number)
                .ok_or_else(|| format!("{name} has unexpected pad {number}"))?;
            let low = style == 2 && name == "SC18IM700" && matches!(number, "3" | "13");
            let shape = if low { "input_low" } else { "line" };
            assert_eq!(pin.name, *label, "{name} pad {number}");
            assert_eq!(pin.electrical, *role, "{name} pad {number}");
            assert_eq!(pin.shape, shape, "{name} style {style} pad {number}");
            let hidden = name == "DVI-D_Dual_Link" && number == "8";
            assert_eq!(pin.hidden, hidden, "{name} pad {number}");
            if !hidden {
                visible.push(number);
            }
        }
        visible.sort_unstable();
        let (mut probes, drawing) = probe_unit(item, 1, style, &[], saved)?;
        probes.sort_by(|left, right| left.0.cmp(&right.0));
        let placed: Vec<_> = probes.iter().map(|(number, _)| number.as_str()).collect();
        assert_eq!(placed, visible, "{name} style {style} terminals");
        placements.push(probes);
        if name.starts_with("DVI") {
            verify_face(name, &drawing);
            if style == 2 {
                verify_sockets(name, &drawing)?;
            }
        } else if style == 2 {
            verify_interface(name, &drawing)?;
        }
    }
    assert_eq!(placements[0], placements[1], "{name} pin positions");
    Ok(())
}

#[test]
fn serial_interfaces_keep_pins_and_native_shapes() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("serial.tsm");
    for (library, iec, count) in [
        ("cern/SchLib/Analog & Interface", "Alternate", 8),
        ("kicad/Connector", "IEC 60617", 2),
    ] {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(format!("../../../libraries/{library}.kicad_sym"));
        let mut checked = std::collections::BTreeSet::new();
        for item in files::load(&path, None)? {
            if let Some(expected) = package(item.name.as_str())? {
                verify(&item, &expected, iec, &saved)?;
                assert!(checked.insert(item.name.clone()));
            }
        }
        assert_eq!(checked.len(), count, "{library}");
    }
    Ok(())
}
