//! XP Power 6W regulated isolated SIP-8 converters with independent input and output domains.

use super::enabled_ldo::Pin;
use super::*;

const XP_INPUT: &[Pin] = &[
    ("1", "-Vin", "power_in", false),
    ("2", "+Vin", "power_in", false),
];

const XP_REMOTE: Pin = ("3", "OnOff", "input", false);
const XP_PIN3_NC: Pin = ("3", "NC", "no_connect", true);
const XP_PIN5_NC: Pin = ("5", "NC", "no_connect", true);

const XP_SINGLE_OUT: &[Pin] = &[
    ("6", "+Vout", "power_out", false),
    ("7", "-Vout", "power_out", false),
    ("8", "NC", "no_connect", true),
];

const XP_DUAL_OUT: &[Pin] = &[
    ("6", "+Vout", "power_out", false),
    ("7", "Common", "power_out", false),
    ("8", "-Vout", "power_out", false),
];

fn check_wiring(
    item: &Item,
    dual: bool,
    remote: bool,
    pin5: bool,
    saved: &Path,
) -> Result<(), String> {
    let mut terminals: Vec<Pin> = XP_INPUT.to_vec();
    if remote {
        terminals.push(XP_REMOTE);
    } else if dual {
        terminals.push(XP_PIN3_NC);
    }
    if pin5 {
        terminals.push(XP_PIN5_NC);
    }
    terminals.extend_from_slice(if dual { XP_DUAL_OUT } else { XP_SINGLE_OUT });
    super::isolated_converter::check_isolated(item, &terminals, saved)
}

const STEM: &str = "XP_POWER_ITX_ITQ_SIP-8_21.85x9.2mm_P2.54mm";
const ITQ_H_STEM: &str = "Converter_DCDC_XP_POWER-ITQxxxxS-H_THT";
const ITX_SA_STEM: &str = "Converter_DCDC_XP_POWER-ITXxxxxSA_THT";
const ITQ_SHEET: &str = "https://www.xppower.com/storage/portals/0/pdfs/SF_ITQ.pdf";
const ITX_SHEET: &str = "https://www.xppower.com/storage/portals/0/pdfs/SF_ITX.pdf";
const TOTAL: usize = 180;
const RETARGETED: usize = 114;
const KEPT_ITQ_H: usize = 18;
const KEPT_ITX_SA: usize = 48;
const ITQ_TOTAL: usize = 36;
const ITX_TOTAL: usize = 144;

// (part code digits, input range in volts)
type Input = (&'static str, &'static str);
// (output code including S/SA, output volts, output milliamps)
type Output = (&'static str, &'static str, u32);

struct Layout {
    library: &'static str,
    stem: &'static str,
    pin5: bool,
}

const TIARA_SIP8: Layout = Layout {
    library: "TIARA",
    stem: STEM,
    pin5: true,
};
const ITQ_H: Layout = Layout {
    library: "Converter_DCDC",
    stem: ITQ_H_STEM,
    pin5: false,
};
const ITX_SA: Layout = Layout {
    library: "Converter_DCDC",
    stem: ITX_SA_STEM,
    pin5: false,
};

struct Variant {
    suffix: &'static str,
    iso: u32,
    remote: bool,
    single: &'static Layout,
    dual: &'static Layout,
}

struct Family {
    prefix: &'static str,
    sheet: &'static str,
    inputs: &'static [Input],
    singles: &'static [Output],
    duals: &'static [Output],
    variants: &'static [Variant],
}

const ITQ_IN: &[Input] = &[("24", "9-36"), ("48", "18-75")];
const ITX_IN: &[Input] = &[
    ("05", "4.5-9"),
    ("12", "9-18"),
    ("24", "18-36"),
    ("48", "36-75"),
];

const ITQ_SINGLES: &[Output] = &[
    ("03SA", "3.3", 1500),
    ("05SA", "5", 1200),
    ("09SA", "9", 666),
    ("12SA", "12", 500),
    ("15SA", "15", 400),
    ("24SA", "24", 250),
];
const ITX_SINGLES: &[Output] = &[
    ("03SA", "3.3", 1300),
    ("05SA", "5", 1200),
    ("09SA", "9", 666),
    ("12SA", "12", 500),
    ("15SA", "15", 400),
    ("24SA", "24", 250),
];
const DUALS: &[Output] = &[("05S", "5", 600), ("12S", "12", 250), ("15S", "15", 200)];

// Every ITQ has remote on/off; only the -H parts keep the KiCad H footprint.
const ITQ_VARIANTS: &[Variant] = &[
    Variant {
        suffix: "",
        iso: 1500,
        remote: true,
        single: &TIARA_SIP8,
        dual: &TIARA_SIP8,
    },
    Variant {
        suffix: "-H",
        iso: 3000,
        remote: true,
        single: &ITQ_H,
        dual: &ITQ_H,
    },
];

