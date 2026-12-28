//! Pin checks for onsemi NCP163 and NCV8114 low-dropout regulators.
//!
//! Every symbol is drawn with IN above EN on the left, GND centred below and
//! OUT on the right. The SOT-23-5 and TSOT-23-5 symbols also carry a hidden
//! `no_connect` pad 4 that is never placed, embedded or wired. The package is
//! taken from the part name, so aliases are checked exactly like their bases.

use super::*;
use crate::{Edit, Editor};
use tiara_circuit::{
    library_symbol, netlist,
    schematic_document::{Part, Point},
};
use tiara_core::macro_file;

/// Pad number, displayed name and electrical role of one terminal.
type Terminal = (&'static str, &'static str, &'static str);

/// Package drawing, recognised from the part name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Package {
    /// NCP163 FCS or FCT WLCSP-4: A1 VIN, B1 EN, B2 GND, A2 VOUT.
    Wlcsp,
    /// NCP163 SN SOT-23-5: 1 VIN, 3 EN, 2 GND, 5 VOUT, hidden 4 NC.
    Sot,
    /// NCV8114 SN TSOT-23-5: 1 IN, 3 EN, 2 GND, 5 OUT, hidden 4 NC.
    Tsot,
}

/// Visual place of each functional terminal, in table order.
const PLACES: [&str; 4] = ["IN", "EN", "GND", "OUT"];

const WLCSP: [Terminal; 4] = [
    ("A1", "VIN", "power_in"),
    ("B1", "EN", "input"),
    ("B2", "GND", "power_in"),
    ("A2", "VOUT", "power_out"),
];

const SOT: [Terminal; 4] = [
    ("1", "VIN", "power_in"),
    ("3", "EN", "input"),
    ("2", "GND", "power_in"),
    ("5", "VOUT", "power_out"),
];

const TSOT: [Terminal; 4] = [
    ("1", "IN", "power_in"),
    ("3", "EN", "input"),
    ("2", "GND", "power_in"),
    ("5", "OUT", "power_out"),
];

/// The hidden pad of the five-pin packages.
const NO_CONNECT: Terminal = ("4", "NC", "no_connect");

impl Package {
    /// NCV8114 SN is TSOT, NCP163 FCS or FCT is WLCSP and NCP163 SN is SOT.
    fn of(name: &str) -> Result<Self, String> {
        if name
            .strip_prefix("NCV8114")
            .is_some_and(|rest| rest.contains("SN"))
        {
            return Ok(Self::Tsot);
        }
        match name.strip_prefix("NCP163") {
            Some(rest) if rest.contains("FCS") || rest.contains("FCT") => Ok(Self::Wlcsp),
            Some(rest) if rest.contains("SN") => Ok(Self::Sot),
            _ => Err(format!("{name}: package not recognised from the name")),
        }
    }

    /// IN and EN are on the left, GND is below and OUT is on the right.
    const fn terminals(self) -> &'static [Terminal; 4] {
        match self {
            Self::Wlcsp => &WLCSP,
            Self::Sot => &SOT,
            Self::Tsot => &TSOT,
        }
    }

    /// Five-pin packages keep pad 4 as a hidden no-connect in the symbol.
    const fn has_hidden_pad(self) -> bool {
        !matches!(self, Self::Wlcsp)
    }
}

fn pad_at(part: &Part, number: &str) -> Result<Point, String> {
    part.pin_places()
        .into_iter()
        .find(|(n, _)| *n == number)
        .map(|(_, at)| at)
        .ok_or_else(|| format!("missing pad {number}"))
}

