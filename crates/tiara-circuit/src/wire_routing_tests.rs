use super::*;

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
