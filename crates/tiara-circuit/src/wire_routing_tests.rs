use super::*;
use crate::schematic_document::Id;

#[test]
fn automatic_diagonals_go_along_the_start_row_then_the_end_column() {
    let from = Point::new(3, -5);
    for to in [
        Point::new(10, 8),
        Point::new(-10, 8),
        Point::new(-10, -8),
        Point::new(10, -8),
    ] {
        assert_eq!(
            route(from, to, true),
            [(from, Point::new(to.x, -5)), (Point::new(to.x, -5), to)]
        );
        assert_eq!(
            route(to, from, true),
            [(to, Point::new(3, to.y)), (Point::new(3, to.y), from)]
        );
    }
}

#[test]
fn straight_and_disabled_routes_have_one_leg_and_identical_endpoints_are_a_noop() {
    let from = Point::new(3, -5);
    for automatic in [true, false] {
        for to in [Point::new(3, 8), Point::new(-10, -5)] {
            assert_eq!(route(from, to, automatic), [(from, to)]);
        }
        assert!(route(from, from, automatic).is_empty());
    }
    let to = Point::new(-7, 13);
    assert_eq!(route(from, to, false), [(from, to)]);
}

#[test]
fn routing_full_width_grid_coordinates_does_not_add_or_subtract_coordinates() {
    let from = Point::new(i32::MIN, i32::MAX);
    let to = Point::new(i32::MAX, i32::MIN);
    let corner = Point::new(i32::MAX, i32::MAX);
    assert_eq!(route(from, to, true), [(from, corner), (corner, to)]);
}

const fn wire(from: Point, to: Point) -> Wire {
    Wire {
        id: Id::none(),
        from,
        to,
        kind: WireKind::Wire,
        identifier: None,
    }
}

#[test]
fn clear_paths_try_row_first_then_column_first_around_pins_and_wires() -> Result<(), String> {
    let from = Point::new(0, 0);
    let to = Point::new(8, 4);
    assert!(clear_path(from, from, WireKind::Wire, &[], &[])?.is_empty());
    assert_eq!(
        clear_path(from, to, WireKind::Wire, &[], &[])?,
        route(from, to, true)
    );

    let other_pin = Point::new(3, 0);
    let pin = Body::span(other_pin, other_pin);
    let corner = Point::new(0, 4);
    let expected = [(from, corner), (corner, to)];
    assert_eq!(clear_path(from, to, WireKind::Wire, &[pin], &[])?, expected);
    let blocked_turn = wire(Point::new(7, 0), Point::new(9, 0));
    assert_eq!(
        clear_path(from, to, WireKind::Wire, &[], &[blocked_turn])?,
        expected
    );
    Ok(())
}

#[test]
fn escapes_inset_pins_but_cannot_run_along_a_line_body_or_through_a_part() -> Result<(), String> {
    let pin = Point::new(0, 0);
    let to = Point::new(8, 0);
    let inset = Body::span(Point::new(-5, -2), Point::new(1, 2));
    assert_eq!(
        clear_path(pin, to, WireKind::Wire, &[inset], &[])?,
        [(pin, to)]
    );
    assert_eq!(
        clear_path(to, pin, WireKind::Wire, &[inset], &[])?,
        [(to, pin)]
    );
    let enclosed = Body::span(Point::new(-3, -3), Point::new(3, 3));
    assert!(clear_path(pin, to, WireKind::Wire, &[enclosed], &[]).is_err());
    let lead = Body::span(pin, Point::new(6, 0));
    let path = clear_path(pin, to, WireKind::Wire, &[lead], &[])?;
    assert_eq!(path.len(), 3);
    assert_eq!(path[0].1.x, pin.x);
    assert!(!lead.intersects(path[1].0, path[1].1));
    Ok(())
}

#[test]
fn short_leads_clear_both_endpoint_bodies_before_detouring() -> Result<(), String> {
    let from = Point::new(0, 0);
    let to = Point::new(10, 0);
    let bodies = [
        Body::span(Point::new(-2, -2), Point::new(0, 2)),
        Body::span(Point::new(4, -1), Point::new(6, 1)),
        Body::span(Point::new(10, -2), Point::new(12, 2)),
    ];
    let path = clear_path(from, to, WireKind::Wire, &bodies, &[])?;
    assert_eq!(path.len(), 5);
    assert_eq!(path[0], (from, Point::new(1, 0)));
    assert_eq!(path[4], (Point::new(9, 0), to));
    for &(a, b) in &path[1..4] {
        assert!(bodies.iter().all(|body| !body.intersects(a, b)));
    }
    Ok(())
}

#[test]
fn avoids_overlaps_endpoints_and_even_mid_span_crossings_when_possible() -> Result<(), String> {
    let from = Point::new(0, 0);
    let to = Point::new(8, 0);
    for old in [
        wire(Point::new(2, 0), Point::new(6, 0)),
        wire(Point::new(4, 0), Point::new(4, 4)),
        wire(Point::new(4, -2), Point::new(4, 2)),
    ] {
        let path = clear_path(from, to, WireKind::Wire, &[], std::slice::from_ref(&old))?;
        assert_eq!(path.len(), 3);
        for (a, b) in path {
            assert!(!Body::span(a, b).intersects(old.from, old.to));
        }
    }
    Ok(())
}

#[test]
fn allows_intentional_taps_and_unavoidable_perpendicular_crossings_only() -> Result<(), String> {
    let from = Point::new(0, 0);
    let to = Point::new(8, 0);
    let tap = wire(Point::new(0, -4), Point::new(0, 4));
    let barrier = wire(Point::new(4, i32::MIN), Point::new(4, i32::MAX));
    let wires = [tap, barrier];
    for kind in [WireKind::Wire, WireKind::Bus] {
        assert_eq!(clear_path(from, to, kind, &[], &wires)?, [(from, to)]);
        assert_eq!(clear_path(to, from, kind, &[], &wires)?, [(to, from)]);
    }
    let diagonal = wire(Point::new(3, i32::MIN), Point::new(6, i32::MAX));
    assert!(clear_path(from, to, WireKind::Wire, &[], &[diagonal]).is_err());
    Ok(())
}

#[test]
fn grid_limits_do_not_wrap_and_diagonal_contacts_are_exact() -> Result<(), String> {
    let from = Point::new(i32::MIN, i32::MAX);
    let to = Point::new(i32::MAX, i32::MAX);
    let pin = Point::new(0, i32::MAX);
    let path = clear_path(from, to, WireKind::Wire, &[Body::span(pin, pin)], &[])?;
    assert_eq!(path.len(), 3);
    assert_eq!(path[0].1.y, i32::MAX - 1);
    let start = Point::new(i32::MIN, i32::MIN);
    let on = Point::new(4, 4);
    let off = Point::new(4, 5);
    assert!(Body::span(on, on).intersects(start, to));
    assert!(!Body::span(off, off).intersects(start, to));
    Ok(())
}