/// Exactly the four functional pads, each with the expected embedded name and
/// role, and no pad 4 on the placed part or in the embedded symbol.
fn check_terminals(part: &Part, name: &str, package: Package) -> Result<(), String> {
    let places = part.pin_places();
    if places.len() != 4 {
        return Err(format!("{name}: {} pads instead of 4", places.len()));
    }
    if places.iter().any(|(n, _)| *n == NO_CONNECT.0) {
        return Err(format!("{name}: placed part has pad {}", NO_CONNECT.0));
    }
    let body = library_symbol::embedded(part).ok_or_else(|| format!("{name}: lost symbol"))?;
    for &(pad, label, role) in package.terminals() {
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
    if body.terminal(NO_CONNECT.0).is_some() {
        return Err(format!(
            "{name}: embedded symbol has terminal {}",
            NO_CONNECT.0
        ));
    }
    Ok(())
}

/// IN above EN on the left, OUT level with IN on the right, GND below EN and
/// centred between IN and OUT. Schematic coordinates grow downward.
/// Returns IN, EN, GND, OUT.
fn check_layout(part: &Part, name: &str, package: Package) -> Result<[Point; 4], String> {
    let [vin, en, gnd, vout] = package.terminals().map(|(pad, _, _)| pad);
    let input = pad_at(part, vin).map_err(|why| format!("{name}: IN {why}"))?;
    let enable = pad_at(part, en).map_err(|why| format!("{name}: EN {why}"))?;
    let ground = pad_at(part, gnd).map_err(|why| format!("{name}: GND {why}"))?;
    let output = pad_at(part, vout).map_err(|why| format!("{name}: OUT {why}"))?;
    if input.x != enable.x || input.y >= enable.y {
        return Err(format!(
            "{name}: IN {input:?} is not above EN {enable:?} on the left"
        ));
    }
    if input.y != output.y || input.x >= output.x {
        return Err(format!(
            "{name}: IN {input:?} is not level with and left of OUT {output:?}"
        ));
    }
    if ground.y <= enable.y || ground.x * 2 != input.x + output.x {
        return Err(format!(
            "{name}: GND {ground:?} is not centred below EN {enable:?} between IN {input:?} and OUT {output:?}"
        ));
    }
    Ok([input, enable, ground, output])
}

/// Short wire stubs leading away from IN and EN (left), GND (down) and OUT
/// (right).
const fn stubs([input, enable, ground, output]: [Point; 4]) -> [(Point, Point); 4] {
    [
        (input, Point::new(input.x - 4, input.y)),
        (enable, Point::new(enable.x - 4, enable.y)),
        (ground, Point::new(ground.x, ground.y + 4)),
        (output, Point::new(output.x + 4, output.y)),
    ]
}

/// Saves, reopens and checks that the part, its pads and every stub's
/// numbered net survive the roundtrip.
fn reopen(
    editor: &mut Editor,
    name: &str,
    package: Package,
    pads: [Point; 4],
) -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("regulator.tsm");
    editor.save(&path)?;
    let doc = macro_file::read(&path)
        .map_err(|why| why.to_string())?
        .circuit;
    let parts = doc.parts();
    if parts.len() != 1 {
        return Err(format!(
            "{name}: {} parts after reopen, expected 1",
            parts.len()
        ));
    }
    let part = parts
        .first()
        .ok_or_else(|| format!("{name}: part lost on reopen"))?;
    check_terminals(part, name, package)?;
    let moved = check_layout(part, name, package)?;
    if moved != pads {
        return Err(format!(
            "{name}: pads moved on reopen from {pads:?} to {moved:?}"
        ));
    }
    for (((pad, end), &(number, _, _)), place) in
        stubs(pads).into_iter().zip(package.terminals()).zip(PLACES)
    {
        let net = netlist::net_at(&doc, end)
            .ok_or_else(|| format!("{name}: missing {place} wire at {end:?}"))?;
        if !net.holds(pad) {
            return Err(format!(
                "{name}: {place} wire at {end:?} misses pad {number}"
            ));
        }
        if net.pins != [(part.id, number.to_owned())] {
            return Err(format!(
                "{name}: {place} wire at {end:?} reaches {:?}, expected only pin {number}",
                net.pins
            ));
        }
    }
    Ok(())
}