// ITX singles without remote keep the KiCad SA footprint; all others move.
const ITX_VARIANTS: &[Variant] = &[
    Variant {
        suffix: "",
        iso: 1500,
        remote: false,
        single: &ITX_SA,
        dual: &TIARA_SIP8,
    },
    Variant {
        suffix: "-H",
        iso: 3000,
        remote: false,
        single: &ITX_SA,
        dual: &TIARA_SIP8,
    },
    Variant {
        suffix: "-HR",
        iso: 3000,
        remote: true,
        single: &TIARA_SIP8,
        dual: &TIARA_SIP8,
    },
    Variant {
        suffix: "-R",
        iso: 1500,
        remote: true,
        single: &TIARA_SIP8,
        dual: &TIARA_SIP8,
    },
];

static FAMILIES: [Family; 2] = [
    Family {
        prefix: "ITQ",
        sheet: ITQ_SHEET,
        inputs: ITQ_IN,
        singles: ITQ_SINGLES,
        duals: DUALS,
        variants: ITQ_VARIANTS,
    },
    Family {
        prefix: "ITX",
        sheet: ITX_SHEET,
        inputs: ITX_IN,
        singles: ITX_SINGLES,
        duals: DUALS,
        variants: ITX_VARIANTS,
    },
];

struct Row {
    name: String,
    dual: bool,
    remote: bool,
    layout: &'static Layout,
    sheet: &'static str,
    desc: String,
    keys: String,
}

impl Row {
    fn new(
        family: &Family,
        (input, range): Input,
        variant: &Variant,
        (code, volts, ma): Output,
        dual: bool,
    ) -> Self {
        let iso = variant.iso;
        let remote = if variant.remote {
            "remote on/off, "
        } else {
            ""
        };
        let output = if dual {
            format!("±{volts}V {ma}mA per output")
        } else {
            format!("{volts}V {ma}mA output")
        };
        let kind = if dual { "dual" } else { "single" };
        let mark = if variant.remote { " remote" } else { "" };
        Self {
            name: format!("{}{input}{code}{}", family.prefix, variant.suffix),
            dual,
            remote: variant.remote,
            layout: if dual { variant.dual } else { variant.single },
            sheet: family.sheet,
            desc: format!(
                "XP Power 6W regulated isolated DC/DC, {range}V input, {output}, {iso}VDC isolation, {remote}SIP-8"
            ),
            keys: format!("XP Power isolated dc-dc regulated {kind}{mark}"),
        }
    }
}

fn rows() -> Vec<Row> {
    let mut rows = Vec::with_capacity(TOTAL);
    for family in &FAMILIES {
        for &input in family.inputs {
            for variant in family.variants {
                for &output in family.singles {
                    rows.push(Row::new(family, input, variant, output, false));
                }
                for &output in family.duals {
                    rows.push(Row::new(family, input, variant, output, true));
                }
            }
        }
    }
    rows
}

fn expected_names(rows: &[Row]) -> std::collections::HashSet<&str> {
    assert_eq!(rows.len(), TOTAL);
    let count = |stem: &str| rows.iter().filter(|row| row.layout.stem == stem).count();
    assert_eq!(count(STEM), RETARGETED);
    assert_eq!(count(ITQ_H_STEM), KEPT_ITQ_H);
    assert_eq!(count(ITX_SA_STEM), KEPT_ITX_SA);
    let family = |prefix: &str| {
        rows.iter()
            .filter(|row| row.name.starts_with(prefix))
            .count()
    };
    assert_eq!(family("ITQ"), ITQ_TOTAL);
    assert_eq!(family("ITX"), ITX_TOTAL);
    let mut names = std::collections::HashSet::new();
    for row in rows {
        assert!(
            names.insert(row.name.as_str()),
            "{} is expected twice",
            row.name
        );
    }
    assert_eq!(names.len(), TOTAL);
    names
}

fn owns(name: &str) -> bool {
    name.strip_prefix("ITX")
        .or_else(|| name.strip_prefix("ITQ"))
        .and_then(|rest| rest.as_bytes().get(..4))
        .is_some_and(|code| code.iter().all(u8::is_ascii_digit))
}

