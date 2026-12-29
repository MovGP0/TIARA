//! Digital transistor pin assignments and nominal bias networks.

use super::super::{Asset, Path, files};
use super::{IEC_STYLE, check_bipolar, check_pads, iec_lines, pin};
use tiara_parts::{
    Component,
    drawing::{Geometry, Label, Point},
};

/// Name suffix, R1 in series with the base, R2 from base to emitter.
/// An empty value means that the resistor is not fitted.
type Row = (&'static str, [&'static str; 2]);

const MAX_LABEL_GAP_NM: i32 = 2_000_000;

/// Shared by DTA (PNP) and DTC (NPN).
const DTA_DTC: [Row; 31] = [
    ("113T", ["1k", ""]),
    ("113Z", ["1k", "10k"]),
    ("114E", ["10k", "10k"]),
    ("114G", ["", "10k"]),
    ("114T", ["10k", ""]),
    ("114W", ["10k", "4k7"]),
    ("114Y", ["10k", "47k"]),
    ("115E", ["100k", "100k"]),
    ("115G", ["", "100k"]),
    ("115T", ["100k", ""]),
    ("115U", ["100k", "10k"]),
    ("123E", ["2k2", "2k2"]),
    ("123J", ["2k2", "47k"]),
    ("123Y", ["2k2", "10k"]),
    ("124E", ["22k", "22k"]),
    ("124G", ["", "22k"]),
    ("124T", ["22k", ""]),
    ("124X", ["22k", "47k"]),
    ("125T", ["200k", ""]),
    ("143E", ["4k7", "4k7"]),
    ("143T", ["4k7", ""]),
    ("143X", ["4k7", "10k"]),
    ("143Y", ["4k7", "22k"]),
    ("143Z", ["4k7", "47k"]),
    ("144E", ["47k", "47k"]),
    ("144G", ["", "47k"]),
    ("144T", ["47k", ""]),
    ("144V", ["47k", "10k"]),
    ("144W", ["47k", "22k"]),
    ("1D3R", ["2k7", "1k"]),
    ("214Y", ["10k", "47k"]),
];

/// Shared by DTB (PNP) and DTD (NPN).
const DTB_DTD: [Row; 12] = [
    ("113E", ["1k", "1k"]),
    ("113Z", ["1k", "10k"]),
    ("114E", ["10k", "10k"]),
    ("114G", ["", "10k"]),
    ("114T", ["10k", ""]),
    ("122J", ["220R", "4k7"]),
    ("123E", ["2k2", "2k2"]),
    ("123T", ["2k2", ""]),
    ("123Y", ["2k2", "10k"]),
    ("133H", ["3k3", "10k"]),
    ("143T", ["4k7", ""]),
    ("163T", ["6k8", ""]),
];

#[test]
fn digital_transistors_keep_pads_polarity_and_resistors() -> Result<(), String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Transistor_BJT.kicad_sym");
    let items = files::load(&path, None)?;
    let mut checked = 0;
    for (prefix, polarity, rows) in [
        ("DTA", -1, &DTA_DTC[..]),
        ("DTB", -1, &DTB_DTD[..]),
        ("DTC", 1, &DTA_DTC[..]),
        ("DTD", 1, &DTB_DTD[..]),
    ] {
        for (suffix, values) in rows {
            let name = format!("{prefix}{suffix}");
            let component = items
                .iter()
                .find_map(|item| match &item.asset {
                    Asset::Symbol(symbol) if item.name == name => Some(symbol),
                    _ => None,
                })
                .unwrap_or_else(|| panic!("{name} is missing"));
            assert_eq!(
                component.body_styles,
                ["Standard", "IEC 60617"],
                "{name} styles"
            );
            let description = component.field("Description");
            assert!(
                description.contains(if polarity == 1 { "NPN" } else { "PNP" }),
                "{name}"
            );
            for (index, value) in values.iter().enumerate() {
                let resistor = index + 1;
                let term = if value.is_empty() {
                    format!("no R{resistor}")
                } else {
                    format!("R{resistor} = {value},")
                };
                assert!(description.contains(&term), "{name} {term}");
            }
            check_shared_pads(component, &name);
            check_bipolar(component, &name, polarity);
            check_labels(component, &name, *values);
            check_resistors(component, &name, *values);
            checked += 1;
        }
    }
    assert_eq!(checked, 86, "digital transistor count");
    Ok(())
}

