//! Every `KiCad` comparator in both drawing styles, including its supply units.
use super::{Asset, Fixture, Path, Point, check_amplifier_wires, files, library_symbol, placement};
use std::collections::BTreeMap;
use tiara_parts::{
    Component, Terminal,
    drawing::{self, Geometry},
};

const STANDARD: u16 = 1;
const IEC: u16 = 2;
const SHORT_NM: i32 = 2_540_000;

/// Zero marks an item shared by all units or styles.
const fn applies(owner: u16, wanted: u16) -> bool {
    owner == 0 || owner == wanted
}

fn unit_pins(component: &Component, unit: u16, style: u16) -> Vec<&Terminal> {
    component
        .pins
        .iter()
        .filter(|pin| applies(pin.unit, unit) && applies(pin.style, style))
        .collect()
}

fn is_output(pin: &Terminal) -> bool {
    matches!(
        pin.electrical.as_str(),
        "open_collector" | "output" | "tri_state"
    )
}

fn comparison(name: &str, pin: &Terminal) -> &'static str {
    // A lone tilde is an empty name in the file format, not an inversion.
    let negated = pin
        .name
        .strip_prefix('~')
        .is_some_and(|rest| !rest.is_empty());
    if negated || name.starts_with("MIC845L") || name.starts_with("ADCMP350") {
        "X < Y"
    } else {
        "X > Y"
    }
}

fn threshold(name: &str) -> &'static str {
    if ["ADCMP350", "ADCMP354", "ADCMP356"]
        .iter()
        .any(|prefix| name.starts_with(prefix))
    {
        "Y = 0.6 V"
    } else if ["MIC845H", "MIC845L", "MIC845N"]
        .iter()
        .any(|prefix| name.starts_with(prefix))
    {
        "Y = 2.55 V"
    } else {
        "Y"
    }
}

fn check_terminals(component: &Component, name: &str, unit: u16) {
    let [standard, iec] = [STANDARD, IEC].map(|style| {
        unit_pins(component, unit, style)
            .into_iter()
            .map(|pin| {
                if pin.electrical == "no_connect" {
                    assert!(pin.hidden, "{name} unit {unit} pad {}", pin.number);
                }
                (
                    pin.number.as_str(),
                    (pin.position_nm, &pin.name, &pin.electrical, pin.hidden),
                )
            })
            .collect::<BTreeMap<_, _>>()
    });
    assert_eq!(standard, iec, "{name} unit {unit} pin roles and contacts");
}

fn is_short(points: &[drawing::Point]) -> bool {
    [0, 1].into_iter().all(|axis| {
        let low = points.iter().map(|point| point[axis]).min();
        let high = points.iter().map(|point| point[axis]).max();
        low.zip(high)
            .is_some_and(|(low, high)| high - low <= SHORT_NM)
    })
}

/// Four sloping sides and a closed outline. A triangle or a box is refused.
fn is_diamond(points: &[drawing::Point]) -> bool {
    points.len() == 5
        && points.first() == points.last()
        && points
            .windows(2)
            .all(|side| side[0][0] != side[1][0] && side[0][1] != side[1][1])
}

fn is_underline(points: &[drawing::Point]) -> bool {
    matches!(points, [from, to] if from[1] == to[1] && from[0] != to[0])
}

fn lies_below(bar: &[drawing::Point], diamond: &[drawing::Point]) -> bool {
    let [from, to] = bar else {
        return false;
    };
    diamond
        .iter()
        .min_by_key(|point| point[1])
        .is_some_and(|tip| {
            from[1] <= tip[1] && (from[0].min(to[0])..=from[0].max(to[0])).contains(&tip[0])
        })
}

fn check_lines(
    context: &str,
    corners: [drawing::Point; 2],
    lines: &[&[drawing::Point]],
    outputs: &[&Terminal],
) {
    let [start, end] = corners;
    let mut diamonds = Vec::new();
    let mut underlines = Vec::new();
    for &line in lines {
        assert!(is_short(line), "{context}: long line {line:?}");
        for point in line {
            assert!(
                [0, 1].into_iter().all(|axis| {
                    (start[axis].min(end[axis])..=start[axis].max(end[axis])).contains(&point[axis])
                }),
                "{context}: line outside the body {line:?}"
            );
        }
        if is_diamond(line) {
            diamonds.push(line);
        } else {
            assert!(is_underline(line), "{context}: unexpected line {line:?}");
            underlines.push(line);
        }
    }
    assert_eq!(diamonds.len(), underlines.len(), "{context}");
    let mut expected: Vec<_> = outputs
        .iter()
        .filter(|pin| pin.electrical == "open_collector")
        .map(|pin| pin.position_nm[1])
        .collect();
    let mut actual: Vec<_> = diamonds.iter().map(|points| points[0][1]).collect();
    expected.sort_unstable();
    actual.sort_unstable();
    assert_eq!(actual, expected, "{context} open collector marks");
    for diamond in diamonds {
        assert!(
            underlines.iter().any(|bar| lies_below(bar, diamond)),
            "{context}: diamond without its underline"
        );
    }
}

