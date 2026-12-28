//! Isolated SIP converters with independent input and output domains.

use super::enabled_ldo::{Pin, import};
use super::*;
use tiara_parts::drawing::Geometry;

const TRACO_SINGLE: &[Pin] = &[
    ("1", "-Vin", "power_in", false),
    ("2", "+Vin", "power_in", false),
    ("3", "Remote", "input", false),
    ("5", "NC", "no_connect", true),
    ("6", "+Vout", "power_out", false),
    ("7", "-Vout", "power_out", false),
    ("8", "NC", "no_connect", true),
];

const TRACO_DUAL: &[Pin] = &[
    ("1", "-Vin", "power_in", false),
    ("2", "+Vin", "power_in", false),
    ("3", "Remote", "input", false),
    ("5", "NC", "no_connect", true),
    ("6", "+Vout", "power_out", false),
    ("7", "Com", "power_out", false),
    ("8", "-Vout", "power_out", false),
];

fn check_wiring(item: &Item, dual: bool, saved: &Path) -> Result<(), String> {
    let name = item.name.as_str();
    let pins = if dual { TRACO_DUAL } else { TRACO_SINGLE };
    import(item, pins)?;
    // Both styles are wired on every pad, saved and reopened. Each net must
    // terminate only on its own pad, including the floating secondary return.
    let drawing = verify_wired_styles(item, 1, saved)?;
    assert_eq!(drawing.pins.len(), if dual { 6 } else { 5 }, "{name}");
    let pitch = 2_540_000;
    for pin in &drawing.pins {
        let (col, row) = match pin.number.as_str() {
            "1" => (-4, -1),
            "2" => (-4, 1),
            "3" => (-4, 0),
            "6" => (4, 1),
            "7" if dual => (4, 0),
            "7" | "8" => (4, -1),
            n => return Err(format!("{name} unexpected pad {n}")),
        };
        assert_eq!(
            pin.position_nm,
            [col * pitch, row * pitch],
            "{name} pad {}",
            pin.number
        );
        assert_eq!(pin.angle, if col < 0 { 0 } else { 180 }, "{name}");
        assert_eq!(pin.length_nm, pitch, "{name}");
    }
    // Two open U strokes flank the two rising isolation strokes.
    let mut lengths = Vec::new();
    for g in &drawing.artwork.graphics {
        if let Geometry::Polyline { points } = &g.geometry {
            assert_ne!(points.first(), points.last(), "{name}");
            assert!(
                points
                    .iter()
                    .all(|[x, y]| x.abs() <= 2_050_000 && (3_400_000..=4_650_000).contains(y)),
                "{name}"
            );
            lengths.push(points.len());
        }
    }
    lengths.sort_unstable();
    assert_eq!(lengths, [2, 2, 6, 6], "{name}");
    Ok(())
}

const LIBRARY: &str = "Converter_DCDC";
const STANDARD_KEYWORD: &str = " 62368-1";
const TOTAL: usize = 115;
const TEC2_FP: &str = "Converter_DCDC_TRACO_TEC2-12xxWI_24xxWI_48xxWI_THT";
const TEC3_FP: &str = "Converter_DCDC_TRACO_TEC3-24xxUI_THT";
const TMR4_FP: &str = "Converter_DCDC_TRACO_TMR4-xxxxWI_THT";
const TMR8_FP: &str = "Converter_DCDC_TRACO_TMR8-xxxxWI_THT";

type Input = (&'static str, &'static str);
type Output = (&'static str, &'static str, u32);

struct Family {
    prefix: &'static str,
    suffix: &'static str,
    watts: u32,
    iso: u32,
    lists_standard: bool,
    sheet: &'static str,
    stem: &'static str,
    inputs: &'static [Input],
    outputs: &'static [Output],
}

impl Family {
    fn owns(&self, name: &str) -> bool {
        name.strip_prefix(self.prefix)
            .and_then(|rest| rest.strip_suffix(self.suffix))
            .is_some_and(|code| code.len() == 4 && code.bytes().all(|byte| byte.is_ascii_digit()))
    }
}

struct Row {
    name: String,
    dual: bool,
    sheet: &'static str,
    stem: &'static str,
    desc: String,
    keys: String,
}

