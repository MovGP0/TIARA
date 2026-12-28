//! MEAN WELL IRM and MFM AC-DC modules with the IEC 60617 rectifier
//! alternative, checked against the ratings tables in their datasheets.

use std::collections::BTreeSet;

use tiara_parts::drawing::{Drawing, Fill, Geometry, Graphic};

use super::enabled_ldo::{Pin, import};
use super::wiring::verify_wired_styles;
use super::*;

const LIBRARY: &str = "Converter_ACDC";
const COUNT: usize = 54;
const SMD_COUNT: usize = 12;
const PITCH: i32 = 2_540_000;
const MARK: i32 = 1_440_000;
const STROKE: i32 = 152_400;

type Nm = [i32; 2];

/// Output volts, current and watts as printed in the selection table.
type Out = (&'static str, &'static str, &'static str);

const fn ac(number: &'static str, name: &'static str) -> Pin {
    (number, name, "power_in", false)
}

const fn dc(number: &'static str, name: &'static str) -> Pin {
    (number, name, "power_out", false)
}

const fn nc(number: &'static str) -> Pin {
    (number, "NC", "no_connect", true)
}

/// Neutral on pad 1 as in IRM-02, IRM-05, IRM-10 and MFM-10.
const NEUTRAL_FIRST: &[Pin] = &[
    ac("1", "AC/N"),
    ac("2", "AC/L"),
    dc("3", "-Vo"),
    dc("4", "+Vo"),
];

/// Line on pad 1 as in IRM-20 and MFM-15.
const LINE_FIRST: &[Pin] = &[
    ac("1", "AC/L"),
    ac("2", "AC/N"),
    dc("3", "-Vo"),
    dc("4", "+Vo"),
];

const IRM60_PINS: &[Pin] = &[
    ac("1", "AC/L"),
    ac("2", "AC/N"),
    dc("3", "+Vout"),
    dc("4", "-Vout"),
];

/// Every unused SMD pad is a hidden no-connect beside the four leads.
const IRM02_SMD: &[Pin] = &[
    ac("1", "AC/L"),
    nc("3"),
    nc("5"),
    nc("9"),
    nc("10"),
    nc("11"),
    dc("12", "+Vo"),
    dc("13", "-Vo"),
    nc("14"),
    nc("15"),
    nc("16"),
    nc("20"),
    nc("22"),
    ac("24", "AC/N"),
];

/// The THT module keeps only its original hidden pad 5.
const IRM03_THT: &[Pin] = &[
    ac("1", "AC/L"),
    ac("3", "AC/N"),
    nc("5"),
    dc("14", "-Vo"),
    dc("16", "+Vo"),
];

const IRM03_SMD: &[Pin] = &[
    ac("1", "AC/L"),
    ac("3", "AC/N"),
    nc("5"),
    nc("10"),
    nc("11"),
    nc("12"),
    nc("13"),
    dc("14", "-Vo"),
    nc("15"),
    dc("16", "+Vo"),
    nc("17"),
    nc("22"),
    nc("24"),
    nc("26"),
];

const IRM02_OUT: &[Out] = &[
    ("12", "167mA", "2"),
    ("15", "133mA", "2"),
    ("24", "83mA", "2"),
    ("3.3", "600mA", "2"),
    ("5", "400mA", "2"),
    ("9", "222mA", "2"),
];

const IRM03_OUT: &[Out] = &[
    ("12", "250mA", "3"),
    ("15", "200mA", "3"),
    ("24", "125mA", "3"),
    ("3.3", "900mA", "3"),
    ("5", "600mA", "3"),
    ("9", "333mA", "3"),
];

const IRM05_OUT: &[Out] = &[
    ("12", "420mA", "5.04"),
    ("15", "330mA", "4.95"),
    ("24", "230mA", "5.52"),
    ("3.3", "1.25A", "4.125"),
    ("5", "1A", "5"),
];

const IRM10_OUT: &[Out] = &[
    ("12", "850mA", "10.2"),
    ("15", "670mA", "10.05"),
    ("24", "420mA", "10.08"),
    ("3.3", "2.5A", "8.25"),
    ("5", "2A", "10"),
];

const IRM20_OUT: &[Out] = &[
    ("12", "1.8A", "21.6"),
    ("15", "1.4A", "21"),
    ("24", "900mA", "21.6"),
    ("3.3", "4.5A", "14.85"),
    ("5", "4A", "20"),
];

const IRM60_OUT: &[Out] = &[
    ("12", "5A", "60"),
    ("15", "4A", "60"),
    ("24", "2.5A", "60"),
    ("48", "1.25A", "60"),
    ("5", "10A", "50"),
];

const MFM10_OUT: &[Out] = &[
    ("12", "850mA", "10.2"),
    ("15", "670mA", "10"),
    ("24", "420mA", "10"),
    ("3.3", "2.5A", "8.3"),
    ("5", "2A", "10"),
];

const MFM15_OUT: &[Out] = &[
    ("12", "1.25A", "15"),
    ("15", "1A", "15"),
    ("24", "630mA", "15.1"),
    ("3.3", "3.5A", "11.6"),
    ("5", "3A", "15"),
];

const NARROW_MAINS: &str = "85-305VAC 47-63Hz or 120-430VDC";
const WIDE_MAINS: &str = "85-305VAC 47-440Hz or 120-430VDC";
const AC_ONLY: &str = "85-305VAC 47-440Hz";
const MEDICAL_MAINS: &str = "80-264VAC 47-440Hz or 113-370VDC";

struct Series {
    code: &'static str,
    input: &'static str,
    medical: bool,
    tht: &'static [Pin],
    smd: Option<&'static [Pin]>,
    outputs: &'static [Out],
}

const SERIES: &[Series] = &[
    Series {
        code: "IRM-02",
        input: NARROW_MAINS,
        medical: false,
        tht: NEUTRAL_FIRST,
        smd: Some(IRM02_SMD),
        outputs: IRM02_OUT,
    },
    Series {
        code: "IRM-03",
        input: NARROW_MAINS,
        medical: false,
        tht: IRM03_THT,
        smd: Some(IRM03_SMD),
        outputs: IRM03_OUT,
    },
    Series {
        code: "IRM-05",
        input: WIDE_MAINS,
        medical: false,
        tht: NEUTRAL_FIRST,
        smd: None,
        outputs: IRM05_OUT,
    },
    Series {
        code: "IRM-10",
        input: WIDE_MAINS,
        medical: false,
        tht: NEUTRAL_FIRST,
        smd: None,
        outputs: IRM10_OUT,
    },
    Series {
        code: "IRM-20",
        input: WIDE_MAINS,
        medical: false,
        tht: LINE_FIRST,
        smd: None,
        outputs: IRM20_OUT,
    },
    Series {
        code: "IRM-60",
        input: AC_ONLY,
        medical: false,
        tht: IRM60_PINS,
        smd: None,
        outputs: IRM60_OUT,
    },
    Series {
        code: "MFM-10",
        input: MEDICAL_MAINS,
        medical: true,
        tht: NEUTRAL_FIRST,
        smd: None,
        outputs: MFM10_OUT,
    },
    Series {
        code: "MFM-15",
        input: MEDICAL_MAINS,
        medical: true,
        tht: LINE_FIRST,
        smd: None,
        outputs: MFM15_OUT,
    },
];

const COUNTS: &[(&str, usize)] = &[
    ("IRM-02-", 12),
    ("IRM-03-", 12),
    ("IRM-05-", 5),
    ("IRM-10-", 5),
    ("IRM-20-", 5),
    ("IRM-60-", 5),
    ("MFM-10-", 5),
    ("MFM-15-", 5),
];

/// IEC 60617 rectifier marker with a diagonal, two AC arcs and DC strokes.
const MARK_BOX: [Nm; 2] = [[-MARK, MARK], [MARK, -MARK]];

static MARK_LINES: [[Nm; 2]; 4] = [
    [[-MARK, -MARK], [MARK, MARK]],
    [[100_000, -450_000], [1_100_000, -450_000]],
    [[100_000, -850_000], [420_000, -850_000]],
    [[780_000, -850_000], [1_100_000, -850_000]],
];

const MARK_ARCS: [[Nm; 3]; 2] = [
    [
        [-1_100_000, 650_000],
        [-850_000, 900_000],
        [-600_000, 650_000],
    ],
    [
        [-600_000, 650_000],
        [-350_000, 400_000],
        [-100_000, 650_000],
    ],
];

struct Spec {
    name: String,
    code: &'static str,
    mount: &'static str,
    pins: &'static [Pin],
    description: String,
    keywords: String,
}

fn spec(series: &Series, out: Out, mount: &'static str, pins: &'static [Pin]) -> Spec {
    let (volts, current, watts) = out;
    let code = series.code;
    let input = series.input;
    let suffix = if mount == "SMD" { "S" } else { "" };
    let (kind, withstand, class) = if series.medical {
        ("isolated medical", "4kVAC", " medical 2xMOPP")
    } else {
        ("isolated", "4.2kVAC", "")
    };
    let rating = format!("{volts}V {current} {watts}W");
    Spec {
        name: format!("{code}-{volts}{suffix}"),
        code,
        mount,
        pins,
        description: format!(
            "Mean Well {kind} AC-DC module, {input} input, {rating} output, \
             {withstand} input-output withstand, {mount}"
        ),
        keywords: format!(
            "MeanWell {code} AC-DC isolated{class} power supply module {rating} {mount}"
        ),
    }
}

fn specs() -> Vec<Spec> {
    let mut all = Vec::new();
    for series in SERIES {
        for &out in series.outputs {
            all.push(spec(series, out, "THT", series.tht));
            if let Some(pins) = series.smd {
                all.push(spec(series, out, "SMD", pins));
            }
        }
    }
    all
}

fn in_scope(name: &str) -> bool {
    name.starts_with("IRM-") || name.starts_with("MFM-")
}

fn amps(code: &str, current: &str) -> Result<f64, String> {
    let (digits, scale) = match (current.strip_suffix("mA"), current.strip_suffix('A')) {
        (Some(digits), _) => (digits, 1000.0),
        (None, Some(digits)) => (digits, 1.0),
        (None, None) => return Err(format!("{code} {current} has no unit")),
    };
    digits
        .parse::<f64>()
        .map(|value| value / scale)
        .map_err(|error| format!("{code} {current} {error}"))
}

// The printed wattage is the rated voltage times the rated current, rounded.
fn check_power(code: &str, out: Out) -> Result<(), String> {
    let (volts, current, watts) = out;
    let number = |text: &str| {
        text.parse::<f64>()
            .map_err(|error| format!("{code} {text} {error}"))
    };
    let product = number(volts)? * amps(code, current)?;
    let rated = number(watts)?;
    assert!(
        (product - rated).abs() <= rated / 50.0,
        "{code} {volts}V {current} {watts}W"
    );
    Ok(())
}

fn check_matrix(specs: &[Spec], names: &BTreeSet<&str>) -> Result<(), String> {
    assert_eq!(names.len(), specs.len(), "duplicate Mean Well AC-DC rows");
    assert_eq!(names.len(), COUNT, "Mean Well AC-DC rows");
    assert!(
        names.iter().all(|name| in_scope(name)),
        "Mean Well AC-DC row outside scope"
    );
    for &(prefix, count) in COUNTS {
        let found = names.iter().filter(|name| name.starts_with(prefix)).count();
        assert_eq!(found, count, "{prefix} rows");
    }
    let smd = specs.iter().filter(|spec| spec.mount == "SMD").count();
    assert_eq!(smd, SMD_COUNT, "SMD rows");
    for series in SERIES {
        for &out in series.outputs {
            check_power(series.code, out)?;
        }
    }
    Ok(())
}

fn find<'a>(items: &'a [Item], name: &str) -> Result<&'a Item, String> {
    let mut matches = items.iter().filter(|item| item.name == name);
    let item = matches.next().ok_or_else(|| format!("{name} is missing"))?;
    if matches.next().is_some() {
        return Err(format!("{name} appears twice"));
    }
    Ok(item)
}

