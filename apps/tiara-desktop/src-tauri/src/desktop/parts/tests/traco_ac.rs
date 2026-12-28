//! Traco Power TMF, TMG, TMLM, TMPS, TMPW and TPP-15 AC-DC modules with the
//! IEC 60617 rectifier alternative, checked against their datasheet ratings.

use std::collections::BTreeSet;

use tiara_parts::drawing::Drawing;

use super::acdc::check_marker;
use super::enabled_ldo::{Pin, import};
use super::wiring::verify_wired_styles;
use super::*;

const LIBRARY: &str = "Converter_ACDC";
const COUNT: usize = 76;
const PITCH: i32 = 2_540_000;
const UP: i32 = 1;
const MID: i32 = 0;
const DOWN: i32 = -1;
const MEDICAL: &str = "medical ";
const INDUSTRIAL: &str = "industrial ";

/// Family prefixes and the number of orderable modules in each.
const SCOPE: &[(&str, usize)] = &[
    ("TMF", 16),
    ("TMG", 8),
    ("TMLM", 23),
    ("TMPS", 6),
    ("TMPW", 15),
    ("TPP-15-", 8),
];

/// Order code suffix and the output rating as printed in the selection table.
type Out = (&'static str, &'static str);

/// Side and row of a visible endpoint in pitches.
type Grid = [i32; 2];

/// A raw pin record with its visible endpoint, absent for hidden pads.
struct Lead {
    pin: Pin,
    at: Option<Grid>,
}

impl Lead {
    const fn number(&self) -> &'static str {
        let (number, ..) = self.pin;
        number
    }
}

const fn ac(number: &'static str, name: &'static str, row: i32) -> Lead {
    Lead {
        pin: (number, name, "power_in", false),
        at: Some([-1, row]),
    }
}

const fn dc(number: &'static str, name: &'static str, row: i32) -> Lead {
    Lead {
        pin: (number, name, "power_out", false),
        at: Some([1, row]),
    }
}

const fn trim(number: &'static str) -> Lead {
    Lead {
        pin: (number, "Trim", "passive", false),
        at: Some([1, MID]),
    }
}

const fn nc(number: &'static str) -> Lead {
    Lead {
        pin: (number, "NC", "no_connect", true),
        at: None,
    }
}

/// Line on pad 1 as in TMF05 and TMG15.
const TMF05_LEADS: &[Lead] = &[
    ac("1", "AC(L)", UP),
    ac("2", "AC(N)", DOWN),
    dc("3", "-Vout", DOWN),
    dc("4", "+Vout", UP),
];

/// Neutral on pad 1 and the positive output on pad 3 as in TMF10 and TMG07.
const TMF10_LEADS: &[Lead] = &[
    ac("1", "AC(N)", DOWN),
    ac("2", "AC(L)", UP),
    dc("3", "+Vout", UP),
    dc("4", "-Vout", DOWN),
];

/// Neutral on pad 1 and the negative output on pad 3 as in TMF20 and TMPW50.
const NEUTRAL_FIRST: &[Lead] = &[
    ac("1", "AC(N)", DOWN),
    ac("2", "AC(L)", UP),
    dc("3", "-Vout", DOWN),
    dc("4", "+Vout", UP),
];

/// The TMF30 positive output sits on pad 5.
const TMF30_LEADS: &[Lead] = &[
    ac("1", "AC(N)", DOWN),
    ac("2", "AC(L)", UP),
    dc("3", "-Vout", DOWN),
    dc("5", "+Vout", UP),
];

/// Single outputs gain hidden no-connects on the empty pads 1, 4 and 7.
const TMLM04_SINGLE: &[Lead] = &[
    nc("1"),
    dc("2", "Vout+", UP),
    dc("3", "Vout-", DOWN),
    nc("4"),
    ac("5", "AC(L)", UP),
    ac("6", "AC(N)", DOWN),
    nc("7"),
];

/// Dual outputs gain hidden no-connects on the empty pads 1 and 7.
const TMLM04_DUAL: &[Lead] = &[
    nc("1"),
    dc("2", "Vout1", UP),
    dc("3", "Common", MID),
    dc("4", "Vout2", DOWN),
    ac("5", "AC(L)", UP),
    ac("6", "AC(N)", DOWN),
    nc("7"),
];