impl Row {
    fn new(family: &Family, (input, range): Input, (output, volts, ma): Output) -> Self {
        let dual = output.starts_with('2');
        let (watts, iso) = (family.watts, family.iso);
        let desc = if dual {
            format!(
                "{watts}W regulated isolated DC/DC, {range}V input, ±{volts}V {ma}mA per output, {iso}VDC isolation test (60s), SIP-8"
            )
        } else {
            format!(
                "{watts}W regulated isolated DC/DC, {range}V input, {volts}V {ma}mA output, {iso}VDC isolation test (60s), SIP-8"
            )
        };
        let kind = if dual { "dual" } else { "single" };
        let mark = if family.lists_standard {
            STANDARD_KEYWORD
        } else {
            ""
        };
        Self {
            name: format!("{}{input}{output}{}", family.prefix, family.suffix),
            dual,
            sheet: family.sheet,
            stem: family.stem,
            desc,
            keys: format!("Traco isolated dc-dc regulated remote {kind}{mark}"),
        }
    }
}

const WIDE: &[Input] = &[("12", "4.5-18"), ("24", "9-36"), ("48", "18-75")];
const WIDE_24_48: &[Input] = &[("24", "9-36"), ("48", "18-75")];
const ULTRA: &[Input] = &[("24", "9-75")];
const TMR2_IN: &[Input] = &[
    ("05", "4.5-9"),
    ("12", "9-18"),
    ("24", "18-36"),
    ("48", "36-75"),
];

const TEC2_OUT: &[Output] = &[
    ("10", "3.3", 500),
    ("11", "5", 400),
    ("12", "12", 167),
    ("13", "15", 134),
    ("15", "24", 83),
    ("19", "9", 222),
    ("21", "5", 200),
    ("22", "12", 83),
    ("23", "15", 67),
];
const TEC3_OUT: &[Output] = &[
    ("10", "3.3", 700),
    ("11", "5", 600),
    ("12", "12", 250),
    ("13", "15", 200),
    ("21", "5", 300),
    ("22", "12", 125),
    ("23", "15", 100),
];
const TEC6_OUT: &[Output] = &[
    ("10", "3.3", 1800),
    ("11", "5", 1200),
    ("12", "12", 500),
    ("13", "15", 400),
    ("15", "24", 250),
    ("19", "9", 666),
    ("21", "5", 600),
    ("22", "12", 250),
    ("23", "15", 200),
];
const TMR2_OUT: &[Output] = &[
    ("10", "3.3", 500),
    ("11", "5", 400),
    ("12", "12", 167),
    ("21", "5", 200),
    ("22", "12", 83),
    ("23", "15", 67),
];
const TMR4_OUT: &[Output] = &[
    ("11", "5", 800),
    ("12", "12", 333),
    ("13", "15", 266),
    ("15", "24", 166),
    ("22", "12", 166),
    ("23", "15", 133),
];
const TMR8_OUT: &[Output] = &[
    ("11", "5", 1600),
    ("12", "12", 665),
    ("13", "15", 535),
    ("15", "24", 335),
    ("22", "12", 335),
    ("23", "15", 265),
];
const TMR10_OUT: &[Output] = &[
    ("11", "5.1", 2000),
    ("12", "12", 833),
    ("13", "15", 666),
    ("15", "24", 416),
    ("22", "12", 416),
    ("23", "15", 333),
];

