use super::{Item, Mount, Point, Result, Shape, Spec, invalid};
use std::collections::BTreeSet;

const MAX_ITEMS: usize = 4096;
const MAX_MM: f64 = 1000.0;
const PRECISION: f64 = 1_000_000.0;

fn rounded(value: f64) -> f64 {
    let ticks = (value * PRECISION).round();
    if ticks == 0.0 { 0.0 } else { ticks / PRECISION }
}

fn value(input: f64, limit: f64) -> Result<f64> {
    if !(-limit..=limit).contains(&input) {
        return Err(invalid(format!(
            "Enter a finite value between -{limit} and {limit}."
        )));
    }
    Ok(rounded(input))
}

fn positive(dimension: &mut f64) -> Result<()> {
    *dimension = value(*dimension, MAX_MM)?;
    if *dimension <= 0.0 {
        return Err(invalid(
            "Dimensions must be positive at nanometre precision.",
        ));
    }
    Ok(())
}

fn distance(a: Point, b: Point) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

fn locate(point: &mut Point, origin: Point) -> Result<()> {
    for (coordinate, shift) in point.iter_mut().zip(origin) {
        value(*coordinate, MAX_MM)?;
        *coordinate = value(*coordinate - shift, MAX_MM)?;
    }
    Ok(())
}

fn same(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.5 / PRECISION
}

fn copper(size: &mut Point, shape: Shape, drill: Option<Point>) -> Result<()> {
    for side in size.iter_mut() {
        positive(side)?;
    }
    if shape == Shape::Circle && !same(size[0], size[1]) {
        return Err(invalid(
            "Circular pads need equal width and height on every layer.",
        ));
    }
    if let Some(hole) = drill
        && (hole[0] >= size[0] || hole[1] >= size[1])
    {
        return Err(invalid(
            "The drill must fit strictly inside every copper layer.",
        ));
    }
    Ok(())
}

// The vertical envelope is also used to place the reference and value
// labels outside the drawing. Include both faces of any through-hole pad.
#[derive(Clone, Copy, Default)]
pub(super) struct Bounds {
    pub top: f64,
    pub bottom: f64,
}

impl Bounds {
    fn include(&mut self, [x, y]: Point, extent_x: f64, extent_y: f64) -> Result<()> {
        if !(x.abs() + extent_x <= 2147.0 && y.abs() + extent_y <= 2145.0) {
            return Err(invalid(
                "Drawing or annotation exceeds the KiCad coordinate range.",
            ));
        }
        self.top = self.top.min(y - extent_y);
        self.bottom = self.bottom.max(y + extent_y);
        Ok(())
    }

    fn rotated(&mut self, at: Point, [width, height]: Point, rotation: f64) -> Result<()> {
        let (sin, cos) = rotation.to_radians().sin_cos();
        self.include(
            at,
            width.mul_add(cos.abs(), height * sin.abs()) / 2.0,
            height.mul_add(cos.abs(), width * sin.abs()) / 2.0,
        )
    }

    fn pad(&mut self, item: &mut Item, origin: Point) -> Result<()> {
        let Item::Pad {
            mount,
            shape,
            at,
            size,
            rotation,
            drill,
            inner_size,
            paste,
            ..
        } = item
        else {
            return Err(invalid("Expected a pad."));
        };
        locate(at, origin)?;
        *rotation = value(*rotation, 360.0)?;
        if *mount == Mount::ThroughHole {
            if *paste {
                return Err(invalid("Through-hole pads do not use paste."));
            }
            for side in drill
                .as_mut()
                .ok_or_else(|| invalid("Enter both drill dimensions."))?
            {
                positive(side)?;
            }
        } else if drill.is_some() || inner_size.is_some() {
            return Err(invalid(
                "Only through-hole pads have a drill or inner copper.",
            ));
        }
        for face in std::iter::once(size).chain(inner_size.iter_mut()) {
            copper(face, *shape, *drill)?;
            self.rotated(*at, *face, *rotation)?;
        }
        Ok(())
    }

    fn arc(&mut self, start: Point, mid: Point, end: Point, half: f64) -> Result<()> {
        // Use the entire circumcircle for conservative annotation clearance.
        let delta = |p: Point| [p[0] - start[0], p[1] - start[1]];
        let [mx, my] = delta(mid);
        let [ex, ey] = delta(end);
        let cross = mx.mul_add(ey, -my * ex);
        // Even identical input vectors can leave an FMA rounding residue
        // when the second product is large. Reject unstable centres too.
        let tolerance = 8.0 * f64::EPSILON * (mx * ey).abs().max((my * ex).abs());
        if cross.abs() <= tolerance.max(1e-14) {
            return Err(invalid("An arc needs three distinct non-collinear points."));
        }
        let m2 = mx.mul_add(mx, my * my) / (2.0 * cross);
        let e2 = ex.mul_add(ex, ey * ey) / (2.0 * cross);
        let center = [
            start[0] + m2.mul_add(ey, -e2 * my),
            start[1] + e2.mul_add(mx, -m2 * ex),
        ];
        let radius = distance(center, start) + half;
        self.include(center, radius, radius)
    }

