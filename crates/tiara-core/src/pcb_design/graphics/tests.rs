use super::{
    Counts, FootprintDrawing, FootprintGraphic, MAX_GRAPHIC_POINTS, MAX_GRAPHICS, MAX_VERTICES,
    Point,
};
use crate::pcb_design::{Edit, Layout, tests::pair};
use tiara_parts::DrawingKind;

type Test = Result<(), Box<dyn std::error::Error>>;

fn graphic(layer: &str, kind: DrawingKind, points: &[Point]) -> FootprintGraphic {
    FootprintGraphic {
        layer: layer.to_owned(),
        drawing: FootprintDrawing {
            kind,
            points: points.to_owned(),
            arcs: Vec::new(),
            width: 0.125,
            fill: false,
            dash: "solid".into(),
        },
    }
}

fn polygon() -> FootprintGraphic {
    let mut poly = graphic(
        "B.Fab",
        DrawingKind::Poly,
        &[[0., 0.], [1., 0.], [2., 1.], [1., 2.], [0., 2.], [0., 0.]],
    );
    poly.drawing.arcs.push(1);
    poly.drawing.width = 0.;
    poly.drawing.fill = true;
    poly
}

#[test]
fn rotated_footprint_keeps_local_geometry_style_and_layer() -> Test {
    let legacy = serde_json::to_value(pair())?;
    assert!(legacy["parts"][0].get("graphics").is_none());
    let mut layout: Layout = serde_json::from_value(legacy)?;
    let mut line = graphic("F.SilkS", DrawingKind::Line, &[[0., 1.], [2., 1.]]);
    line.drawing.dash = "dash_dot_dot".into();
    layout.parts[0].graphics = vec![
        line,
        graphic("B.SilkS", DrawingKind::Rect, &[[0., 0.], [2., 1.]]),
        graphic("F.Fab", DrawingKind::Circle, &[[1., 2.], [1., 3.]]),
        graphic("F.Fab", DrawingKind::Arc, &[[1., 0.], [2., 1.], [1., 2.]]),
        graphic(
            "B.Fab",
            DrawingKind::Curve,
            &[[0., 0.], [1., 0.], [2., 1.], [2., 2.]],
        ),
        polygon(),
    ];
    layout.apply(&Edit::Place {
        reference: "R1".into(),
        at: Some([10., 6.]),
        rotation: 90,
    })?;
    let restored: Layout = serde_json::from_slice(&serde_json::to_vec(&layout)?)?;
    assert_eq!(restored, layout);
    let board = String::from_utf8(restored.kicad()?)?;
    assert!(board.contains("(at 10.000000 6.000000 -90)"));
    let shapes: Vec<_> = board
        .lines()
        .filter(|line| line.trim_start().starts_with("(fp_"))
        .collect();
    assert_eq!(shapes.len(), 6);
    assert!(shapes[0].contains("(fp_line (start 0.000000 1.000000) (end 2.000000 1.000000)"));
    assert!(
        shapes[0].contains("(stroke (width 0.125000) (type dash_dot_dot)) (layer \"F.SilkS\")")
    );
    assert!(shapes[1].contains("(fp_rect (start 0.000000 0.000000) (end 2.000000 1.000000)"));
    assert!(shapes[1].contains("(fill no) (layer \"B.SilkS\")"));
    assert!(shapes[2].contains("(fp_circle (center 1.000000 2.000000) (end 1.000000 3.000000)"));
    assert!(shapes[2].contains("(layer \"F.Fab\")"));
    let arc = "(start 1.000000 0.000000) (mid 2.000000 1.000000) (end 1.000000 2.000000)";
    assert!(shapes[3].contains(&format!("(fp_arc {arc}")));
    assert!(shapes[4].contains("(fp_curve (pts (xy 0.000000 0.000000) (xy 1.000000 0.000000) (xy 2.000000 1.000000) (xy 2.000000 2.000000))"));
    assert!(shapes[5].contains(&format!(
        "(fp_poly (pts (xy 0.000000 0.000000) (arc {arc}) (xy 0.000000 2.000000)"
    )));
    assert!(shapes[5].contains("(fill yes) (layer \"B.Fab\")"));
    Ok(())
}

