//! Silk and fabrication artwork has its own budget, independent of copper.
use super::{EPS, LIMIT, Package, Point, geometry, location};
use tiara_parts::DrawingKind;
use tiara_parts::{FootprintDrawing, FootprintGraphic};

#[cfg(test)]
mod tests;

/// Count repeated footprints once for every component on the board.
pub const MAX_GRAPHICS: usize = 50_000;
/// Includes the three control points of each polygon arc.
pub const MAX_GRAPHIC_POINTS: usize = 200_000;
const MAX_VERTICES: usize = 16_384;

#[derive(Default)]
pub(super) struct Counts {
    items: usize,
    vertices: usize,
}

impl Counts {
    pub(super) fn validate(&mut self, package: &Package) -> Result<(), String> {
        self.items = self.items.saturating_add(package.graphics.len());
        if self.items > MAX_GRAPHICS {
            return Err(format!(
                "A PCB can contain at most {MAX_GRAPHICS} footprint graphics."
            ));
        }
        for (index, graphic) in package.graphics.iter().enumerate() {
            self.vertices = self.vertices.saturating_add(graphic.drawing.points.len());
            if self.vertices > MAX_GRAPHIC_POINTS {
                return Err(format!(
                    "A PCB can contain at most {MAX_GRAPHIC_POINTS} footprint graphic points."
                ));
            }
            validate(graphic).map_err(|why| {
                format!(
                    "{} footprint graphic {}: {why}",
                    package.reference,
                    index + 1
                )
            })?;
        }
        Ok(())
    }
}

fn validate(graphic: &FootprintGraphic) -> Result<(), &'static str> {
    if !matches!(
        graphic.layer.as_str(),
        "F.Fab" | "B.Fab" | "F.SilkS" | "B.SilkS"
    ) {
        return Err("Only front and back silk and fabrication layers are supported.");
    }
    let drawing = &graphic.drawing;
    if !matches!(
        drawing.dash.as_str(),
        "solid" | "default" | "dash" | "dash_dot" | "dash_dot_dot" | "dot"
    ) {
        return Err("Unsupported stroke style.");
    }
    if !(0.0..=100.0).contains(&drawing.width)
        || (drawing.width < 0.000_001 && !(drawing.fill && drawing.width == 0.0))
    {
        return Err("Use a stroke between one nanometre and 100 mm, or zero with a fill.");
    }
    let kind = drawing.kind;
    if drawing.fill
        && !matches!(
            kind,
            DrawingKind::Rect | DrawingKind::Circle | DrawingKind::Poly
        )
    {
        return Err("Only rectangles, circles and polygons can have a fill.");
    }
    if kind != DrawingKind::Poly && !drawing.arcs.is_empty() {
        return Err("Only polygons can have embedded arcs.");
    }
    let count = drawing.points.len();
    let expected = match kind {
        DrawingKind::Line | DrawingKind::Rect | DrawingKind::Circle => 2..=2,
        DrawingKind::Arc => 3..=3,
        DrawingKind::Curve => 4..=4,
        DrawingKind::Poly => 3..=MAX_VERTICES,
    };
    if !expected.contains(&count) || drawing.arcs.len() > count / 3 {
        return Err("Invalid drawing point or arc count. A polygon allows up to 16384 points.");
    }
    if !drawing.points.iter().copied().all(location) {
        return Err(
            "Graphic coordinates must be within 2000 mm of the footprint origin on each axis.",
        );
    }
    check_shape(drawing, &drawing.points, |_, radius| radius <= LIMIT)
}

fn area(start: Point, mid: Point, end: Point) -> f64 {
    let positive = (mid[0] - start[0]) * (end[1] - start[1]);
    let negative = (end[0] - start[0]) * (mid[1] - start[1]);
    let scale = positive.abs().max(negative.abs());
    if (positive - negative).abs() <= (4.0 * f64::EPSILON * scale).max(EPS * EPS) {
        return 0.0;
    }
    positive - negative
}

// Solve for the center relative to the start, to retain precision far from the origin.
fn circumcircle(start: Point, mid: Point, end: Point) -> Option<(Point, f64)> {
    let determinant = 2.0 * area(start, mid, end);
    if determinant == 0.0 {
        return None;
    }
    let [u, v] = [mid[0] - start[0], mid[1] - start[1]];
    let [s, t] = [end[0] - start[0], end[1] - start[1]];
    let to_mid = u.mul_add(u, v * v);
    let to_end = s.mul_add(s, t * t);
    let dx = to_mid.mul_add(t, -to_end * v) / determinant;
    let dy = to_end.mul_add(u, -to_mid * s) / determinant;
    Some(([start[0] + dx, start[1] + dy], dx.hypot(dy)))
}

// Called only after checking point counts. Repeat at export resolution to
// catch coincident vertices and arcs that flatten when rounded to nanometres.
fn check_shape(
    drawing: &FootprintDrawing,
    points: &[Point],
    fits: impl Fn(Point, f64) -> bool,
) -> Result<(), &'static str> {
    let arc = |i: usize| {
        circumcircle(points[i], points[i + 1], points[i + 2])
            .is_some_and(|(center, radius)| fits(center, radius))
    };
    let first = points[0];
    let second = points[1];
    let valid = match drawing.kind {
        DrawingKind::Line => geometry::length(first, second) > EPS,
        DrawingKind::Rect => (0..2).all(|axis| (first[axis] - second[axis]).abs() > EPS),
        DrawingKind::Circle => {
            let radius = geometry::length(first, second);
            radius > EPS && fits(first, radius)
        }
        DrawingKind::Arc => arc(0),
        DrawingKind::Curve => points.iter().any(|&p| geometry::length(first, p) > EPS),
        DrawingKind::Poly => {
            let mut next = 0;
            for &i in &drawing.arcs {
                if i < next || i > points.len() - 3 || !arc(i) {
                    return Err(
                        "Invalid polygon arc. Use ordered, distinct start, mid and end triples.",
                    );
                }
                next = i + 3;
            }
            // Repeating the start at the end is legal, as are shared arc endpoints.
            points
                .iter()
                .find(|&&p| geometry::length(first, p) > EPS)
                .is_some_and(|&other| points.iter().any(|&p| area(first, other, p) != 0.0))
        }
    };
    if !valid {
        return Err("Degenerate geometry or an out-of-range circle or arc.");
    }
    Ok(())
}

pub(super) fn check_export(package: &Package, origin: Point) -> Result<(), String> {
    let round = |value: f64| (value * 1_000_000.0).round_ties_even() / 1_000_000.0;
    let origin = origin.map(round);
    let mut points = Vec::new();
    for (index, graphic) in package.graphics.iter().enumerate() {
        let drawing = &graphic.drawing;
        points.clear();
        points.extend(drawing.points.iter().map(|&p| p.map(round)));
        let fits = |p, radius: f64| {
            let [x, y] = geometry::center(origin, package.rotation, p);
            round(drawing.width).mul_add(0.5, x.abs().max(y.abs()) + radius) <= 2_147.483_647
        };
        if !points.iter().all(|&p| fits(p, 0.0)) || check_shape(drawing, &points, fits).is_err() {
            return Err(format!(
                "{} footprint graphic {} collapses at nanometre resolution or exceeds KiCad's coordinate range.",
                package.reference,
                index + 1
            ));
        }
    }
    Ok(())
}