/// TMLM05 and TMLM10 take neutral on the upper pad 3 and line on the lower pad 4.
const TMLM05_LEADS: &[Lead] = &[
    dc("1", "Vout-", DOWN),
    dc("2", "Vout+", UP),
    ac("3", "AC(N)", UP),
    ac("4", "AC(L)", DOWN),
];

/// TMLM20 takes line on the upper pad 3 and neutral on the lower pad 4.
const TMLM20_LEADS: &[Lead] = &[
    dc("1", "Vout-", DOWN),
    dc("2", "Vout+", UP),
    ac("3", "AC(L)", UP),
    ac("4", "AC(N)", DOWN),
];

const TMPS03_LEADS: &[Lead] = &[
    ac("1", "AC(N)", DOWN),
    ac("2", "AC(L)", UP),
    nc("3"),
    dc("4", "-Vout", DOWN),
    dc("5", "+Vout", UP),
];

const TMPW10_LEADS: &[Lead] = &[
    dc("1", "+Vout", UP),
    dc("2", "-Vout", DOWN),
    ac("3", "AC(L)", UP),
    ac("4", "AC(N)", DOWN),
    nc("5"),
];

const TMPW25_LEADS: &[Lead] = &[
    ac("1", "AC(L)", UP),
    ac("2", "AC(N)", DOWN),
    dc("3", "+Vout", UP),
    dc("4", "-Vout", DOWN),
];

const TMPW5_LEADS: &[Lead] = &[
    nc("1"),
    dc("2", "+Vout", UP),
    dc("3", "-Vout", DOWN),
    ac("4", "AC(L)", UP),
    ac("5", "AC(N)", DOWN),
];

const TPP15_LEADS: &[Lead] = &[
    ac("1", "AC/N", DOWN),
    ac("2", "AC/L", UP),
    trim("3"),
    dc("4", "-Vo", DOWN),
    dc("5", "+Vo", UP),
];

const TMF05_OUT: &[Out] = &[
    ("105", "5V 1000mA 5W"),
    ("112", "12V 417mA 5W"),
    ("115", "15V 333mA 5W"),
    ("124", "24V 208mA 5W"),
];

const TMF10_OUT: &[Out] = &[
    ("105", "5V 2000mA 10W"),
    ("112", "12V 833mA 10W"),
    ("115", "15V 666mA 10W"),
    ("124", "24V 417mA 10W"),
];

const TMF20_OUT: &[Out] = &[
    ("105", "5V 3600mA 18W"),
    ("112", "12V 1667mA 20W"),
    ("115", "15V 1333mA 20W"),
    ("124", "24V 833mA 20W"),
];

const TMF30_OUT: &[Out] = &[
    ("105", "5V 5000mA 25W"),
    ("112", "12V 2500mA 30W"),
    ("115", "15V 2000mA 30W"),
    ("124", "24V 1250mA 30W"),
];

const TMG07_OUT: &[Out] = &[
    ("105", "5V 1260mA 6.3W"),
    ("112", "12V 583mA 7W"),
    ("115", "15V 466mA 7W"),
    ("124", "24V 292mA 7W"),
];

const TMG15_OUT: &[Out] = &[
    ("105", "5V 2700mA 13.5W"),
    ("112", "12V 1250mA 15W"),
    ("115", "15V 1000mA 15W"),
    ("124", "24V 625mA 15W"),
];

const TMLM04_OUT: &[Out] = &[
    ("103", "3.3V 1200mA 4W"),
    ("105", "5V 800mA 4W"),
    ("109", "9V 444mA 4W"),
    ("112", "12V 333mA 4W"),
    ("115", "15V 267mA 4W"),
    ("124", "24V 167mA 4W"),
];

const TMLM04_DUAL_OUT: &[Out] = &[
    ("225", "12V 250mA + 5V 120mA 3.6W"),
    ("253", "5V 600mA + 3.3V 150mA 3.5W"),
];

const TMLM05_OUT: &[Out] = &[
    ("103", "3.3V 1250mA 4.1W"),
    ("105", "5V 1000mA 5W"),
    ("112", "12V 420mA 5W"),
    ("115", "15V 333mA 5W"),
    ("124", "24V 230mA 5.5W"),
];

const TMLM10_OUT: &[Out] = &[
    ("103", "3.3V 2500mA 8.2W"),
    ("105", "5V 2000mA 10W"),
    ("112", "12V 833mA 10W"),
    ("115", "15V 667mA 10W"),
    ("124", "24V 417mA 10W"),
];

