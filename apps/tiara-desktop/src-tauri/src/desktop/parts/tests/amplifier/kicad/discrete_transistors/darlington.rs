use super::super::{Asset, Path, files};
use super::{IEC_STYLE, check_pads, iec_lines};
use tiara_parts::{
    Component,
    drawing::{Geometry, Point},
};

/// Names, polarity (1 for NPN, -1 for PNP) and the roles of pads 1, 2, 3.
const NAMED: [(&[&str], i32, &str); 4] = [
    (&["BC516"], -1, "CBE"),
    (&["BC517"], 1, "CBE"),
    (
        &[
            "BCV29", "BCV49", "BDW93", "BDW93A", "BDW93B", "BDW93C", "TIP120", "TIP121", "TIP122",
        ],
        1,
        "BCE",
    ),
    (
        &[
            "BDW94", "BDW94A", "BDW94B", "BDW94C", "TIP125", "TIP126", "TIP127",
        ],
        -1,
        "BCE",
    ),
];
const ORDERS: [&str; 8] = ["BCE", "BCEC", "BEC", "CBE", "CEB", "EBC", "ECB", "ECBC"];

#[test]
fn darlingtons_keep_pads_and_iec_polarity() -> Result<(), String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Transistor_BJT.kicad_sym");
    let items = files::load(&path, None)?;
    let mut cases = Vec::new();
    for (names, polarity, roles) in NAMED {
        cases.extend(
            names
                .iter()
                .map(|name| ((*name).to_owned(), polarity, roles)),
        );
    }
    for (kind, polarity) in [("NPN", 1), ("PNP", -1)] {
        cases.extend(ORDERS.map(|roles| (format!("Q_{kind}_Darlington_{roles}"), polarity, roles)));
    }
    assert_eq!(cases.len(), 34);
    for (name, polarity, roles) in &cases {
        let component = items
            .iter()
            .find_map(|item| match &item.asset {
                Asset::Symbol(component) if item.name == *name => Some(component),
                _ => None,
            })
            .ok_or_else(|| format!("{name} is missing"))?;
        check(component, name, roles, *polarity);
    }
    Ok(())
}

fn check(component: &Component, name: &str, roles: &str, polarity: i32) {
    assert_eq!(component.body_styles, ["Standard", "IEC 60617"], "{name}");
    check_pads(component, name, roles);
    for pin in &component.pins {
        let electrical = if pin.name == "B" { "input" } else { "passive" };
        assert_eq!(pin.style, 0, "{name} pad {} is shared", pin.number);
        assert_eq!(pin.electrical, electrical, "{name} pad {}", pin.number);
    }

    match name {
        "BCV29" | "BCV49" => {
            assert!(
                component
                    .field("Datasheet")
                    .starts_with("https://www.infineon.com/")
            );
            assert!(component.field("Description").contains("1=B, 2=C, 3=E"));
        }
        "BC516" | "BC517" => {
            assert_eq!(
                component.field("Footprint"),
                "Package_TO_SOT_THT:TO-92_Inline_Wide"
            );
            assert_eq!(
                component.field("ki_keywords").contains("NRND"),
                name == "BC517"
            );
        }
        _ => {}
    }
    let lines = iec_lines(component);
    let arrows = emitter_arrows(&lines);
    let [(first, first_way), (second, second_way)] = arrows.as_slice() else {
        panic!("{name} needs two emitter arrows, found {}", arrows.len());
    };
    assert_ne!(first, second, "{name} arrows overlap");
    for way in [first_way, second_way] {
        assert_eq!(*way, [polarity, -polarity], "{name} emitter arrow");
    }

    check_network(component, name, polarity, &lines);
}

fn check_network(component: &Component, name: &str, polarity: i32, lines: &[&[Point]]) {
    let diodes: Vec<_> = lines
        .iter()
        .filter(|line| line.len() == 4 && line.first() == line.last())
        .collect();
    for triangle in &diodes {
        let tip = triangle[2];
        assert_eq!(
            (tip[1] - triangle[0][1]).signum(),
            polarity,
            "{name} diode polarity"
        );
        let touches_bar = lines.iter().any(|line| {
            matches!(*line, [a, b] if a[1] == tip[1] && b[1] == tip[1]
                && a[0].min(b[0]) < tip[0] && tip[0] < a[0].max(b[0]))
        });
        assert!(touches_bar, "{name} cathode bar");
    }
    let resistors = component
        .artwork
        .graphics
        .iter()
        .filter(|g| g.style == IEC_STYLE && matches!(g.geometry, Geometry::Rectangle { .. }))
        .count();
    let expected = if name.starts_with("TIP") {
        (1, 2)
    } else {
        (usize::from(name.starts_with("BDW")), 0)
    };
    assert_eq!(
        (diodes.len(), resistors),
        expected,
        "{name} diodes, resistors"
    );
}

/// Tips and directions of open arrows on descending 45 degree lines.
fn emitter_arrows(lines: &[&[Point]]) -> Vec<(Point, Point)> {
    let leg = |tip: &Point, barb: &Point| tip[0].abs_diff(barb[0]) + tip[1].abs_diff(barb[1]);
    // The library's Y axis points up, so X + Y is constant along the slope.
    let intercept = |[x, y]: &Point| x + y;
    let on_slope = |tip: &Point| {
        lines
            .iter()
            .flat_map(|line| line.windows(2))
            .any(|segment| match segment {
                [a, b] => {
                    a != b
                        && intercept(a) == intercept(b)
                        && intercept(a) == intercept(tip)
                        && (a[0].min(b[0])..=a[0].max(b[0])).contains(&tip[0])
                }
                _ => false,
            })
    };
    lines
        .iter()
        .filter_map(|line| match *line {
            [first, tip, last] if leg(tip, first) == leg(tip, last) && on_slope(tip) => Some((
                *tip,
                [0, 1].map(|axis| (2 * tip[axis] - first[axis] - last[axis]).signum()),
            )),
            _ => None,
        })
        .collect()
}