fn check_spec(items: &[Item], spec: &Spec, saved: &Path) -> Result<(), String> {
    let name = spec.name.as_str();
    let item = find(items, name)?;
    let Asset::Symbol(symbol) = &item.asset else {
        return Err(format!("{name} is not a symbol"));
    };
    let code = spec.code;
    let mount = spec.mount;
    let footprint = format!("{LIBRARY}:{LIBRARY}_MeanWell_{code}-xx_{mount}");
    let sheet = format!("https://www.meanwell.com/Upload/PDF/{code}/{code}-SPEC.PDF");
    let filters = format!(
        "Converter*ACDC*MeanWell*{}*{mount}*",
        code.replace('-', "*")
    );
    let expected = [
        ("Reference", "U"),
        ("Value", name),
        ("Footprint", footprint.as_str()),
        ("Datasheet", sheet.as_str()),
        ("Description", spec.description.as_str()),
        ("ki_keywords", spec.keywords.as_str()),
        ("ki_fp_filters", filters.as_str()),
    ];
    for (field, value) in expected {
        assert_eq!(symbol.field(field), value, "{name} {field}");
    }
    import(item, spec.pins)?;
    let drawing = verify_wired_styles(item, 1, saved)?;
    check_pins(name, spec.pins, &drawing)?;
    check_marker(name, &drawing)
}