const TMLM20_OUT: &[Out] = &[
    ("103", "3.3V 3600mA 12W"),
    ("105", "5V 3600mA 18W"),
    ("112", "12V 1660mA 20W"),
    ("115", "15V 1330mA 20W"),
    ("124", "24V 833mA 20W"),
];

const TMPS03_OUT: &[Out] = &[
    ("103", "3.3V 900mA 3W"),
    ("105", "5V 600mA 3W"),
    ("109", "9V 333mA 3W"),
    ("112", "12V 250mA 3W"),
    ("115", "15V 200mA 3W"),
    ("124", "24V 125mA 3W"),
];

const TMPW10_OUT: &[Out] = &[
    ("105", "5V 2000mA 10W"),
    ("112", "12V 833mA 10W"),
    ("115", "15V 667mA 10W"),
    ("124", "24V 417mA 10W"),
];

const TMPW25_OUT: &[Out] = &[
    ("105", "5.1V 3922mA 20W"),
    ("112", "12V 2083mA 25W"),
    ("115", "15V 1666mA 25W"),
    ("124", "24V 1042mA 25W"),
];

const TMPW5_OUT: &[Out] = &[
    ("103", "3.3V 1515mA 5W"),
    ("105", "5V 1000mA 5W"),
    ("112", "12V 420mA 5W"),
    ("124", "24V 210mA 5W"),
];

const TMPW50_OUT: &[Out] = &[
    ("112", "12V 4167mA 50W"),
    ("115", "15V 3333mA 50W"),
    ("124", "24V 2083mA 50W"),
];

const TPP15_OUT: &[Out] = &[
    ("103-D", "3.3V 4000mA 13.2W"),
    ("105-D", "5V 3000mA 15W"),
    ("109-D", "9V 1670mA 15W"),
    ("112-D", "12V 1250mA 15W"),
    ("115-D", "15V 1000mA 15W"),
    ("124-D", "24V 625mA 15W"),
    ("136-D", "36V 417mA 15W"),
    ("148-D", "48V 313mA 15W"),
];

const LINE_DC: &str = "90-264VAC 47-440Hz or 120-370VDC (+ on L), DC uncertified";
const PLAIN_DC: &str = "90-264VAC 47-440Hz or 120-370VDC, DC uncertified";
const NEUTRAL_DC: &str = "90-264VAC 47-440Hz or 120-370VDC (+ on N), DC uncertified";
const FUSED: &str = "90-264VAC 47-440Hz or 120-370VDC, external fuse required";
const LOW_FREQUENCY: &str = "85-264VAC 47-63Hz or 120-370VDC, DC uncertified";
const WIDE_NEUTRAL: &str = "90-305VAC 47-440Hz or 100-430VDC (+ on N), no DC under 60335-1";
const WIDE: &str = "90-305VAC 47-440Hz or 100-430VDC, no DC under 60335-1";
const TPP_MAINS: &str = "85-264VAC 47-440Hz or 120-370VDC (+ on L), external DC fuse required";

#[derive(Clone, Copy)]
enum Note {
    Plain,
    Dual,
    EndOfLife,
    Trim,
}

impl Note {
    /// Text after the rating, after the isolation test and after the keywords.
    const fn text(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::Plain => ("", "", ""),
            Self::Dual => (", 25% minimum load", "", " dual"),
            Self::EndOfLife => ("", ", end of life", " EOL"),
            Self::Trim => (", adjustable", "", " trim"),
        }
    }
}

struct Series {
    prefix: &'static str,
    family: &'static str,
    kind: &'static str,
    mains: &'static str,
    test: &'static str,
    note: Note,
    footprint: &'static str,
    filter: &'static str,
    sheet: &'static str,
    leads: &'static [Lead],
    outputs: &'static [Out],
}

impl Series {
    /// Pin columns sit four pitches out and five for the dual outputs.
    const fn reach(&self) -> i32 {
        if matches!(self.note, Note::Dual) {
            5
        } else {
            4
        }
    }
}