    fn item(&mut self, item: &mut Item, origin: Point) -> Result<()> {
        let rectangle = matches!(item, Item::Rect { .. });
        match item {
            Item::Pad { .. } => self.pad(item, origin),
            Item::Line {
                start, end, width, ..
            }
            | Item::Rect {
                start, end, width, ..
            } => {
                locate(start, origin)?;
                locate(end, origin)?;
                positive(width)?;
                let coincident = [same(start[0], end[0]), same(start[1], end[1])];
                if coincident == [true, true] || (coincident.contains(&true) && rectangle) {
                    return Err(invalid(
                        "Lines need distinct endpoints and rectangles need two positive dimensions.",
                    ));
                }
                let half = *width / 2.0;
                self.include(*start, half, half)?;
                self.include(*end, half, half)
            }
            Item::Circle {
                center, end, width, ..
            } => {
                locate(center, origin)?;
                locate(end, origin)?;
                positive(width)?;
                let radius = distance(*center, *end);
                if radius <= 0.0 {
                    return Err(invalid("A circle needs a positive radius."));
                }
                let extent = radius + *width / 2.0;
                self.include(*center, extent, extent)
            }
            Item::Arc {
                start,
                mid,
                end,
                width,
                ..
            } => {
                locate(start, origin)?;
                locate(mid, origin)?;
                locate(end, origin)?;
                positive(width)?;
                self.arc(*start, *mid, *end, *width / 2.0)
            }
            Item::Text {
                at,
                rotation,
                size,
                width,
                text,
                ..
            } => {
                locate(at, origin)?;
                *rotation = value(*rotation, 360.0)?;
                positive(size)?;
                positive(width)?;
                if *width > *size / 2.0 {
                    return Err(invalid(
                        "Text stroke width must not exceed half the font size.",
                    ));
                }
                // Allow two em per character and a full stroke of overhang.
                let count = u32::try_from(text.chars().count()).map_err(std::io::Error::other)?;
                let envelope = [
                    (2.0 * f64::from(count)).mul_add(*size, *width),
                    (*size).mul_add(2.0, *width),
                ];
                self.rotated(*at, envelope, *rotation)
            }
        }
    }
}

fn copies(item: &Item, numbers: &mut BTreeSet<String>) -> Result<usize> {
    let layers = match item {
        Item::Pad { number, .. } => {
            if !(1..=64).contains(&number.len())
                || !number.bytes().all(|b| b.is_ascii_alphanumeric())
            {
                return Err(invalid(
                    "Use 1–64 ASCII letters or digits for each pad number.",
                ));
            }
            if !numbers.insert(number.to_ascii_uppercase()) {
                return Err(invalid(format!("Duplicate pad number {number}.")));
            }
            return Ok(1);
        }
        Item::Text { text, .. }
            if text.len() > 1024
                || text.trim().is_empty()
                || text.chars().count() > 256
                || text.contains(char::is_control)
                || text.contains(['\u{2028}', '\u{2029}']) =>
        {
            return Err(invalid(
                "Use a single line of 1–256 characters for footprint text.",
            ));
        }
        Item::Line { layers, .. }
        | Item::Rect { layers, .. }
        | Item::Circle { layers, .. }
        | Item::Arc { layers, .. }
        | Item::Text { layers, .. } => layers,
    };
    let mut seen = BTreeSet::new();
    if layers.is_empty()
        || layers.len() > 6
        || layers.iter().any(|name| {
            !matches!(
                name.as_str(),
                "F.SilkS" | "B.SilkS" | "F.Fab" | "B.Fab" | "F.CrtYd" | "B.CrtYd"
            ) || !seen.insert(name)
        })
    {
        return Err(invalid(
            "Choose distinct front or back silkscreen, fabrication or courtyard layers.",
        ));
    }
    Ok(layers.len())
}

pub(super) fn normalize(spec: &Spec) -> Result<(Vec<Item>, Bounds)> {
    for coordinate in spec.origin {
        value(coordinate, MAX_MM)?;
    }
    let mut remaining = MAX_ITEMS;
    let mut bounds = Bounds::default();
    let mut numbers = BTreeSet::new();
    let mut normalized = Vec::new();
    for item in &spec.items {
        remaining = remaining
            .checked_sub(copies(item, &mut numbers)?)
            .ok_or_else(|| invalid("The footprint exceeds 4096 items across layers."))?;
        let mut item = item.clone();
        bounds.item(&mut item, spec.origin)?;
        normalized.push(item);
    }
    Ok((normalized, bounds))
}
