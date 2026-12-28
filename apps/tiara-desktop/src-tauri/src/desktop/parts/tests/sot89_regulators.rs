use super::*;
use crate::{Edit, Editor};
use tiara_circuit::{
    library_symbol, netlist,
    schematic_document::{Part, Point},
};
use tiara_core::macro_file;

type Sot89Role = (&'static str, &'static str, &'static str);

/// Pad number, pin name and electrical role of each three-pin regulator terminal.
const fn sot89_roles(ndp: bool) -> [Sot89Role; 3] {
    if ndp {
        [
            ("1", "IN", "power_in"),
            ("2", "GND", "power_in"),
            ("3", "OUT", "power_out"),
        ]
    } else {
        [
            ("1", "OUT", "power_out"),
            ("2", "GND", "power_in"),
            ("3", "IN", "power_in"),
        ]
    }
}

/// Pad numbers of the input and the output terminal.
const fn sot89_io(ndp: bool) -> (&'static str, &'static str) {
    if ndp { ("1", "3") } else { ("3", "1") }
}

fn sot89_pad(part: &Part, number: &str) -> Result<Point, String> {
    part.pin_places()
        .into_iter()
        .find(|(n, _)| *n == number)
        .map(|(_, at)| at)
        .ok_or_else(|| format!("missing pad {number}"))
}

/// Exactly three pads, each with the expected name and electrical role.
fn sot89_terminals(part: &Part, name: &str, ndp: bool) -> Result<(), String> {
    let pads = part.pin_places().len();
    if pads != 3 {
        return Err(format!("{name}: {pads} pads instead of 3"));
    }
    let body = library_symbol::embedded(part).ok_or_else(|| format!("{name}: lost symbol"))?;
    for (pad, label, role) in sot89_roles(ndp) {
        let pin = body
            .terminal(pad)
            .ok_or_else(|| format!("{name}: missing terminal {pad}"))?;
        if (pin.name.as_str(), pin.electrical.as_str()) != (label, role) {
            return Err(format!(
                "{name}: pad {pad} is {} {}, expected {label} {role}",
                pin.name, pin.electrical
            ));
        }
    }
    Ok(())
}

/// Input left and output right on one row, ground below and between them.
/// Schematic coordinates grow downward. The order is IN, GND, OUT.
fn sot89_layout(part: &Part, name: &str, ndp: bool) -> Result<[Point; 3], String> {
    let (input_pad, output_pad) = sot89_io(ndp);
    let input = sot89_pad(part, input_pad)?;
    let ground = sot89_pad(part, "2")?;
    let output = sot89_pad(part, output_pad)?;
    if input.y != output.y || input.x >= output.x {
        return Err(format!(
            "{name}: IN {input:?} is not level with and left of OUT {output:?}"
        ));
    }
    if ground.y <= input.y || ground.x <= input.x || ground.x >= output.x {
        return Err(format!(
            "{name}: GND {ground:?} is not below and between IN {input:?} and OUT {output:?}"
        ));
    }
    Ok([input, ground, output])
}

/// Short wire stubs leading away from IN (left), GND (down) and OUT (right).
const fn sot89_stubs([input, ground, output]: [Point; 3]) -> [(Point, Point); 3] {
    [
        (input, Point::new(input.x - 4, input.y)),
        (ground, Point::new(ground.x, ground.y + 4)),
        (output, Point::new(output.x + 4, output.y)),
    ]
}

fn sot89_reopen(
    editor: &mut Editor,
    name: &str,
    ndp: bool,
    pads: [Point; 3],
) -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("sot89.tsm");
    editor.save(&path)?;
    let doc = macro_file::read(&path)
        .map_err(|why| why.to_string())?
        .circuit;
    let parts = doc.parts();
    let part = parts
        .first()
        .ok_or_else(|| format!("{name}: part lost on reopen"))?;
    sot89_terminals(part, name, ndp)?;
    if sot89_layout(part, name, ndp)? != pads {
        return Err(format!("{name}: IN/GND/OUT order changed on reopen"));
    }
    let (input, output) = sot89_io(ndp);
    for ((pad, end), number) in sot89_stubs(pads).into_iter().zip([input, "2", output]) {
        let net =
            netlist::net_at(&doc, end).ok_or_else(|| format!("{name}: missing wire at {end:?}"))?;
        if !net.holds(pad) || net.pins != [(part.id, number.to_owned())] {
            return Err(format!(
                "{name}: wire at {end:?} should reach only pin {number}, got {:?}",
                net.pins
            ));
        }
    }
    Ok(())
}