const SERIES: &[Series] = &[
    Series {
        prefix: "TMF05",
        family: "TMF05",
        kind: MEDICAL,
        mains: LINE_DC,
        test: "4kVAC",
        note: Note::Plain,
        footprint: "TMF_051xx_THT",
        filter: "TMF*051xx*THT*",
        sheet: "https://www.tracopower.com/products/tmf05.pdf",
        leads: TMF05_LEADS,
        outputs: TMF05_OUT,
    },
    Series {
        prefix: "TMF10",
        family: "TMF10",
        kind: MEDICAL,
        mains: LINE_DC,
        test: "4kVAC",
        note: Note::Plain,
        footprint: "TMF_101xx_THT",
        filter: "TMF*101xx*THT*",
        sheet: "https://www.tracopower.com/products/tmf10.pdf",
        leads: TMF10_LEADS,
        outputs: TMF10_OUT,
    },
    Series {
        prefix: "TMF20",
        family: "TMF20",
        kind: MEDICAL,
        mains: PLAIN_DC,
        test: "4kVAC",
        note: Note::Plain,
        footprint: "TMF_201xx_THT",
        filter: "TMF*201xx*THT*",
        sheet: "https://www.tracopower.com/products/tmf20.pdf",
        leads: NEUTRAL_FIRST,
        outputs: TMF20_OUT,
    },
    Series {
        prefix: "TMF30",
        family: "TMF30",
        kind: MEDICAL,
        mains: PLAIN_DC,
        test: "4kVAC",
        note: Note::Plain,
        footprint: "TMF_301xx_THT",
        filter: "TMF*301xx*THT*",
        sheet: "https://www.tracopower.com/products/tmf30.pdf",
        leads: TMF30_LEADS,
        outputs: TMF30_OUT,
    },
    Series {
        prefix: "TMG07",
        family: "TMG07",
        kind: INDUSTRIAL,
        mains: NEUTRAL_DC,
        test: "3kVAC",
        note: Note::Plain,
        footprint: "TMG_071xx_THT",
        filter: "TMG*071xx*THT*",
        sheet: "https://www.tracopower.com/products/tmg07.pdf",
        leads: TMF10_LEADS,
        outputs: TMG07_OUT,
    },
    Series {
        prefix: "TMG15",
        family: "TMG15",
        kind: INDUSTRIAL,
        mains: NEUTRAL_DC,
        test: "4kVAC",
        note: Note::Plain,
        footprint: "TMG_151xx_THT",
        filter: "TMG*151xx*THT*",
        sheet: "https://www.tracopower.com/products/tmg15.pdf",
        leads: TMF05_LEADS,
        outputs: TMG15_OUT,
    },
    Series {
        prefix: "TMLM04",
        family: "TMLM04",
        kind: "",
        mains: FUSED,
        test: "3kVAC",
        note: Note::Plain,
        footprint: "TMLM-04_THT",
        filter: "TMLM*04*",
        sheet: "https://www.tracopower.com/products/tmlm.pdf",
        leads: TMLM04_SINGLE,
        outputs: TMLM04_OUT,
    },
    Series {
        prefix: "TMLM04",
        family: "TMLM04",
        kind: "",
        mains: FUSED,
        test: "3kVAC",
        note: Note::Dual,
        footprint: "TMLM-04_THT",
        filter: "TMLM*04*",
        sheet: "https://www.tracopower.com/products/tmlm.pdf",
        leads: TMLM04_DUAL,
        outputs: TMLM04_DUAL_OUT,
    },
    Series {
        prefix: "TMLM05",
        family: "TMLM05",
        kind: "",
        mains: FUSED,
        test: "3kVAC",
        note: Note::EndOfLife,
        footprint: "TMLM-05_THT",
        filter: "TMLM*05*",
        sheet: "https://www.tracopower.com/products/tmlm.pdf",
        leads: TMLM05_LEADS,
        outputs: TMLM05_OUT,
    },
    Series {
        prefix: "TMLM10",
        family: "TMLM10",
        kind: "",
        mains: FUSED,
        test: "3kVAC",
        note: Note::EndOfLife,
        footprint: "TMLM-10-20_THT",
        filter: "TMLM*10*",
        sheet: "https://www.tracopower.com/products/tmlm.pdf",
        leads: TMLM05_LEADS,
        outputs: TMLM10_OUT,
    },
    Series {
        prefix: "TMLM20",
        family: "TMLM20",
        kind: "",
        mains: FUSED,
        test: "3kVAC",
        note: Note::Plain,
        footprint: "TMLM-10-20_THT",
        filter: "TMLM*10-20*THT*",
        sheet: "https://www.tracopower.com/products/tmlm.pdf",
        leads: TMLM20_LEADS,
        outputs: TMLM20_OUT,
    },
    Series {
        prefix: "TMPS03-",
        family: "TMPS03",
        kind: "",
        mains: LOW_FREQUENCY,
        test: "3kVAC",
        note: Note::Plain,
        footprint: "TMPS03-1xx_THT",
        filter: "TMPS03*1xx*THT*",
        sheet: "https://www.tracopower.com/products/tmps03.pdf",
        leads: TMPS03_LEADS,
        outputs: TMPS03_OUT,
    },
    Series {
        prefix: "TMPW10-",
        family: "TMPW10",
        kind: "",
        mains: WIDE_NEUTRAL,
        test: "4kVAC",
        note: Note::Plain,
        footprint: "TMPW10_1xx_THT",
        filter: "TMPW10*1xx*THT*",
        sheet: "https://www.tracopower.com/products/tmpw10.pdf",
        leads: TMPW10_LEADS,
        outputs: TMPW10_OUT,
    },
    Series {
        prefix: "TMPW25-",
        family: "TMPW25",
        kind: "",
        mains: WIDE,
        test: "4kVAC",
        note: Note::Plain,
        footprint: "TMPW25_1xx_THT",
        filter: "TMPW25*1xx*THT*",
        sheet: "https://www.tracopower.com/products/tmpw25.pdf",
        leads: TMPW25_LEADS,
        outputs: TMPW25_OUT,
    },
    Series {
        prefix: "TMPW5-",
        family: "TMPW5",
        kind: "",
        mains: WIDE,
        test: "4kVAC",
        note: Note::Plain,
        footprint: "TMPW5-1xx_THT",
        filter: "TMPW5-1xx*THT*",
        sheet: "https://www.tracopower.com/products/tmpw5.pdf",
        leads: TMPW5_LEADS,
        outputs: TMPW5_OUT,
    },
    Series {
        prefix: "TMPW50-",
        family: "TMPW50",
        kind: "",
        mains: WIDE,
        test: "4kVAC",
        note: Note::Plain,
        footprint: "TMPW50-1xx_THT",
        filter: "TMPW50?1xx*THT*",
        sheet: "https://www.tracopower.com/products/tmpw50.pdf",
        leads: NEUTRAL_FIRST,
        outputs: TMPW50_OUT,
    },
    Series {
        prefix: "TPP-15-",
        family: "TPP",
        kind: MEDICAL,
        mains: TPP_MAINS,
        test: "4kVAC",
        note: Note::Trim,
        footprint: "TPP-15-1xx-D_THT",
        filter: "TPP*15*THT*",
        sheet: "https://www.tracopower.com/sites/default/files/products/datasheets/tpp15_d_datasheet.pdf",
        leads: TPP15_LEADS,
        outputs: TPP15_OUT,
    },
];