fn check_labels(
    name: &str,
    context: &str,
    pins: &[&Terminal],
    labels: &[&drawing::Label],
) -> Result<(), String> {
    let count = |value: &str| labels.iter().filter(|label| label.value == value).count();
    assert_eq!(count("UCOMP"), 1, "{context} qualifier");
    assert_eq!(count("X"), 1, "{context} first operand");
    let second: Vec<_> = labels
        .iter()
        .filter(|label| label.value.starts_with('Y'))
        .map(|label| label.value.as_str())
        .collect();
    assert_eq!(second, [threshold(name)], "{context} second operand");

    let mut expected: Vec<_> = pins
        .iter()
        .filter(|pin| is_output(pin))
        .map(|pin| (pin.position_nm[1], comparison(name, pin)))
        .collect();
    let mut actual: Vec<_> = labels
        .iter()
        .filter(|label| label.value.contains(['<', '>']))
        .map(|label| (label.at[1], label.value.as_str()))
        .collect();
    expected.sort_unstable();
    actual.sort_unstable();
    // Equality also rules out a comparison beside a reference output.
    assert_eq!(actual, expected, "{context} output labels");

    let input = |wanted: &str| {
        pins.iter()
            .find(|pin| pin.electrical == "input" && pin.name == wanted)
            .map(|pin| pin.position_nm[1])
    };
    {
        let height = |initial: char| {
            labels
                .iter()
                .find(|label| label.value.starts_with(initial) && !label.value.contains(['<', '>']))
                .map(|label| label.at[1])
                .ok_or_else(|| format!("{context}: no {initial} label"))
        };
        let positive = input("+")
            .or_else(|| input("VIN"))
            .ok_or_else(|| format!("{context} missing positive input"))?;
        assert_eq!(height('X')?, positive, "{context} X");
        if threshold(name) == "Y" {
            assert_eq!(Some(height('Y')?), input("-"), "{context} Y");
        } else {
            assert_eq!(input("-"), None, "{context} internal threshold");
        }
    }
    Ok(())
}

/// Checks the drawing of each active comparator unit.
fn check_drawing(component: &Component, name: &str, unit: u16, units: u16) -> Result<bool, String> {
    let context = format!("{name} unit {unit}");
    let pins = unit_pins(component, unit, IEC);
    let outputs: Vec<_> = pins.iter().copied().filter(|pin| is_output(pin)).collect();
    if outputs.is_empty() {
        return Ok(false);
    }
    if units == 1 {
        for pin in &outputs {
            assert_eq!((pin.unit, pin.style), (1, IEC), "{context} output");
        }
    }

    let mut bodies = Vec::new();
    let mut lines: Vec<&[drawing::Point]> = Vec::new();
    let mut labels: Vec<&drawing::Label> = Vec::new();
    for graphic in component
        .artwork
        .graphics
        .iter()
        .filter(|graphic| applies(graphic.unit, unit) && applies(graphic.style, IEC))
    {
        match &graphic.geometry {
            Geometry::Rectangle { start, end } => bodies.push([*start, *end]),
            Geometry::Polyline { points } => lines.push(points),
            Geometry::Text { label } => labels.push(label),
            other => return Err(format!("{context}: unexpected graphic {other:?}")),
        }
    }
    let [corners] = bodies.as_slice() else {
        return Err(format!("{context}: {} rectangles", bodies.len()));
    };
    check_lines(&context, *corners, &lines, &outputs);
    check_labels(name, &context, &pins, &labels)?;
    Ok(true)
}

#[test]
fn comparators_keep_their_leads_in_both_styles() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../libraries/kicad/Comparator.kicad_sym");
    let mut reviewed = 0;
    let mut total_units = 0;
    let mut active = 0;
    for item in files::load(&path, None)? {
        let Asset::Symbol(component) = &item.asset else {
            continue;
        };
        let name = item.name.as_str();
        assert_eq!(component.body_styles, ["Standard", "IEC 60617"], "{name}");
        assert!(component.bonds.is_empty(), "{name} internal bonds");
        assert!(component.package_bonds.is_empty(), "{name} package bonds");
        let units = component
            .pins
            .iter()
            .map(|pin| pin.unit)
            .max()
            .ok_or_else(|| format!("{name} has no pins"))?;
        let mut comparators = 0;
        for unit in 1..=units {
            check_terminals(component, name, unit);
            if check_drawing(component, name, unit, units)? {
                comparators += 1;
                active += 1;
            }
            let mut endpoints = None;
            for style in [STANDARD, IEC] {
                let entry = placement(&item, unit, style)?;
                let mut editor = crate::Editor::default();
                let state = editor.place_model(&entry, Point::new(100, 100))?;
                let part = &state.parts[0];
                let body = library_symbol::embedded(part).ok_or("lost library drawing")?;
                assert_eq!(body.style, style, "{name} unit {unit}");
                let places: BTreeMap<_, _> = part
                    .pin_places()
                    .into_iter()
                    .map(|(number, at)| (number.to_owned(), at))
                    .collect();
                assert_eq!(
                    &places,
                    endpoints.get_or_insert_with(|| places.clone()),
                    "{name} unit {unit} style {style}"
                );
                // Only these VEE contacts share a wire on a single unit.
                let stacks: &[&[&str]] = match (name, unit) {
                    ("LMH7324", 1) => &[&["4", "29"]],
                    ("LMH7324", 2) => &[&["5", "12"]],
                    ("LMH7324", 3) => &[&["13", "20"]],
                    ("LMH7324", 4) => &[&["21", "28"]],
                    ("LTC6752xUD-3" | "LTC6754xUD", 1) => &[&["3", "9", "13"]],
                    _ => &[],
                };
                check_amplifier_wires(&fixture, &mut editor, part, stacks, 0)?;
            }
        }
        assert!(comparators > 0, "{name} has no comparator unit");
        reviewed += 1;
        total_units += units;
    }
    assert_eq!(reviewed, 61, "comparator count");
    assert_eq!(active, 87, "active comparators");
    assert_eq!(total_units, 101, "unit count");
    Ok(())
}