fn check_pins(item: &Item, ndp: bool) -> Result<(), String> {
    let name = &item.name;
    let Asset::Symbol(symbol) = &item.asset else {
        return Err(name.clone());
    };
    assert_eq!(symbol.pins.len(), 3, "{name}");
    for (number, label, role) in sot89_roles(ndp) {
        let pin = symbol
            .pins
            .iter()
            .find(|pin| pin.number == number)
            .ok_or_else(|| format!("{name}: missing pin {number}"))?;
        assert_eq!(
            (pin.name.as_str(), pin.electrical.as_str(), pin.hidden),
            (label, role, false),
            "{name} pin {number}"
        );
    }
    let entry = placement(item, 1, 1)?;
    let mut editor = Editor::default();
    let state = editor.place_model(&entry, Point::new(40, 40))?;
    let part = state
        .parts
        .first()
        .ok_or_else(|| format!("{name}: nothing placed"))?;
    sot89_terminals(part, name, ndp)?;
    let pads = sot89_layout(part, name, ndp)?;
    for (from, to) in sot89_stubs(pads) {
        editor.edit(Edit::Wire { from, to })?;
    }
    sot89_reopen(&mut editor, name, ndp, pads)
}

const SMD: &str = "Package_TO_SOT_SMD";
const THT: &str = "Package_TO_SOT_THT";
const ST: &str = "https://www.st.com/resource/en/datasheet/l78l.pdf";
const ON: &str = "https://www.onsemi.com/download/data-sheet/pdf/mc78l00a-d.pdf";
const NDP: &str = "https://datasheet.lcsc.com/datasheet/pdf/408289d9de72ed18b68ae60283d7f306.pdf?productCode=C20415513";
const KEYS: &str = "Voltage Regulator 100mA Positive";

/// Package name in descriptions, default footprint, filter and the footprints it must accept.
#[derive(Clone, Copy)]
struct Package {
    label: &'static str,
    footprint: &'static str,
    filter: &'static str,
    accepted: &'static [&'static str],
}

const SOT89: Package = Package {
    label: "SOT-89-3",
    footprint: "Package_TO_SOT_SMD:SOT-89-3",
    filter: "SOT?89?3*",
    accepted: &["SOT-89-3", "SOT-89-3_Handsoldering"],
};

/// Three leads with the tab joined to pin 2, never the bare four-pad SOT-223.
const SOT223: Package = Package {
    label: "SOT-223-3",
    footprint: "Package_TO_SOT_SMD:SOT-223-3_TabPin2",
    filter: "SOT-223-3_TabPin2",
    accepted: &["SOT-223-3_TabPin2"],
};

// Lookalikes with the wrong lead form, body, tab or pin count, including 5-pin SOT-89,
// bare SOT-223 with a separate tab pad and SOT-223 with the tab on another pin.
const CANDIDATES: [(&str, &str); 14] = [
    (THT, "TO-92"),
    (THT, "TO-92_Inline"),
    (SMD, "SOT-23"),
    (SMD, "SOT-23-5"),
    (SMD, "SOT-223"),
    (SMD, "SOT-223-3_TabPin2"),
    (SMD, "SOT-223-3_TabPin3"),
    (SMD, "SOT-223-5"),
    (SMD, "SOT-223-6_TabPin3"),
    (SMD, "SOT-223-8"),
    (SMD, "SOT-89-3"),
    (SMD, "SOT-89-3_Handsoldering"),
    (SMD, "SOT-89-5"),
    (SMD, "SOT-89-5_Handsoldering"),
];

