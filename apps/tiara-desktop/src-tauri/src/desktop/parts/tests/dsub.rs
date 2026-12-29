//! Shared checks for the D-sub mating face in `KiCad` and CERN artwork.
use tiara_parts::drawing::{Drawing, Fill, Geometry, Point};

// Bounds refer to the unrounded trapezoid. Its longer edge is on the left.
pub(super) fn check_outline(
    body: &Drawing,
    [[left, top], [right, bottom]]: [Point; 2],
    taper: i32,
    radius: i32,
) {
    let width = f64::from(right - left);
    let slope = f64::from(taper) / width;
    let r = f64::from(radius);
    let graphics = &body.artwork.graphics;
    let mut corners = [([0, 0], [0, 0]); 4];
    // Offset each edge by one radius. The intersection locates the arc centre.
    for (index, (wall, y, inward, up)) in [
        (left, top, 1, 1),
        (right, top - taper, -1, 1),
        (right, bottom + taper, -1, -1),
        (left, bottom, 1, -1),
    ]
    .into_iter()
    .enumerate()
    {
        let cx = f64::from(wall + inward * radius);
        let offset = f64::from(inward).mul_add(slope, slope.hypot(1.0));
        let cy = (-f64::from(up) * r).mul_add(offset, f64::from(y));
        let arc = graphics.iter().find_map(|g| {
            let Geometry::Arc { start, mid, end } = &g.geometry else {
                return None;
            };
            let (vertical, slanted) = if start[0] == wall {
                (start, end)
            } else {
                (end, start)
            };
            if vertical[0] != wall || (f64::from(vertical[1]) - cy).abs() > 2.0 {
                return None;
            }
            assert_eq!(g.fill, Fill::None);
            assert_eq!(g.stroke.width_nm, 170_000);
            for point in [mid, slanted] {
                let dx = f64::from(point[0]) - cx;
                let dy = f64::from(point[1]) - cy;
                assert!((dx.hypot(dy) - r).abs() < 2.0, "corner radius");
                assert!(dy * f64::from(up) > 0.0, "outward arc");
            }
            let nx = f64::from(slanted[0]) - cx;
            let ny = f64::from(slanted[1]) - cy;
            assert!(
                (-slope * f64::from(up)).mul_add(ny, nx).abs() < 2.0,
                "tangent to slope"
            );
            assert!(mid[0] > vertical[0].min(slanted[0]) && mid[0] < vertical[0].max(slanted[0]));
            Some((*vertical, *slanted))
        });
        let Some(pair) = arc else {
            panic!("missing D-sub corner at {wall}, {y}")
        };
        corners[index] = pair;
    }
    let [
        (left_top, top_left),
        (right_top, top_right),
        (right_bottom, bottom_right),
        (left_bottom, bottom_left),
    ] = corners;
    for (from, to) in [
        (left_top, left_bottom),
        (top_left, top_right),
        (right_top, right_bottom),
        (bottom_left, bottom_right),
    ] {
        assert!(
            graphics.iter().any(|graphic| {
                graphic.stroke.width_nm == 170_000
                    && graphic.fill == Fill::None
                    && matches!(&graphic.geometry, Geometry::Polyline { points }
                if points.as_slice() == [from,to] || points.as_slice() == [to,from])
            }),
            "disconnected D-sub edge {from:?} to {to:?}"
        );
    }
}