fn slot(name: &str) -> Option<(i32, i32)> {
    match name {
        "AC/L" => Some((-4, 1)),
        "AC/N" => Some((-4, -1)),
        "+Vo" | "+Vout" => Some((4, 1)),
        "-Vo" | "-Vout" => Some((4, -1)),
        _ => None,
    }
}

fn check_pins(name: &str, pins: &[Pin], drawing: &Drawing) -> Result<(), String> {
    let visible: BTreeSet<&str> = pins.iter().filter(|pin| !pin.3).map(|pin| pin.0).collect();
    let drawn: BTreeSet<&str> = drawing.pins.iter().map(|pin| pin.number.as_str()).collect();
    assert_eq!(drawing.pins.len(), 4, "{name} visible pins");
    assert_eq!(drawn, visible, "{name} visible pads");
    for terminal in &drawing.pins {
        let number = terminal.number.as_str();
        let label = pins
            .iter()
            .find(|pin| pin.0 == number)
            .map(|pin| pin.1)
            .ok_or_else(|| format!("{name} unexpected pad {number}"))?;
        let (col, row) = slot(label).ok_or_else(|| format!("{name} unexpected pin {label}"))?;
        assert_eq!(
            terminal.position_nm,
            [col * PITCH, row * PITCH],
            "{name} pad {number}"
        );
        assert_eq!(
            terminal.angle,
            if col < 0 { 0 } else { 180 },
            "{name} pad {number}"
        );
        assert_eq!(terminal.length_nm, PITCH, "{name} pad {number}");
    }
    Ok(())
}