struct Spec {
    name: String,
    rating: &'static str,
    series: &'static Series,
}

fn specs() -> Vec<Spec> {
    SERIES
        .iter()
        .flat_map(|series| {
            series.outputs.iter().map(move |&(code, rating)| Spec {
                name: format!("{}{code}", series.prefix),
                rating,
                series,
            })
        })
        .collect()
}

fn in_scope(name: &str) -> bool {
    SCOPE.iter().any(|&(prefix, _)| name.starts_with(prefix))
}

fn value(name: &str, text: &str, unit: &str) -> Result<f64, String> {
    text.strip_suffix(unit)
        .ok_or_else(|| format!("{name} {text} lacks {unit}"))?
        .parse::<f64>()
        .map_err(|error| format!("{name} {text} {error}"))
}

// The printed wattage is the sum of each output voltage times its current, rounded.
fn check_rating(name: &str, rating: &str) -> Result<(), String> {
    let (outputs, watts) = rating
        .rsplit_once(' ')
        .ok_or_else(|| format!("{name} {rating} has no wattage"))?;
    let rated = value(name, watts, "W")?;
    let mut product = 0.0;
    for output in outputs.split(" + ") {
        let (volts, current) = output
            .split_once(' ')
            .ok_or_else(|| format!("{name} {output} has no current"))?;
        let power = value(name, volts, "V")? * value(name, current, "mA")? / 1000.0;
        product += power;
    }
    assert!((product - rated).abs() <= rated / 50.0, "{name} {rating}");
    Ok(())
}