fn check_shared_pads(component: &Component, name: &str) {
    assert_eq!(component.pins.len(), 3, "{name} pin count");
    assert!(
        component.pins.iter().all(|p| p.style == 0),
        "{name} pins must be shared by both styles"
    );
    check_pads(component, name, "BEC");
    for pad in &component.pins {
        let kind = if pad.name == "B" { "input" } else { "passive" };
        assert_eq!(pad.electrical, kind, "{name} pad {}", pad.number);
    }
    let filters = component.field("ki_fp_filters");
    let source = component.field("Datasheet");
    assert!(source.starts_with("https://"), "{name} datasheet");
    match name {
        "DTC113T" => {
            assert!(source.ends_with("/DTC113T.pdf"));
            assert_eq!(filters, "SOT?23 SOT?23_Handsoldering");
        }
        "DTC214Y" => {
            // The catalogue specifies the circuit but omits terminal numbering.
            assert!(component.field("Description").contains("verify pinout"));
            assert!(filters.is_empty());
        }
        _ => {
            assert!(
                component
                    .field("Description")
                    .contains("ROHM leads 2, 1, 3")
            );
            assert_eq!(filters, "SOT?23 SOT?23_Handsoldering SC?59");
        }
    }
}

fn labels(component: &Component, style: u16) -> Vec<&Label> {
    component
        .artwork
        .graphics
        .iter()
        .filter(|graphic| graphic.style == 0 || graphic.style == style)
        .filter_map(|graphic| match &graphic.geometry {
            Geometry::Text { label } => Some(label.as_ref()),
            _ => None,
        })
        .collect()
}

/// R1 is labelled opposite the emitter, R2 on the emitter side of the base line.
fn label_sides(component: &Component, name: &str) -> [i32; 2] {
    let emitter = pin(component, name, "E").position_nm[1].signum();
    [-emitter, emitter]
}

fn fitted(values: [&str; 2]) -> usize {
    values.iter().filter(|value| !value.is_empty()).count()
}

fn check_labels(component: &Component, name: &str, values: [&str; 2]) {
    let sides = label_sides(component, name);
    for style in [1, IEC_STYLE] {
        let labels = labels(component, style);
        assert_eq!(
            labels.len(),
            fitted(values),
            "{name} style {style} label count"
        );
        for (value, side) in values.into_iter().zip(sides) {
            let found: Vec<_> = labels
                .iter()
                .filter(|label| label.at[1].signum() == side)
                .map(|label| label.value.as_str())
                .collect();
            let expected: Vec<_> = Some(value).filter(|v| !v.is_empty()).into_iter().collect();
            assert_eq!(
                found, expected,
                "{name} style {style} labels on side {side}"
            );
        }
    }
}

/// Lower left and upper right corners of every IEC resistor body.
fn iec_bodies(component: &Component) -> Vec<[Point; 2]> {
    component
        .artwork
        .graphics
        .iter()
        .filter(|graphic| graphic.style == 0 || graphic.style == IEC_STYLE)
        .filter_map(|graphic| match &graphic.geometry {
            Geometry::Rectangle { start, end } => Some([
                [start[0].min(end[0]), start[1].min(end[1])],
                [start[0].max(end[0]), start[1].max(end[1])],
            ]),
            _ => None,
        })
        .collect()
}