/// Checks pin names, roles and visibility, the hidden no-connect pad of the
/// five-pin packages, the placed drawing, wire stubs from every functional
/// pad and a save and reopen for one NCP163 or NCV8114 regulator.
fn check_pins(item: &Item) -> Result<(), String> {
    let name = &item.name;
    let package = Package::of(name)?;
    let Asset::Symbol(symbol) = &item.asset else {
        return Err(format!("{name}: not a symbol"));
    };
    let expected = if package.has_hidden_pad() { 5 } else { 4 };
    if symbol.pins.len() != expected {
        return Err(format!(
            "{name}: {} pins instead of {expected}",
            symbol.pins.len()
        ));
    }
    for (&(number, label, role), place) in package.terminals().iter().zip(PLACES) {
        let pin = symbol
            .pins
            .iter()
            .find(|pin| pin.number == number)
            .ok_or_else(|| format!("{name}: missing {place} pin {number}"))?;
        if (pin.name.as_str(), pin.electrical.as_str(), pin.hidden) != (label, role, false) {
            return Err(format!(
                "{name}: pin {number} is {} {} hidden={}, expected visible {label} {role}",
                pin.name, pin.electrical, pin.hidden
            ));
        }
    }
    if package.has_hidden_pad() {
        let (number, label, role) = NO_CONNECT;
        let pin = symbol
            .pins
            .iter()
            .find(|pin| pin.number == number)
            .ok_or_else(|| format!("{name}: missing hidden pin {number}"))?;
        if (pin.name.as_str(), pin.electrical.as_str(), pin.hidden) != (label, role, true) {
            return Err(format!(
                "{name}: pin {number} is {} {} hidden={}, expected hidden {label} {role}",
                pin.name, pin.electrical, pin.hidden
            ));
        }
    }
    let entry = placement(item, 1, 1)?;
    let mut editor = Editor::default();
    let state = editor.place_model(&entry, Point::new(40, 40))?;
    let part = state
        .parts
        .first()
        .ok_or_else(|| format!("{name}: nothing placed"))?;
    check_terminals(part, name, package)?;
    let pads = check_layout(part, name, package)?;
    for (from, to) in stubs(pads) {
        editor.edit(Edit::Wire { from, to })?;
    }
    reopen(&mut editor, name, package, pads)
}

const ACTIVE: &str = "active discharge";
const PASSIVE: &str = "no active discharge";
const SLOW: &str = "active discharge with slow turn-on";
const UNCONFIRMED: &str =
    "Unconfirmed 5.14V variant, verify order code and package before use, check pad diameter";
const DISCONTINUED: [&str; 4] = [
    "NCV8114ASN150T1G",
    "NCV8114BSN150T1G",
    "NCV8114BSN280T1G",
    "NCV8114BSN300T1G",
];

const EXPECTED: [(&str, &str); 49] = [
    ("NCP163AFCS120T2G", "1.2"),
    ("NCP163AFCS180T2G", "1.8"),
    ("NCP163AFCS250T2G", "2.5"),
    ("NCP163AFCS260T2G", "2.6"),
    ("NCP163AFCS270T2G", "2.7"),
    ("NCP163AFCS280T2G", "2.8"),
    ("NCP163AFCS285T2G", "2.85"),
    ("NCP163AFCS290T2G", "2.9"),
    ("NCP163AFCS2925T2G", "2.925"),
    ("NCP163AFCS514T2G", "5.14"),
    ("NCP163AFCT120T2G", "1.2"),
    ("NCP163AFCT180T2G", "1.8"),
    ("NCP163AFCT250T2G", "2.5"),
    ("NCP163AFCT260T2G", "2.6"),
    ("NCP163AFCT270T2G", "2.7"),
    ("NCP163AFCT280T2G", "2.8"),
    ("NCP163AFCT285T2G", "2.85"),
    ("NCP163AFCT290T2G", "2.9"),
    ("NCP163AFCT2925T2G", "2.925"),
    ("NCP163AFCT300T2G", "3"),
    ("NCP163AFCT330T2G", "3.3"),
    ("NCP163AFCT514T2G", "5.14"),
    ("NCP163ASN150T1G", "1.5"),
    ("NCP163ASN180T1G", "1.8"),
    ("NCP163ASN250T1G", "2.5"),
    ("NCP163ASN270T1G", "2.7"),
    ("NCP163ASN280T1G", "2.8"),
    ("NCP163ASN300T1G", "3"),
    ("NCP163ASN330T1G", "3.3"),
    ("NCP163ASN350T1G", "3.5"),
    ("NCP163ASN500T1G", "5"),
    ("NCP163BFCS180T2G", "1.8"),
    ("NCP163BFCS2925T2G", "2.925"),
    ("NCP163BFCT180T2G", "1.8"),
    ("NCP163CFCS285T2G", "2.85"),
    ("NCV8114ASN120T1G", "1.2"),
    ("NCV8114ASN150T1G", "1.5"),
    ("NCV8114ASN165T1G", "1.65"),
    ("NCV8114ASN180T1G", "1.8"),
    ("NCV8114ASN250T1G", "2.5"),
    ("NCV8114ASN280T1G", "2.8"),
    ("NCV8114ASN300T1G", "3"),
    ("NCV8114ASN330T1G", "3.3"),
    ("NCV8114BSN120T1G", "1.2"),
    ("NCV8114BSN150T1G", "1.5"),
    ("NCV8114BSN180T1G", "1.8"),
    ("NCV8114BSN280T1G", "2.8"),
    ("NCV8114BSN300T1G", "3"),
    ("NCV8114BSN330T1G", "3.3"),
];

