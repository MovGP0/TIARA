use super::*;
use crate::page_setup::PageSetup;
use crate::schematic_drawing::{place, to_svg};
use serde_json::json;

#[test]
fn polygon_validation_and_clipboard_keep_vertices_atomic() -> Result<(), Box<dyn std::error::Error>>
{
    let mut sheet = Sheet::default();
    let a = Point::new(-1, -1);
    let b = Point::new(1, 1);
    let c = Point::new(0, 3);
    for points in [
        vec![a, b],
        vec![a, b, Point::default()],
        vec![a, b, c, a],
        vec![a; 4097],
    ] {
        assert!(sheet.draw_polygon(points).is_err());
    }
    for kind in ShapeKind::ALL {
        assert!(sheet.draw_shape(kind, a, a).is_none());
    }
    assert!(sheet.draw_shape(ShapeKind::Arc, a, a.moved(0, 1)).is_none());
    assert!(!sheet.can_undo());
    let id = sheet.draw_polygon(vec![b, c, a])?;
    sheet.select(id, false);
    sheet.capture_selection()?;
    let prior = sheet.document().clone();
    sheet.move_selection(i32::MAX, 0);
    assert!(
        sheet
            .paste_selection_checked(Point::new(0, i32::MAX))
            .is_err()
    );
    assert!(sheet.document().same_contents(&prior));
    sheet.paste_selection_checked(Point::new(2, 4))?;
    let copy = &sheet.document().shapes()[1];
    assert_ne!(copy.id, id);
    assert_eq!(copy.from, a.moved(2, 4));
    assert_eq!(copy.to, Point::new(3, 7));
    assert_eq!(copy.points, [b, c, a].map(|p| p.moved(2, 4)));
    assert!(sheet.document().is_selected(copy.id));
    assert!(!sheet.document().is_selected(id));
    sheet.undo();
    assert!(sheet.document().same_contents(&prior));
    Ok(())
}

#[test]
fn drafts_check_vertices_and_accept_legacy_polygon_anchors()
-> Result<(), Box<dyn std::error::Error>> {
    let a = Point::new(i32::MIN, i32::MIN);
    let b = Point::new(i32::MAX, i32::MAX);
    let c = Point::new(i32::MAX, i32::MIN);
    let mut sheet = Sheet::default();
    sheet.draw_polygon(vec![a, b, c])?;
    let shape = &sheet.document().shapes()[0];
    let stored = serde_json::to_value(shape)?;
    assert_eq!(serde_json::from_value::<Shape>(stored.clone())?, *shape);
    for (field, invalid) in [
        ("kind", json!("Arc")),
        ("to", json!(a)),
        ("points", json!([])),
        ("points", json!([a, b, a])),
    ] {
        let mut bad = stored.clone();
        bad[field] = invalid;
        assert!(serde_json::from_value::<Shape>(bad).is_err());
    }
    let mut legacy = Sheet::default();
    legacy.draw_shape(ShapeKind::Polygon, Point::new(3, 2), Point::new(-1, 0));
    let triangle = &legacy.document().shapes()[0];
    let saved = serde_json::to_value(triangle)?;
    assert!(saved.get("points").is_none());
    assert_eq!(serde_json::from_value::<Shape>(saved)?, *triangle);
    for kind in [ShapeKind::Arc, ShapeKind::Polygon] {
        let flat = json!({"id":triangle.id, "kind":kind, "from":a, "to":c});
        assert_eq!(serde_json::from_value::<Shape>(flat)?.to, c);
    }
    assert!(to_svg(legacy.document(), &PageSetup::default()).contains("12,0 36,24 -12,24"));
    Ok(())
}

#[test]
fn shape_print_paths_turn_toward_the_tip_and_fit_large_circular_arrows() -> Result<(), String> {
    let mut sheet = Sheet::default();
    let page = PageSetup::default();
    let a = Point::new(1, 2);
    let b = Point::new(7, 6);
    sheet.draw_polygon(vec![a, b, Point::new(4, 3)])?;
    for kind in [
        ShapeKind::Arc,
        ShapeKind::ArrowCircular,
        ShapeKind::ArrowRoundedCorner,
    ] {
        sheet.draw_shape(kind, a, b);
        sheet.draw_shape(kind, b, Point::new(9, 2));
    }
    sheet.draw_shape(ShapeKind::ArrowRoundedCorner, a, Point::new(1, 6));
    let svg = to_svg(sheet.document(), &page);
    for fragment in [
        "polygon points=\"12,24 84,72 48,36",
        "M12 24 A72 48 0 0 1 84 72",
        "M84 72 A24 48 0 0 0 108 24",
        "H60 A24 24 0 0 1 84 48 V72",
        "M84 72 L80 64",
        "M84 72 L88 64",
        "M12 24 L12 72",
    ] {
        assert!(svg.contains(fragment), "{fragment}: {svg}");
    }
    assert!(!svg.contains("Unsupported") && !svg.contains("NaN"));
    let mut long = Sheet::default();
    long.draw_shape(
        ShapeKind::ArrowCircular,
        Point::default(),
        Point::new(1_000, 0),
    );
    let layout = place(long.document(), &page);
    let rise = 6000.0 * (std::f32::consts::SQRT_2 - 1.0);
    let (_, height) = page.size_in_units();
    let center = (-rise).mul_add(layout.scale * 0.5, layout.top);
    assert!((center - height / 2.0).abs() < 1.0);
    Ok(())
}