fn check_fields(item: &Item, row: &Row) -> Result<(), String> {
    let name = row.name.as_str();
    let Asset::Symbol(symbol) = &item.asset else {
        return Err(format!("{name} is not a symbol"));
    };
    let layout = row.layout;
    let footprint = format!("{}:{}", layout.library, layout.stem);
    assert_eq!(symbol.field("Reference"), "U", "{name}");
    assert_eq!(symbol.field("Value"), name, "{name}");
    assert_eq!(symbol.field("Footprint"), footprint.as_str(), "{name}");
    assert_eq!(symbol.field("Datasheet"), row.sheet, "{name}");
    assert_eq!(symbol.field("Description"), row.desc.as_str(), "{name}");
    assert_eq!(symbol.field("ki_keywords"), row.keys.as_str(), "{name}");
    assert_eq!(symbol.field("ki_fp_filters"), layout.stem, "{name}");
    let filters = FootprintFilters::parse(symbol.field("ki_fp_filters"))
        .map_err(|why| format!("{name}: {why}"))?;
    assert!(
        filters.matches(layout.library, layout.stem),
        "{name}: default footprint"
    );
    let extra = format!("{}_extra", layout.stem);
    for candidate in [
        STEM,
        ITQ_H_STEM,
        ITX_SA_STEM,
        "Converter_DCDC_XP_POWER-ITxxxxxS_THT",
        extra.as_str(),
    ] {
        if candidate != layout.stem {
            assert!(
                !filters.matches(layout.library, candidate),
                "{name}: {candidate}"
            );
        }
    }
    Ok(())
}

#[test]
fn xp_power_isolated_converters_follow_family_datasheets() -> Result<(), String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Converter_DCDC_Isolated.kicad_sym");
    let items = files::load(&path, None)?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("xp_power.tsm");
    let rows = rows();
    let names = expected_names(&rows);
    for row in &rows {
        let name = row.name.as_str();
        let mut matches = items.iter().filter(|item| item.name == name);
        let item = matches.next().ok_or_else(|| format!("{name} is missing"))?;
        assert!(matches.next().is_none(), "{name} appears twice");
        check_fields(item, row)?;
        check_wiring(item, row.dual, row.remote, row.layout.pin5, &saved)?;
    }
    for item in &items {
        let name: &str = &item.name;
        if owns(name) {
            assert!(names.contains(name), "{name} is not in the family tables");
        }
    }
    Ok(())
}

#[test]
fn xp_seven_lead_package_matches_mechanical_tables() -> Result<(), String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/TIARA.pretty")
        .join(format!("{STEM}.kicad_mod"));
    let items = files::load(&path, None)?;
    let Asset::Footprint(model) = &items
        .first()
        .ok_or("missing XP Power seven-lead SIP-8")?
        .asset
    else {
        return Err("expected XP Power seven-lead SIP-8 footprint".into());
    };
    let pads: Vec<_> = model
        .pads
        .iter()
        .filter(|pad| !pad.number.trim().is_empty())
        .collect();
    if pads.len() != 7 {
        return Err(format!("expected 7 numbered pads, found {}", pads.len()));
    }
    // ITX p5, ITQ p4, top view: one line of leads turned vertical with pin 1
    // uppermost, so KiCad y grows from pin 1 towards pin 8 at a 2.54 pitch
    // over a 17.78 span. Lead 4 is absent; lead 5 is NC but physically
    // present, so pad 5 stays. 0.5 mm leads take 1.85 mm through-hole pads.
    let expected = [
        ("1", 0.0, "roundrect"),
        ("2", 2.54, "circle"),
        ("3", 5.08, "circle"),
        ("5", 10.16, "circle"),
        ("6", 12.7, "circle"),
        ("7", 15.24, "circle"),
        ("8", 17.78, "circle"),
    ];
    for (number, y, shape) in expected {
        let mut found = pads.iter().filter(|pad| pad.number == number);
        let pad = found
            .next()
            .ok_or_else(|| format!("missing pad {number}"))?;
        if found.next().is_some() {
            return Err(format!("pad {number} appears twice"));
        }
        let drill = pad
            .drill_mm
            .ok_or_else(|| format!("pad {number} missing drill"))?;
        assert!(
            drill.iter().all(|d| (d - 0.85).abs() < 1e-6),
            "pad {number} drill"
        );
        if pad.kind != "thru_hole"
            || pad.shape != shape
            || !pad.layers.iter().any(|layer| layer == "*.Cu")
            || !pad.layers.iter().any(|layer| layer == "*.Mask")
            || pad.layers.iter().any(|layer| layer.contains("Paste"))
        {
            return Err(format!("pad {number} has unexpected shape or layers"));
        }
        let actual = [
            pad.position_mm[0],
            pad.position_mm[1],
            pad.size_mm[0],
            pad.size_mm[1],
        ];
        let wanted = [0.0, y, 1.85, 1.85];
        if actual
            .iter()
            .zip(wanted)
            .any(|(got, want)| (got - want).abs() > 1e-6)
        {
            return Err(format!("pad {number}: {actual:?} != {wanted:?}"));
        }
    }
    Ok(())
}