struct Spec {
    family: &'static str,
    current: &'static str,
    min: &'static str,
    package: &'static str,
    footprint: &'static str,
    filter: &'static str,
    url: &'static str,
    keywords: &'static str,
    /// Footprints the filter must accept (`+`) or refuse (`-`).
    candidates: &'static str,
}

const CSP: Spec = Spec {
    family: "NCP163",
    current: "250mA",
    min: "2.2",
    package: "WLCSP-4",
    footprint: "Package_CSP:WLCSP-4_0.64x0.64mm_Layout2x2_P0.35mm",
    // Only the two unconfirmed 514 codes keep the generic 0.21mm footprint. The
    // exact legacy name stops the datasheet pad variants from being suggested.
    filter: "WLCSP-4_0.64x0.64mm_Layout2x2_P0.35mm",
    url: "https://www.onsemi.com/download/data-sheet/pdf/ncp163-d.pdf",
    keywords: "LDO regulator voltage",
    candidates: "+WLCSP-4_0.64x0.64mm_Layout2x2_P0.35mm \
        -WLCSP-4_0.64x0.64mm_Layout2x2_P0.35mm_Pad0.15mm \
        -WLCSP-4_0.64x0.64mm_Layout2x2_P0.35mm_Pad0.2mm \
        -WLCSP-4_0.64x0.64mm_Layout2x2_P0.4mm -WLCSP-4_0.86x0.86mm_Layout2x2_P0.5mm \
        -WLCSP-6_1.4x1.0mm_P0.4mm_Layout2x3 -WLCSP-4_0.64x0.64mm_Layout1x4_P0.35mm",
};

/// Case 567KA (datasheet p22): A and B FCS variants, 0.15mm NSMD copper.
const CSP_PAD015: Spec = Spec {
    footprint: "TIARA:WLCSP-4_0.64x0.64mm_Layout2x2_P0.35mm_Pad0.15mm",
    filter: "WLCSP-4_0.64x0.64mm_Layout2x2_P0.35mm_Pad0.15mm",
    candidates: "+WLCSP-4_0.64x0.64mm_Layout2x2_P0.35mm_Pad0.15mm \
        -WLCSP-4_0.64x0.64mm_Layout2x2_P0.35mm_Pad0.2mm \
        -WLCSP-4_0.64x0.64mm_Layout2x2_P0.4mm_Pad0.15mm \
        -WLCSP-4_0.64x0.64mm_Layout2x2_P0.35mm \
        -WLCSP-4_0.64x0.64mm_Layout2x2_P0.35mm_Pad0.15mm_SMD \
        -WLCSP-4_0.86x0.86mm_Layout2x2_P0.5mm",
    ..CSP
};

/// Cases 567JZ (FCT, p21) and 567XW (C FCS, p23): 0.20mm NSMD copper. The
/// upstream generator writes one decimal digit, hence `Pad0.2mm`.
const CSP_PAD020: Spec = Spec {
    footprint: "TIARA:WLCSP-4_0.64x0.64mm_Layout2x2_P0.35mm_Pad0.2mm",
    filter: "WLCSP-4_0.64x0.64mm_Layout2x2_P0.35mm_Pad0.2mm",
    candidates: "+WLCSP-4_0.64x0.64mm_Layout2x2_P0.35mm_Pad0.2mm \
        -WLCSP-4_0.64x0.64mm_Layout2x2_P0.35mm_Pad0.20mm \
        -WLCSP-4_0.64x0.64mm_Layout2x2_P0.35mm_Pad0.15mm \
        -WLCSP-4_0.64x0.64mm_Layout2x2_P0.4mm_Pad0.2mm \
        -WLCSP-4_0.64x0.64mm_Layout2x2_P0.35mm \
        -WLCSP-4_0.64x0.64mm_Layout2x2_P0.35mm_Pad0.2mm_SMD \
        -WLCSP-4_0.86x0.86mm_Layout2x2_P0.5mm",
    ..CSP
};