fn check_matrix(specs: &[Spec], names: &BTreeSet<&str>) -> Result<(), String> {
    assert_eq!(names.len(), specs.len(), "duplicate Traco AC-DC rows");
    assert_eq!(names.len(), COUNT, "Traco AC-DC rows");
    assert!(
        names.iter().all(|name| in_scope(name)),
        "Traco AC-DC row outside scope"
    );
    for &(prefix, count) in SCOPE {
        let found = names.iter().filter(|name| name.starts_with(prefix)).count();
        assert_eq!(found, count, "{prefix} rows");
    }
    for spec in specs {
        check_rating(&spec.name, spec.rating)?;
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

fn expected(spec: &Spec) -> [(&'static str, String); 6] {
    let Spec {
        name,
        rating,
        series,
    } = spec;
    let (kind, mains, test) = (series.kind, series.mains, series.test);
    let (extra, tail, tag) = series.note.text();
    let family = series.family;
    [
        ("Value", name.clone()),
        (
            "Footprint",
            format!("{LIBRARY}:{LIBRARY}_TRACO_{}", series.footprint),
        ),
        ("Datasheet", series.sheet.to_owned()),
        (
            "Description",
            format!(
                "Traco Power {kind}AC-DC module, {rating} max{extra}, {mains}, \
                 {test} 60s isolation test{tail}"
            ),
        ),
        (
            "ki_keywords",
            format!("Traco {family} {kind}AC-DC isolated power supply {rating}{tag}"),
        ),
        (
            "ki_fp_filters",
            format!("Converter*ACDC*TRACO*{}", series.filter),
        ),
    ]
}

fn check_spec(items: &[Item], spec: &Spec, saved: &Path) -> Result<(), String> {
    let name = spec.name.as_str();
    let item = find(items, name)?;
    let Asset::Symbol(symbol) = &item.asset else {
        return Err(format!("{name} is not a symbol"));
    };
    for (field, value) in expected(spec) {
        assert_eq!(symbol.field(field), value.as_str(), "{name} {field}");
    }
    let series = spec.series;
    let pins: Vec<Pin> = series.leads.iter().map(|lead| lead.pin).collect();
    import(item, &pins)?;
    let drawing = verify_wired_styles(item, 1, saved)?;
    let reach = series.reach();
    check_leads(name, series.leads, reach, &drawing)?;
    check_marker(name, &drawing, (reach - 1) * PITCH)
}

// Visible leads keep their original endpoints, angles and a single pitch length.
fn check_leads(name: &str, leads: &[Lead], reach: i32, drawing: &Drawing) -> Result<(), String> {
    let visible: BTreeSet<&str> = leads
        .iter()
        .filter(|lead| lead.at.is_some())
        .map(Lead::number)
        .collect();
    let drawn: BTreeSet<&str> = drawing.pins.iter().map(|pin| pin.number.as_str()).collect();
    assert_eq!(drawing.pins.len(), visible.len(), "{name} visible pins");
    assert_eq!(drawn, visible, "{name} visible pads");
    for terminal in &drawing.pins {
        let number = terminal.number.as_str();
        let [side, row] = leads
            .iter()
            .find(|lead| lead.number() == number)
            .and_then(|lead| lead.at)
            .ok_or_else(|| format!("{name} unexpected pad {number}"))?;
        let angle = if side < 0 { 0 } else { 180 };
        assert_eq!(
            terminal.position_nm,
            [side * reach * PITCH, row * PITCH],
            "{name} pad {number} endpoint"
        );
        assert_eq!(terminal.angle, angle, "{name} pad {number} angle");
        assert_eq!(terminal.length_nm, PITCH, "{name} pad {number} length");
    }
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
    assert_eq!(owned, COUNT, "Traco AC-DC records");
}

#[test]
fn traco_ac_matrix_is_complete() -> Result<(), String> {
    let specs = specs();
    let names: BTreeSet<&str> = specs.iter().map(|spec| spec.name.as_str()).collect();
    check_matrix(&specs, &names)?;
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Converter_ACDC.kicad_sym");
    let items = files::load(&path, None)?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("traco_ac.tsm");
    for spec in &specs {
        check_spec(&items, spec, &saved)?;
    }
    check_owned(&items, &names);
    Ok(())
}
