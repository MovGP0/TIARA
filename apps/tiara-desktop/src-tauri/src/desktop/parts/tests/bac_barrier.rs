//! Murata BAC05 C01 page 9, top view in millimetres from pad 1.
use std::collections::BTreeSet;
use std::io::Result;
use tiara_kicad_sexpr::{invalid, parse};

const FOOTPRINT: &[u8] = include_bytes!(
    "../../../../../../../libraries/kicad/TIARA.pretty/Converter_ACDC_Murata_BAC05SxxDC_THT_Rev2.kicad_mod"
);
const RIGHT_ROW: f64 = 20.32;
const UPPER: f64 = RIGHT_ROW - 6.50;
const LOWER: f64 = RIGHT_ROW - 1.50;
const STEP: f64 = 7.50;
const WIDTH: f64 = 8.50;

#[test]
fn isolation_barrier_excludes_copper_on_every_layer() -> Result<()> {
    let root = parse(FOOTPRINT, "footprint")?;
    let zone = root.need("zone")?;
    assert_eq!(root.children("zone").count(), 1);
    let layers: BTreeSet<_> = zone
        .need("layers")?
        .items()
        .iter()
        .skip(1)
        .filter_map(tiara_kicad_sexpr::Node::text)
        .collect();
    assert_eq!(layers.len(), 32);
    assert!(layers.contains("F.Cu") && layers.contains("B.Cu"));
    for inner in 1..=30 {
        assert!(layers.contains(format!("In{inner}.Cu").as_str()));
    }
    let rules = zone.need("keepout")?;
    for kind in ["tracks", "vias", "pads", "copperpour", "footprints"] {
        assert_eq!(rules.value(kind), Some("not_allowed"), "{kind}");
    }
    Ok(())
}

// The closest point can be inside a chord even when both ends clear the arc.
fn chord_radius([[x, y], [u, v]]: [[f64; 2]; 2]) -> f64 {
    let (dx, dy) = (u - x, v - y);
    let length2 = dx.mul_add(dx, dy * dy);
    assert!(length2 > 0.0);
    let fraction = ((UPPER - x).mul_add(dx, (STEP - y) * dy) / length2).clamp(0.0, 1.0);
    dx.mul_add(fraction, x - UPPER)
        .hypot(dy.mul_add(fraction, y - STEP))
}

#[test]
fn isolation_polygon_covers_both_spans_and_the_full_radius() -> Result<()> {
    let root = parse(FOOTPRINT, "footprint")?;
    let points = root
        .need("zone")?
        .need("polygon")?
        .need("pts")?
        .children("xy")
        .map(|p| Ok([p.number(1)?, p.number(2)?]))
        .collect::<Result<Vec<_>>>()?;
    let [
        corner,
        step,
        right,
        bottom,
        lower,
        curve @ ..,
        upper,
        top,
        end,
    ] = points.as_slice()
    else {
        return Err(invalid("Expected a stepped barrier with a rounded edge"));
    };
    let near = |a: f64, b: f64| (a - b).abs() < 1e-6;
    assert!(near(corner[0], UPPER) && near(corner[1], STEP));
    assert!(near(step[0], LOWER) && near(step[1], STEP));
    assert!(near(right[0], LOWER) && right[1] >= 25.40 - 2.54);
    assert!(near(bottom[1], right[1]) && bottom[0] <= LOWER - WIDTH);
    let run = UPPER - (LOWER - WIDTH);
    let join_y = STEP + WIDTH.mul_add(WIDTH, -(run * run)).sqrt();
    assert!(near(lower[0], bottom[0]) && (lower[1] - join_y).abs() <= 0.05);
    assert!(near(end[0], UPPER) && end[1] <= -2.54);
    assert!(near(top[1], end[1]) && top[0] <= UPPER - WIDTH);
    assert!(near(upper[0], top[0]) && upper[1] <= STEP);
    // Every pad must lie completely on one side of the barrier.
    for pad in root.children("pad") {
        let x = pad.need("at")?.number(1)?;
        let size = pad.need("size")?;
        let half = size.number(1)?.max(size.number(2)?) / 2.0;
        assert!(x + half < upper[0] || x - half > LOWER);
    }
    assert!(!curve.is_empty());
    let mut previous = *lower;
    for &point in curve.iter().chain([upper]) {
        assert!(point[0] <= previous[0] && point[1] < previous[1]);
        assert!((point[0] - UPPER).hypot(point[1] - STEP) <= WIDTH + 0.1);
        let radius = chord_radius([previous, point]);
        assert!(
            radius >= WIDTH,
            "R{radius} between {previous:?} and {point:?}"
        );
        previous = point;
    }
    Ok(())
}