const SOT_SPEC: Spec = Spec {
    package: "SOT-23-5",
    footprint: "Package_TO_SOT_SMD:SOT-23-5",
    filter: "SOT?23?5*",
    candidates: "+SOT-23-5 +SOT-23-5_HandSoldering -SOT-23 -SOT-23-6 \
        -TSOT-23-5 -SOT-353_SC-70-5",
    ..CSP
};

const TSOT_SPEC: Spec = Spec {
    family: "NCV8114",
    current: "300mA",
    min: "1.7",
    package: "TSOP-5 (TSOT-23-5)",
    footprint: "Package_TO_SOT_SMD:TSOT-23-5",
    filter: "TSOT?23?5*",
    url: "https://www.onsemi.com/download/data-sheet/pdf/ncv8114-d.pdf",
    keywords: "linear regulator ldo fixed positive",
    candidates: "+TSOT-23-5 +TSOT-23-5_HandSoldering -TSOT-23 -TSOT-23-6 \
        -TSOT-23-8 -SOT-23-5",
};

struct Want {
    name: String,
    spec: &'static Spec,
    description: String,
}

fn expected(name: &str, output: &str) -> Result<Want, String> {
    let unconfirmed = name.ends_with("514T2G");
    let spec = if name.starts_with("NCV") {
        &TSOT_SPEC
    } else if name.contains("SN") {
        &SOT_SPEC
    } else if unconfirmed {
        &CSP
    } else if name.contains("FCT") || name.contains("CFCS") {
        &CSP_PAD020
    } else if name.contains("FCS") {
        &CSP_PAD015
    } else {
        return Err(format!("{name} has no WLCSP case"));
    };
    let discharge = match name
        .strip_prefix(spec.family)
        .and_then(|part| part.chars().next())
    {
        Some('A') => ACTIVE,
        Some('B') => PASSIVE,
        Some('C') => SLOW,
        _ => return Err(format!("{name} has no discharge option")),
    };
    let status = if DISCONTINUED.contains(&name) {
        ", discontinued"
    } else if name.contains("FCT") {
        ", 567JZ recommends 0.20mm pads"
    } else if name.contains("CFCS") {
        ", 567XW recommends 0.20mm pads"
    } else if name.contains("FCS") {
        ", 567KA recommends 0.15mm pads"
    } else {
        ""
    };
    let Spec {
        current,
        min,
        package,
        ..
    } = spec;
    let description = if unconfirmed {
        UNCONFIRMED.to_owned()
    } else {
        format!(
            "{current} low-noise LDO, {min}V to 5.5V input, {output}V output, active-high enable, {discharge}, {package}{status}"
        )
    };
    Ok(Want {
        name: name.to_owned(),
        spec,
        description,
    })
}

