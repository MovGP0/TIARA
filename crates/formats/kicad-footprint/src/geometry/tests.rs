use super::*;
use tiara_kicad_sexpr::parse;

fn read(text: &str) -> Result<Geometry> {
    geometry(&parse(text.as_bytes(), "footprint")?)
}

#[test]
fn pad_order_margin_precedence_and_custom_primitives() -> Result<()> {
    let g = read(
        r"(footprint Demo (at 7 11 90)
      (solder_paste_margin -0.02) (solder_paste_margin_ratio -0.05) (solder_mask_margin 0.1)
      (pad 1 smd roundrect (size 2 4) (chamfer_ratio 0.2) (chamfer top_left bottom_right))
      (pad 1 smd trapezoid (size 1 4) (rect_delta 0 0.6) (solder_paste_margin_ratio 0) (solder_mask_margin 0))
      (pad B smd custom (size 1 1) (options (anchor rect))
        (primitives (gr_poly (pts (xy 0 0)(xy 2 0)(xy 1 1)) (width 0) (fill yes))
          (gr_arc (start 0 0) (mid 1 1) (end 2 0) (width 0.5)))) )",
    )?;
    assert!(matches!(g.translate, [7.0, 11.0]));
    assert!((g.rotate - 90.).abs() < 1e-8);
    assert_eq!(g.pads.len(), 3);
    assert_eq!(g.pads[0].chamfer, ["top_left", "bottom_right"]);
    assert!((g.pads[0].paste[0] + 0.12).abs() < 1e-8);
    assert!((g.pads[0].paste[1] + 0.22).abs() < 1e-8);
    assert!((g.pads[0].mask - 0.1).abs() < 1e-8);
    assert!(g.pads[1].mask.abs() < 1e-8);
    assert!(matches!(g.pads[1].delta, [0., 0.6]));
    assert!(matches!(g.pads[1].paste, [-0.02, -0.02]));
    assert_eq!(g.pads[2].anchor.as_deref(), Some("rect"));
    assert_eq!(g.pads[2].primitives[0].kind, "poly");
    assert!(matches!(g.pads[2].primitives[1].points[1], [1., 1.]));
    Ok(())
}

#[test]
fn placement_drawing_and_keepout() -> Result<()> {
    let g = read(
        r#"(footprint Demo (transform (translate 1 2) (rotate 65) (scale 2 3))
        (property "Reference" "R7" (at -2 0 120) (layer "B.SilkS") (effects (justify right mirror)))
        (fp_arc (start 0 0)(end 1 0)(angle 180)(layer F.Fab)(width 0.2))
        (zone (layers F.Cu B.Cu)(keepout(tracks not_allowed))
           (polygon (pts(xy 0 0)(xy 1 2)(xy 3 0))))
        (group "Pins" (members a b)))"#,
    )?;
    assert!(matches!(g.scale, [2., 3.]));
    assert_eq!(g.texts[0].value, "R7");
    assert!((g.texts[0].angle - g.rotate - 55.).abs() < 1e-8);
    assert_eq!(g.texts[0].justify, ["right", "mirror"]);
    assert!((g.graphics[0].drawing.points[1][1] - 1.).abs() < 1e-8);
    assert!(g.zones[0].keepout);
    assert_eq!(g.zones[0].layers, ["F.Cu", "B.Cu"]);
    assert_eq!(g.zones[0].polygons[0].len(), 3);
    assert_eq!(g.groups[0].members, 2);
    Ok(())
}

#[test]
fn curved_polygons_and_text_boxes_keep_their_anchors() -> Result<()> {
    let g = read(
        r#"(footprint Demo (fp_text_box "REV A" (start -2 -1) (end 2 1) (angle 30) (layer "F.SilkS"))
        (fp_poly (pts (xy 0 -1)(arc(start 1 -1)(mid 2 0)(end 1 1))(xy 0 1))(layer F.Cu))
        (zone (layer F.Cu) (polygon (pts (arc (start 0 0) (mid 1 1) (end 2 0)) (xy 1 -1)))))"#,
    )?;
    assert_eq!(g.graphics[0].drawing.arcs, [1]);
    assert_eq!(g.zones[0].arcs[0], [0]);
    assert_eq!(g.texts[0].value, "REV A");
    assert_eq!(g.texts[0].frame.as_ref().map(Vec::len), Some(4));
    Ok(())
}

#[test]
fn invalid_features_never_become_empty_artwork() {
    for record in [
        "(fp_line (start 2 3)(layer F.Cu))",
        "(at 0 0 nan)",
        "(transform (translate 1 2))(at 1 2)",
        "(pad 1 smd custom (size 1 1)(primitives(gr_missing)))",
    ] {
        assert!(read(&format!("(footprint Bad {record})")).is_err());
    }
}
