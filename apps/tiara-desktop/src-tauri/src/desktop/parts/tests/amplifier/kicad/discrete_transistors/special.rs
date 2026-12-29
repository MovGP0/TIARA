use super::super::{Asset, Path, files};
use super::{Component, Geometry, IEC_STYLE, Point, iec_unit_lines, open_arrow};

fn terminal(component: &Component, number: &str, unit: u16, location: Point) {
    let pad = component
        .pins
        .iter()
        .find(|p| p.number == number)
        .unwrap_or_else(|| panic!("missing pad {number}"));
    assert_eq!((pad.unit, pad.style), (unit, 0), "pad {number}");
    assert_eq!(pad.position_nm, location, "pad {number}");
}

// THAT 300 Series, Fig. 2. Pins 4 and 11 connect to one common substrate.
pub(super) fn quad(component: &Component) {
    assert_eq!(component.pins.len(), 14);
    for substrate in ["4", "11"] {
        terminal(component, substrate, 0, [7_620_000, 0]);
    }
    for (unit, [collector, base, emitter]) in [
        (1, ["1", "2", "3"]),
        (2, ["14", "13", "12"]),
        (3, ["7", "6", "5"]),
        (4, ["8", "9", "10"]),
    ] {
        terminal(component, collector, unit, [2_540_000, 5_080_000]);
        terminal(component, base, unit, [-5_080_000, 0]);
        terminal(component, emitter, unit, [2_540_000, -5_080_000]);
        let lines = iec_unit_lines(component, unit);
        let (tip, direction) = open_arrow(&lines, "320S14-U");
        assert!(tip[1] < 0);
        assert_eq!(direction, [-1, 1]);
        assert!(lines.contains(&[[2_540_000, 0], [5_080_000, 0]].as_slice()));
    }
}

// Pin 3 is the PNP emitter despite sharing the diode anode's display name.
pub(super) fn composite(component: &Component) {
    assert_eq!(component.pins.len(), 4);
    terminal(component, "1", 1, [-5_080_000, 3_810_000]);
    terminal(component, "2", 1, [5_080_000, 3_810_000]);
    terminal(component, "3", 1, [-5_080_000, 0]);
    terminal(component, "4", 1, [0, -6_350_000]);
    let lines = iec_unit_lines(component, 1);
    // The collector bend also has two legs of equal Manhattan length.
    // Only the emitter lies entirely to the left of the base connection.
    let emitter: Vec<_> = lines
        .iter()
        .copied()
        .filter(|line| line.iter().all(|p| p[0] < 0))
        .collect();
    let (tip, direction) = open_arrow(&emitter, "Q_PNP_ACAB");
    assert_eq!(direction, [1, -1]);
    assert_eq!(tip[0] + tip[1], -2_540_000);
    let common = [2_540_000, 3_810_000];
    assert!(lines.contains(&[[-2_540_000, common[1]], common].as_slice()));
    assert!(lines.contains(&[[635_000, -1_905_000], [2_540_000, 0], common].as_slice()));
    assert!(
        component
            .artwork
            .graphics
            .iter()
            .any(|g| g.style == IEC_STYLE
                && matches!(g.geometry, Geometry::Circle {center, ..} if center == common))
    );
    assert!(lines.iter().any(|line| matches!(*line, [a, b, apex, end]
        if a == end && a[0] == b[0] && a[0] < apex[0] && *apex == [0,common[1]])));
}

pub(super) fn unijunction(component: &Component, name: &str) {
    assert_eq!(component.field("Footprint"), "TIARA:TO-18-3_UJT");
    assert_eq!(component.field("ki_fp_filters"), "TO?18?3?UJT");
    assert_eq!(
        component.field("ki_keywords").contains("EOL"),
        name == "2N2647"
    );
    assert_eq!(component.pins.len(), 3);
    for (n, role, at) in [
        ("1", "B2", [2_540_000, 5_080_000]),
        ("2", "E", [-5_080_000, 0]),
        ("3", "B1", [2_540_000, -5_080_000]),
    ] {
        terminal(component, n, 1, at);
        assert_eq!(super::pin(component, name, role).number, n);
    }
    let lines = iec_unit_lines(component, 1);
    // IEC 05-05-05. N-type base with an inward arrow on the sloping emitter.
    assert!(lines.contains(&[[-2_540_000, 0], [0, -1_270_000]].as_slice()));
    assert!(lines.iter().any(|line| matches!(*line, [a, tip, b]
        if a[0] < tip[0] && b[0] < tip[0] && tip[0] < 0 && 2 * tip[1] == -tip[0] - 2_540_000)));
}

#[test]
fn ujt_tab_lies_between_base_two_and_emitter() -> Result<(), Box<dyn std::error::Error>> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/TIARA.pretty/TO-18-3_UJT.kicad_mod");
    let items = files::load(&path, None)?;
    let Asset::Footprint(model) = &items.first().ok_or("missing UJT")?.asset else {
        return Err("expected UJT footprint".into());
    };
    assert_eq!(model.pads.len(), 3);
    for (n, x, y) in [("1", 0.0, 0.0), ("2", 1.27, 1.27), ("3", 2.54, 0.0)] {
        let pad = model
            .pads
            .iter()
            .find(|p| p.number == n)
            .ok_or("missing lead")?;
        assert!((pad.position_mm[0] - x).abs() < 1e-6 && (pad.position_mm[1] - y).abs() < 1e-6);
        assert!(
            pad.drill_mm
                .is_some_and(|drill| drill.iter().all(|d| *d >= 0.68))
        );
    }
    let root = tiara_kicad_sexpr::parse(&std::fs::read(path)?, "footprint")?;
    for (layer, min_tip) in [("F.Fab", 4.14), ("F.SilkS", 4.26), ("F.CrtYd", 4.39)] {
        let mut tips = 0;
        for line in root
            .children("fp_line")
            .filter(|l| l.value("layer") == Some(layer))
        {
            let start = line.child("start").ok_or("missing line start")?;
            let x = start.number(1)? - 1.27;
            let y = start.number(2)?;
            // Project the outer corners onto the southwest diagonal.
            if (y - x) / std::f64::consts::SQRT_2 >= min_tip - 1e-5 {
                tips += 1;
            }
        }
        assert_eq!(tips, 2, "{layer} tab corners");
    }
    Ok(())
}