#[test]
fn ncp163_wlcsp_footprints_use_datasheet_pads() -> Result<(), String> {
    // NCP163 datasheet pp18 and 21-23: 2x2 balls on a 0.35mm pitch, centres
    // at +/-0.175mm. Pads are non-solder-mask-defined. The 0.035mm radial mask
    // expansion is a TIARA design choice, subject to fabricator review. It
    // must leave at least 0.08mm of mask web between neighbouring openings.
    const PITCH: f64 = 0.35;
    const MASK_EXPANSION: f64 = 0.035;
    const MIN_WEB: f64 = 0.08;
    // KiCad y grows downwards: A1 upper left, A2 upper right, B1 lower left.
    const BALLS: [(&str, [f64; 2]); 4] = [
        ("A1", [-0.175, -0.175]),
        ("A2", [0.175, -0.175]),
        ("B1", [-0.175, 0.175]),
        ("B2", [0.175, 0.175]),
    ];
    for (spec, diameter) in [(&CSP_PAD015, 0.15), (&CSP_PAD020, 0.2)] {
        let (library, name) = spec.footprint.split_once(':').ok_or("no library")?;
        if library != "TIARA" {
            return Err(format!("{name} is not in TIARA.pretty"));
        }
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../libraries/kicad/TIARA.pretty")
            .join(format!("{name}.kicad_mod"));
        let bytes = std::fs::read(&path).map_err(|why| why.to_string())?;
        let root = tiara_kicad_sexpr::parse(&bytes, "footprint").map_err(|why| why.to_string())?;
        let geometry = tiara_format_kicad_footprint::geometry::geometry(&root)
            .map_err(|why| why.to_string())?;
        let preview = serde_json::to_value(geometry).map_err(|why| why.to_string())?;
        let lands = preview["pads"].as_array().ok_or("missing pad geometry")?;
        assert_eq!(lands.len(), BALLS.len());
        for land in lands {
            let margin = land["mask"].as_f64().ok_or("missing mask expansion")?;
            let web = PITCH - margin.mul_add(2.0, diameter);
            if (margin - MASK_EXPANSION).abs() > 1e-9 || web < MIN_WEB - 1e-9 {
                return Err(format!("{name}: mask expansion {margin}mm, web {web}mm"));
            }
        }
        let items = files::load(&path, None)?;
        let Asset::Footprint(model) = &items
            .first()
            .ok_or_else(|| format!("missing {name}"))?
            .asset
        else {
            return Err(format!("{name} is not a footprint"));
        };
        let pads: Vec<_> = model
            .pads
            .iter()
            .filter(|pad| !pad.number.trim().is_empty())
            .collect();
        if pads.len() != BALLS.len() {
            return Err(format!(
                "{name}: expected {} numbered pads, found {}",
                BALLS.len(),
                pads.len()
            ));
        }
        for (number, at) in BALLS {
            let mut found = pads.iter().filter(|pad| pad.number == number);
            let pad = found
                .next()
                .ok_or_else(|| format!("{name}: missing pad {number}"))?;
            if found.next().is_some() {
                return Err(format!("{name}: pad {number} appears twice"));
            }
            let has = |layer: &str| pad.layers.iter().any(|item| item == layer);
            if pad.kind != "smd"
                || pad.shape != "circle"
                || !has("F.Cu")
                || !has("F.Mask")
                || !has("F.Paste")
                || has("B.Cu")
                || has("*.Cu")
            {
                return Err(format!(
                    "{name}: pad {number} has unexpected shape or layers"
                ));
            }
            let actual = [
                pad.position_mm[0],
                pad.position_mm[1],
                pad.size_mm[0],
                pad.size_mm[1],
            ];
            let wanted = [at[0], at[1], diameter, diameter];
            if actual
                .iter()
                .zip(wanted)
                .any(|(got, want)| (got - want).abs() > 1e-6)
            {
                return Err(format!("{name}: pad {number}: {actual:?} != {wanted:?}"));
            }
        }
    }
    Ok(())
}

fn check_metadata(item: &Item, want: &Want) -> Result<(), String> {
    let (name, spec) = (want.name.as_str(), want.spec);
    let Asset::Symbol(symbol) = &item.asset else {
        return Err(format!("{name} is not a symbol"));
    };
    let fields = [
        ("Reference", "U"),
        ("Value", name),
        ("Footprint", spec.footprint),
        ("Datasheet", spec.url),
        ("Description", want.description.as_str()),
        ("ki_keywords", spec.keywords),
        ("ki_fp_filters", spec.filter),
    ];
    for (field, value) in fields {
        let actual = symbol.field(field);
        if actual != value {
            return Err(format!("{name} {field}: {actual:?} != {value:?}"));
        }
    }
    let filters = FootprintFilters::parse(symbol.field("ki_fp_filters"))
        .map_err(|why| format!("{name}: {why}"))?;
    let (library, _) = spec.footprint.split_once(':').ok_or("no library")?;
    for entry in spec.candidates.split_whitespace() {
        let (accepted, candidate) = entry.strip_prefix('+').map_or_else(
            || (false, entry.trim_start_matches('-')),
            |rest| (true, rest),
        );
        if filters.matches(library, candidate) != accepted {
            return Err(format!(
                "{name}: {library}:{candidate} should be accepted={accepted}"
            ));
        }
    }
    Ok(())
}

#[test]
fn onsemi_ldos_keep_pins_and_use_checked_metadata() -> Result<(), String> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Regulator_Linear.kicad_sym");
    let items = files::load(&path, None)?;
    let wants = EXPECTED
        .into_iter()
        .map(|(name, output)| expected(name, output))
        .collect::<Result<Vec<_>, _>>()?;
    let mut names = std::collections::HashSet::new();
    for want in &wants {
        if !names.insert(want.name.as_str()) {
            return Err(format!("{} is expected twice", want.name));
        }
        let mut found = items.iter().filter(|item| item.name == want.name);
        let item = found
            .next()
            .ok_or_else(|| format!("{} is missing", want.name))?;
        if found.next().is_some() {
            return Err(format!("{} appears twice", want.name));
        }
        check_metadata(item, want)?;
        check_pins(item)?;
    }
    Ok(())
}