struct Expected {
    name: String,
    sheet: &'static str,
    desc: String,
    keys: String,
    package: Package,
}

fn fixed(volts: &str, limit: Option<u32>) -> String {
    let max = limit.map_or_else(String::new, |v| format!("{v}V absolute maximum input, "));
    format!(
        "Positive 100mA Linear Regulator, Fixed Output {volts}V, {max}{}",
        SOT89.label
    )
}

fn expected() -> Vec<Expected> {
    let mut rows = Vec::new();
    for (family, sheet, codes) in [
        ("MC78L", ON, &[5_u32, 8, 12][..]),
        ("L78L", ST, &[5, 6, 8, 9, 10, 12, 15, 18, 24, 33][..]),
    ] {
        for &code in codes {
            let volts = if code == 33 {
                "3.3".to_owned()
            } else {
                code.to_string()
            };
            // ST omits the 10 V version from the absolute maximum input table.
            let limit = match code {
                10 => None,
                12 | 15 => Some(35),
                18 | 24 => Some(40),
                _ => Some(30),
            };
            rows.push(Expected {
                name: format!("{family}{code:02}_SOT89"),
                sheet,
                desc: fixed(&volts, limit),
                keys: KEYS.to_owned(),
                package: SOT89,
            });
        }
    }
    for (code, volts, current) in super::mcp1804::RATINGS {
        for (suffix, package) in [("MB", SOT89), ("DB", SOT223)] {
            rows.push(Expected {
                name: format!("MCP1804x-{code}02x{suffix}"),
                sheet: super::mcp1804::MCP_URL,
                desc: format!(
                    "{current}mA, 28V LDO Regulator, {volts}V Fixed Output, {}",
                    package.label
                ),
                keys: format!("{current}mA linear regulator ldo fixed positive"),
                package,
            });
        }
    }
    for (code, volts) in [("33", "3.3"), ("50", "5"), ("A2", "12")] {
        rows.push(Expected {
            name: format!("NDP6802SF-{code}"),
            sheet: NDP,
            desc: format!(
                "Positive 100mA Linear Regulator, Fixed Output {volts}V, 85V maximum operating input, SOT-89-3"
            ),
            keys: KEYS.to_owned(),
            package: SOT89,
        });
    }
    rows
}

#[test]
fn sot89_and_sot223_regulators_follow_package_datasheets() -> Result<(), String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Regulator_Linear.kicad_sym");
    let items = files::load(&path, None)?;
    let rows = expected();
    assert_eq!(rows.len(), 30);
    for row in &rows {
        let name = row.name.as_str();
        let package = row.package;
        let mut matches = items.iter().filter(|item| item.name == name);
        let item = matches.next().ok_or_else(|| format!("{name} is missing"))?;
        assert!(matches.next().is_none(), "{name} appears twice");
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(format!("{name} is not a symbol"));
        };
        assert_eq!(symbol.field("Reference"), "U", "{name}");
        assert_eq!(symbol.field("Value"), name, "{name}");
        assert_eq!(symbol.field("Footprint"), package.footprint, "{name}");
        assert_eq!(symbol.field("Datasheet"), row.sheet, "{name}");
        assert_eq!(symbol.field("Description"), row.desc, "{name}");
        assert_eq!(symbol.field("ki_keywords"), row.keys, "{name}");
        assert_eq!(symbol.field("ki_fp_filters"), package.filter, "{name}");
        check_pins(item, name.starts_with("NDP6802"))?;
        let filters = FootprintFilters::parse(symbol.field("ki_fp_filters"))
            .map_err(|why| format!("{name}: {why}"))?;
        let (default_lib, default_fp) = package
            .footprint
            .split_once(':')
            .ok_or_else(|| format!("{name}: bad footprint"))?;
        assert!(
            filters.matches(default_lib, default_fp),
            "{name}: default footprint"
        );
        for (library, candidate) in CANDIDATES {
            assert_eq!(
                filters.matches(library, candidate),
                library == SMD && package.accepted.contains(&candidate),
                "{name}: {library}:{candidate}"
            );
        }
    }
    Ok(())
}