static FAMILIES: [Family; 7] = [
    // TEC2WI states design intent only and is explicitly not certified
    Family {
        prefix: "TEC2-",
        suffix: "WI",
        watts: 2,
        iso: 1600,
        lists_standard: false,
        sheet: "https://www.tracopower.com/tec2wi-datasheet",
        stem: TEC2_FP,
        inputs: WIDE,
        outputs: TEC2_OUT,
    },
    Family {
        prefix: "TEC3-",
        suffix: "UI",
        watts: 3,
        iso: 2000,
        lists_standard: true,
        sheet: "https://www.tracopower.com/tec3ui-datasheet",
        stem: TEC3_FP,
        inputs: ULTRA,
        outputs: TEC3_OUT,
    },
    Family {
        prefix: "TEC6-",
        suffix: "UI",
        watts: 6,
        iso: 1600,
        lists_standard: true,
        sheet: "https://www.tracopower.com/tec6ui-datasheet",
        stem: TEC3_FP,
        inputs: ULTRA,
        outputs: TEC6_OUT,
    },
    Family {
        prefix: "TMR-",
        suffix: "",
        watts: 2,
        iso: 1600,
        lists_standard: true,
        sheet: "https://www.tracopower.com/tmr2-datasheet",
        stem: TEC2_FP,
        inputs: TMR2_IN,
        outputs: TMR2_OUT,
    },
    Family {
        prefix: "TMR4-",
        suffix: "WI",
        watts: 4,
        iso: 1600,
        lists_standard: true,
        sheet: "https://www.tracopower.com/tmr4wi-datasheet",
        stem: TMR4_FP,
        inputs: WIDE_24_48,
        outputs: TMR4_OUT,
    },
    Family {
        prefix: "TMR8-",
        suffix: "WI",
        watts: 8,
        iso: 1500,
        lists_standard: true,
        sheet: "https://www.tracopower.com/tmr8wi-datasheet",
        stem: TMR8_FP,
        inputs: WIDE,
        outputs: TMR8_OUT,
    },
    Family {
        prefix: "TMR10-",
        suffix: "WI",
        watts: 10,
        iso: 1500,
        lists_standard: true,
        sheet: "https://www.tracopower.com/tmr10wi-datasheet",
        stem: TMR8_FP,
        inputs: WIDE,
        outputs: TMR10_OUT,
    },
];

fn rows() -> Vec<Row> {
    let mut rows = Vec::with_capacity(TOTAL);
    for family in &FAMILIES {
        for &input in family.inputs {
            for &output in family.outputs {
                rows.push(Row::new(family, input, output));
            }
        }
    }
    rows
}

#[test]
fn traco_isolated_converters_follow_family_datasheets() -> Result<(), String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Converter_DCDC_Isolated.kicad_sym");
    let items = files::load(&path, None)?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("traco.tsm");
    let rows = rows();
    assert_eq!(rows.len(), TOTAL);
    let mut names = std::collections::HashSet::new();
    for row in &rows {
        assert!(
            names.insert(row.name.as_str()),
            "{} is expected twice",
            row.name
        );
    }
    for row in &rows {
        let name = row.name.as_str();
        let mut matches = items.iter().filter(|item| item.name == name);
        let item = matches.next().ok_or_else(|| format!("{name} is missing"))?;
        assert!(matches.next().is_none(), "{name} appears twice");
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(format!("{name} is not a symbol"));
        };
        let footprint = format!("{LIBRARY}:{}", row.stem);
        assert_eq!(symbol.field("Reference"), "U", "{name}");
        assert_eq!(symbol.field("Value"), name, "{name}");
        assert_eq!(symbol.field("Footprint"), footprint.as_str(), "{name}");
        assert_eq!(symbol.field("Datasheet"), row.sheet, "{name}");
        assert_eq!(symbol.field("Description"), row.desc.as_str(), "{name}");
        assert_eq!(symbol.field("ki_keywords"), row.keys.as_str(), "{name}");
        assert_eq!(symbol.field("ki_fp_filters"), row.stem, "{name}");
        check_wiring(item, row.dual, &saved)?;
        let filters = FootprintFilters::parse(symbol.field("ki_fp_filters"))
            .map_err(|why| format!("{name}: {why}"))?;
        assert!(
            filters.matches(LIBRARY, row.stem),
            "{name}: default footprint"
        );
        for candidate in [
            TEC2_FP,
            TEC3_FP,
            TMR4_FP,
            TMR8_FP,
            "Converter_DCDC_TRACO_TMR2-xxxxWI_THT",
            "Converter_DCDC_TRACO_TMR10-24xxWIR_48xxWIR_72xxWIR_THT",
            &format!("{}_extra", row.stem),
        ] {
            if candidate == row.stem {
                continue;
            }
            assert!(!filters.matches(LIBRARY, candidate), "{name}: {candidate}");
        }
    }
    for item in &items {
        let name: &str = &item.name;
        if FAMILIES.iter().any(|family| family.owns(name)) {
            assert!(names.contains(&name), "{name} is not in the family tables");
        }
    }
    Ok(())
}
