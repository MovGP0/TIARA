//! Ear clipping for simple planar rings. Keep indices into the original
//! corners to retain authored normals at concave and collinear vertices.
use super::{DVec3, invalid, io};
use glam::DVec2;

// The caller scales each polygon to a unit bounding box, so one absolute
// tolerance serves lengths, areas and side tests alike.
const EPS: f64 = 1e-12;

const fn at(points: &[DVec2], index: usize) -> DVec2 {
    points[index % points.len()]
}

// Twice the signed area of the corner; positive when the path turns left.
fn side(from: DVec2, to: DVec2, point: DVec2) -> f64 {
    (to - from).perp_dot(point - from)
}

// Whether a point lies on the closed segment.
fn on_segment(start: DVec2, end: DVec2, point: DVec2) -> bool {
    side(start, end, point).abs() <= EPS && (point - start).dot(point - end) <= EPS
}

const fn opposite(first: f64, second: f64) -> bool {
    (first > EPS && second < -EPS) || (first < -EPS && second > EPS)
}

// Whether two closed segments cross or touch.
fn meet([start, end]: [DVec2; 2], [from, to]: [DVec2; 2]) -> bool {
    (opposite(side(start, end, from), side(start, end, to))
        && opposite(side(from, to, start), side(from, to, end)))
        || on_segment(start, end, from)
        || on_segment(start, end, to)
        || on_segment(from, to, start)
        || on_segment(from, to, end)
}

// Checks that the boundary is one simple loop and returns the sign of its
// winding: 1 for counter-clockwise and -1 for clockwise.
fn validate(points: &[DVec2], work: &mut usize) -> io::Result<f64> {
    let count = points.len();
    if count < 3 {
        return Err(invalid("Polygon needs at least three vertices."));
    }
    if !points.iter().all(|point| point.is_finite()) {
        return Err(invalid("Polygon has a nonfinite vertex."));
    }
    for index in 0..count {
        let [prev, cur, next] = [index + count - 1, index, index + 1].map(|id| at(points, id));
        if (next - cur).length() <= EPS {
            return Err(invalid("Polygon has a zero-length edge."));
        }
        if side(prev, cur, next).abs() <= EPS && (prev - cur).dot(next - cur) > 0. {
            return Err(invalid("Polygon edges fold back."));
        }
    }
    super::faces::charge(work, count.saturating_mul(count))?;
    let edge = |index: usize| [at(points, index), at(points, index + 1)];
    for first in 0..count {
        for second in first + 2..count {
            if (first > 0 || second + 1 < count) && meet(edge(first), edge(second)) {
                return Err(invalid("Polygon edges cross or touch."));
            }
        }
    }
    let area: f64 = (0..count)
        .map(|id| at(points, id).perp_dot(at(points, id + 1)))
        .sum();
    if area.abs() <= EPS {
        Err(invalid("Degenerate polygon."))
    } else {
        Ok(area.signum())
    }
}

// A corner is an ear when it turns strictly with the winding and no other
// remaining vertex lies inside or on its triangle. A straight corner is
// never an ear.
fn is_ear(points: &[DVec2], ring: &[usize], corner: [usize; 3], sign: f64) -> bool {
    let [prev, cur, next] = corner.map(|id| points[id]);
    sign * side(prev, cur, next) > EPS
        && ring
            .iter()
            .copied()
            .filter(|vertex| !corner.contains(vertex))
            .all(|vertex| {
                let point = points[vertex];
                [
                    side(prev, cur, point),
                    side(cur, next, point),
                    side(next, prev, point),
                ]
                .iter()
                .any(|&value| sign * value < -EPS)
            })
}

// Ear clipping. Triangles keep the input vertex indices and winding.
fn triangulate(points: &[DVec2], work: &mut usize) -> io::Result<Vec<[usize; 3]>> {
    let sign = validate(points, work)?;
    // Retain the previous fan order for strictly convex faces. A sign
    // check alone cannot establish simplicity (e.g. a pentagram).
    if (0..points.len())
        .all(|i| sign * side(at(points, i), at(points, i + 1), at(points, i + 2)) > EPS)
    {
        return Ok((1..points.len() - 1).map(|i| [0, i, i + 1]).collect());
    }
    let mut ring: Vec<usize> = (0..points.len()).collect();
    let mut triangles = Vec::with_capacity(points.len() - 2);
    let (mut cursor, mut misses) = (0, 0);
    while ring.len() > 3 {
        let size = ring.len();
        let corner = [
            ring[(cursor + size - 1) % size],
            ring[cursor],
            ring[(cursor + 1) % size],
        ];
        super::faces::charge(work, size)?;
        if is_ear(points, &ring, corner, sign) {
            triangles.push(corner);
            ring.remove(cursor);
            cursor %= ring.len();
            misses = 0;
        } else {
            cursor = (cursor + 1) % size;
            misses += 1;
            if misses >= size {
                return Err(invalid("Polygon cannot be triangulated."));
            }
        }
    }
    let corner = [ring[0], ring[1], ring[2]];
    if !is_ear(points, &ring, corner, sign) {
        return Err(invalid("Degenerate polygon."));
    }
    triangles.push(corner);
    Ok(triangles)
}

/// Compute the face normal and project along its largest component. The
/// projection preserves the loop order even for faces perpendicular to XY.
pub(super) fn append(
    points: &[[f64; 3]],
    ccw: bool,
    first: u32,
    triangles: &mut Vec<[u32; 3]>,
    work: &mut usize,
) -> io::Result<DVec3> {
    let origin = DVec3::from_array(points[0]);
    let offset = |p: &[f64; 3]| DVec3::from_array(*p) - origin;
    let axis = points[1..]
        .windows(2)
        .map(|pair| offset(&pair[0]).cross(offset(&pair[1])))
        .sum::<DVec3>()
        .try_normalize()
        .ok_or_else(|| invalid("Degenerate indexed face."))?;
    let mut push = |[a, b, c]: [u32; 3]| {
        let indices = if ccw { [a, b, c] } else { [a, c, b] };
        triangles.push(indices.map(|i| first + i));
    };
    if points.len() == 3 {
        push([0, 1, 2]);
    } else {
        let extent = points
            .iter()
            .map(|p| offset(p).abs().max_element())
            .fold(0., f64::max);
        let n = axis.abs();
        let dropped = if n.x >= n.y && n.x >= n.z {
            0
        } else if n.y >= n.z {
            1
        } else {
            2
        };
        let mut projected = Vec::with_capacity(points.len());
        for p in points {
            let v = offset(p) / extent;
            // MFVec3f coordinates have single-precision rounding error.
            if v.dot(axis).abs() > 2e-6 {
                return Err(invalid("Non-planar indexed face."));
            }
            projected.push(DVec2::new(v[(dropped + 1) % 3], v[(dropped + 2) % 3]));
        }
        for [a, b, c] in triangulate(&projected, work)? {
            let index = |i| u32::try_from(i).map_err(io::Error::other);
            push([index(a)?, index(b)?, index(c)?]);
        }
    }
    Ok(if ccw { axis } else { -axis })
}