#[derive(Default)]
struct Shapes<'a> {
    boxes: Vec<[Nm; 2]>,
    lines: Vec<&'a [Nm]>,
    arcs: Vec<[Nm; 3]>,
}

// Every marker primitive is a thin open stroke without fill.
fn shapes<'a>(name: &str, graphics: &'a [Graphic]) -> Result<Shapes<'a>, String> {
    let mut found = Shapes::default();
    for graphic in graphics {
        let marked = match &graphic.geometry {
            Geometry::Rectangle { start, end } => {
                found.boxes.push([*start, *end]);
                [*start, *end] == MARK_BOX
            }
            Geometry::Polyline { points } => {
                found.lines.push(points.as_slice());
                true
            }
            Geometry::Arc { start, mid, end } => {
                found.arcs.push([*start, *mid, *end]);
                true
            }
            _ => return Err(format!("{name} unexpected graphic")),
        };
        if marked {
            assert_eq!(graphic.stroke.width_nm, STROKE, "{name} marker stroke");
            assert_eq!(graphic.fill, Fill::None, "{name} marker fill");
        }
    }
    Ok(found)
}

// The body lies between the pin columns and surrounds the marker.
fn encloses(rect: [Nm; 2]) -> bool {
    let [[x0, y0], [x1, y1]] = rect;
    let (left, right) = (x0.min(x1), x0.max(x1));
    let (bottom, top) = (y0.min(y1), y0.max(y1));
    let inside = left >= -3 * PITCH && right <= 3 * PITCH;
    inside && left < -MARK && right > MARK && bottom < -MARK && top > MARK
}

fn check_marker(name: &str, drawing: &Drawing) -> Result<(), String> {
    let graphics = &drawing.artwork.graphics;
    assert_eq!(graphics.len(), 8, "{name} graphics");
    let mut found = shapes(name, graphics)?;
    assert_eq!(found.boxes.len(), 2, "{name} rectangles");
    assert!(found.boxes.contains(&MARK_BOX), "{name} marker frame");
    let body = found
        .boxes
        .iter()
        .find(|rect| **rect != MARK_BOX)
        .ok_or_else(|| format!("{name} has no body"))?;
    assert!(encloses(*body), "{name} body {body:?}");
    found.lines.sort_unstable();
    let mut lines: Vec<&[Nm]> = MARK_LINES.iter().map(<[Nm; 2]>::as_slice).collect();
    lines.sort_unstable();
    assert_eq!(found.lines, lines, "{name} marker strokes");
    found.arcs.sort_unstable();
    let mut arcs = MARK_ARCS;
    arcs.sort_unstable();
    assert_eq!(found.arcs, arcs, "{name} marker arcs");
    Ok(())
}

fn check_owned(items: &[Item], names: &BTreeSet<&str>) {
    let mut owned = 0;
    for item in items {
        let name = item.name.as_str();
        if in_scope(name) {
            assert!(names.contains(name), "{name} is not in the series tables");
            owned += 1;
        }
    }
    assert_eq!(owned, COUNT, "IRM and MFM records");
}

#[test]
fn meanwell_ac_matrix_is_complete() -> Result<(), String> {
    let specs = specs();
    let names: BTreeSet<&str> = specs.iter().map(|spec| spec.name.as_str()).collect();
    check_matrix(&specs, &names)?;
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Converter_ACDC.kicad_sym");
    let items = files::load(&path, None)?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("meanwell_ac.tsm");
    for spec in &specs {
        check_spec(&items, spec, &saved)?;
    }
    check_owned(&items, &names);
    Ok(())
}