fn check_resistors(component: &Component, name: &str, values: [&str; 2]) {
    if values[0].is_empty() {
        let base = pin(component, name, "B");
        check_base_wire(
            component,
            name,
            [base.position_nm[0] + base.length_nm, base.position_nm[1]],
        );
    }
    let bodies = iec_bodies(component);
    assert_eq!(bodies.len(), fitted(values), "{name} rectangle count");
    let sides = label_sides(component, name);
    // R1 lies along the x axis (0), R2 along the y axis (1).
    for (axis, (value, side)) in values.into_iter().zip(sides).enumerate() {
        let across = 1 - axis;
        let found: Vec<_> = bodies
            .iter()
            .filter(|[low, high]| high[axis] - low[axis] > high[across] - low[across])
            .collect();
        assert_eq!(
            found.len(),
            usize::from(!value.is_empty()),
            "{name} R{} body",
            axis + 1
        );
        for body in found {
            check_body_label(component, name, *body, (axis, value, side));
            if axis == 0 {
                check_series_wiring(component, name, *body);
            } else {
                check_shunt_wiring(component, name, *body);
            }
        }
    }
}

fn check_body_label(
    component: &Component,
    name: &str,
    [low, high]: [Point; 2],
    (axis, value, side): (usize, &str, i32),
) {
    let across = 1 - axis;
    let beside = labels(component, IEC_STYLE).into_iter().any(|label| {
        let gap = (low[across] - label.at[across]).max(label.at[across] - high[across]);
        label.value == value
            && label.at[1].signum() == side
            && (low[axis]..=high[axis]).contains(&label.at[axis])
            && (label.size_nm[across] / 2..=MAX_LABEL_GAP_NM).contains(&gap)
    });
    assert!(
        beside,
        "{name} R{} label {value} is not beside it",
        axis + 1
    );
}

fn check_series_wiring(component: &Component, name: &str, [low, high]: [Point; 2]) {
    let base = pin(component, name, "B").position_nm;
    assert_eq!(
        i32::midpoint(low[1], high[1]),
        base[1],
        "{name} R1 is on the base line"
    );
    assert_eq!(
        base[0] + pin(component, name, "B").length_nm,
        low[0],
        "{name} R1 input"
    );
    let centre = i32::midpoint(low[0], high[0]);
    assert!(
        !iec_lines(component)
            .iter()
            .any(|line| line.windows(2).any(|s| {
                matches!(s,[a,b] if a[1] == base[1] && b[1] == base[1]
            && a[0].min(b[0]) < centre && a[0].max(b[0]) > centre)
            })),
        "{name} R1 must not be bypassed"
    );
    check_base_wire(component, name, [high[0], base[1]]);
}

/// A straight wire joins `start` to the transistor's vertical base bar.
fn check_base_wire(component: &Component, name: &str, start: Point) {
    let lines = iec_lines(component);
    let is_bar_at = |x: i32| {
        lines.iter().any(|line| {
            matches!(*line, [a, b] if a[0] == x && b[0] == x
                && a[1].min(b[1]) < start[1]
                && start[1] < a[1].max(b[1]))
        })
    };
    let joined = lines.iter().any(|line| {
        matches!(*line, [a, b] if a[1] == b[1]
            && ((*a == start && is_bar_at(b[0])) || (*b == start && is_bar_at(a[0]))))
    });
    assert!(joined, "{name} base wire reaches the transistor");
}

fn check_shunt_wiring(component: &Component, name: &str, [low, high]: [Point; 2]) {
    let base = pin(component, name, "B").position_nm;
    let emitter = pin(component, name, "E");
    let x = i32::midpoint(low[0], high[0]);
    let (near, far) = if emitter.position_nm[1] < base[1] {
        ([x, high[1]], [x, low[1]])
    } else {
        ([x, low[1]], [x, high[1]])
    };
    let lines = iec_lines(component);
    assert!(
        lines.iter().any(|line| {
            matches!(*line, [a, b] if a[1] == base[1]
            && b[1] == base[1]
            && a[0].min(b[0]) < x
            && x < a[0].max(b[0]))
        }),
        "{name} R2 taps the base wire"
    );
    assert!(
        lines
            .iter()
            .any(|line| line.contains(&near) && line.contains(&[x, base[1]])),
        "{name} R2 reaches the base line"
    );
    assert!(
        lines.iter().any(|line| line.contains(&far)
            && line.contains(&[
                emitter.position_nm[0],
                emitter.position_nm[1] - emitter.position_nm[1].signum() * emitter.length_nm
            ])),
        "{name} R2 reaches the emitter"
    );
}