#[test]
fn unsafe_tokens_invalid_geometry_and_bad_arc_indexes_are_refused() {
    let mut layout = pair();
    assert!("zone".parse::<DrawingKind>().is_err());
    for mutate in [
        (|g: &mut FootprintGraphic| g.layer = "F.Cu".into()) as fn(&mut FootprintGraphic),
        |g| g.layer = "F.Fab\"))".into(),
        |g| g.drawing.dash = "solid))".into(),
        |g| g.drawing.width = f64::NAN,
        |g| g.drawing.width = -1.,
        |g| g.drawing.width = 101.,
        |g| g.drawing.fill = false,
        |g| g.drawing.arcs = vec![usize::MAX],
        |g| g.drawing.arcs = vec![4],
        |g| g.drawing.arcs = vec![1, 2],
        |g| g.drawing.arcs = vec![3, 0],
        |g| g.drawing.points[0][0] = 2000.1,
        |g| g.drawing.points[0][0] = f64::INFINITY,
        |g| g.drawing.points[2] = [1., 1.],
        |g| g.drawing.points.truncate(2),
        |g| g.drawing.points.resize(MAX_VERTICES + 1, [1., 2.]),
    ] {
        let mut item = polygon();
        mutate(&mut item);
        layout.parts[0].graphics = vec![item];
        assert!(layout.validate().is_err());
        assert!(layout.kicad().is_err());
    }
    let mut filled = graphic("F.Fab", DrawingKind::Line, &[[0., 0.], [1., 0.]]);
    filled.drawing.fill = true;
    let mut indexed = graphic(
        "F.Fab",
        DrawingKind::Curve,
        &[[0., 0.], [1., 0.], [2., 0.], [3., 0.]],
    );
    indexed.drawing.arcs.push(0);
    for invalid in [
        filled,
        indexed,
        graphic("F.Fab", DrawingKind::Arc, &[[0., 0.], [1., 0.], [2., 0.]]),
        graphic("F.Fab", DrawingKind::Circle, &[[1., 1.]; 2]),
        graphic("F.Fab", DrawingKind::Rect, &[[1., 1.], [1., 2.]]),
        graphic("F.Fab", DrawingKind::Curve, &[[0., 0.]; 3]),
        graphic("F.Fab", DrawingKind::Poly, &[[0., 0.], [1., 1.], [2., 2.]]),
    ] {
        layout.parts[0].graphics = vec![invalid];
        assert!(layout.validate().is_err());
    }
}

#[test]
fn board_wide_budget_counts_repeated_artwork_and_polygon_vertices() -> Test {
    let mut layout = pair();
    for package in &mut layout.parts {
        package.graphics.push(polygon());
    }
    let mut items = Counts {
        items: MAX_GRAPHICS - 1,
        vertices: 0,
    };
    items.validate(&layout.parts[0])?;
    assert!(items.validate(&layout.parts[1]).is_err());
    let mut vertices = Counts {
        items: 0,
        vertices: MAX_GRAPHIC_POINTS - 6,
    };
    vertices.validate(&layout.parts[0])?;
    assert!(vertices.validate(&layout.parts[1]).is_err());
    Ok(())
}

#[test]
fn kicad_checks_world_bounds_and_rounded_geometry() -> Test {
    let mut layout = pair();
    layout.parts[0].graphics = vec![graphic(
        "F.Fab",
        DrawingKind::Arc,
        &[[0., 0.], [0.001, 0.000_000_4], [0.002, 0.]],
    )];
    layout.validate()?;
    assert!(layout.kicad().is_err());
    layout.parts[0].graphics = vec![graphic(
        "F.Fab",
        DrawingKind::Circle,
        &[[0., -100.], [0., -150.]],
    )];
    layout.parts[0].rotation = 90;
    layout.parts[0].at = Some([2000., 0.]);
    layout.validate()?;
    assert!(layout.kicad().is_err());
    layout.parts[0].rotation = 0;
    assert!(layout.kicad().is_ok());
    Ok(())
}
