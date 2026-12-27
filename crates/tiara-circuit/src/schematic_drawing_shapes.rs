//! Renderer-independent SVG for drafts printed without measured UI fragments.
use std::fmt::Write as _;

use super::{Bounds, PrintItem, UNITS_PER_SQUARE, at, between};
use crate::schematic_document::{Shape, ShapeKind};

type Pair = (f32, f32);

pub(super) fn item(shape: &Shape) -> PrintItem {
    let mut bounds = between(shape.from, shape.to);
    let Bounds {
        left,
        top,
        right,
        bottom,
    } = bounds;
    let width = right - left;
    let height = bottom - top;
    let mid_x = left.midpoint(right);
    let geometry = match shape.kind {
        ShapeKind::Rectangle => {
            format!(r#"rect x="{left}" y="{top}" width="{width}" height="{height}""#)
        }
        ShapeKind::Ellipse => format!(
            r#"ellipse cx="{mid_x}" cy="{}" rx="{}" ry="{}""#,
            top.midpoint(bottom),
            width / 2.0,
            height / 2.0
        ),
        ShapeKind::Polygon => {
            let list = if shape.points.is_empty() {
                format!("{mid_x},{top} {right},{bottom} {left},{bottom}")
            } else {
                let mut list = String::new();
                for &point in &shape.points {
                    let (x, y) = at(point);
                    let _ = write!(list, "{x},{y} ");
                }
                list
            };
            format!(r#"polygon points="{list}""#)
        }
        kind => {
            let path = path_data(kind, at(shape.from), at(shape.to), &mut bounds);
            format!(r#"path d="{path}""#)
        }
    };
    PrintItem {
        svg: format!(r#"<{geometry} fill="none" stroke="black" stroke-linejoin="round"/>"#),
        bounds: bounds.grow(1.0),
    }
}

const fn include(bounds: &mut Bounds, x: f32, y: f32) {
    bounds.left = bounds.left.min(x);
    bounds.right = bounds.right.max(x);
    bounds.top = bounds.top.min(y);
    bounds.bottom = bounds.bottom.max(y);
}

fn path_data(kind: ShapeKind, (x, y): Pair, (tx, ty): Pair, bounds: &mut Bounds) -> String {
    let (dx, dy) = (tx - x, ty - y);
    let length = dx.hypot(dy);
    let sweep = u8::from(dx * dy > 0.0);
    let mut path = format!("M{x} {y}");
    if length == 0.0 {
        return path;
    }
    let (ux, uy) = match kind {
        ShapeKind::Arc => {
            return format!("{path} A{} {} 0 0 {sweep} {tx} {ty}", dx.abs(), dy.abs());
        }
        ShapeKind::ArrowRoundedCorner if dx != 0.0 && dy != 0.0 => {
            let r = (2.0 * UNITS_PER_SQUARE).min(dx.abs()).min(dy.abs());
            let enter = (-dx.signum()).mul_add(r, tx);
            let exit = dy.signum().mul_add(r, y);
            let _ = write!(path, " H{enter} A{r} {r} 0 0 {sweep} {tx} {exit} V{ty}");
            (0.0, dy.signum())
        }
        ShapeKind::ArrowCircular => {
            let r = length * std::f32::consts::FRAC_1_SQRT_2;
            let _ = write!(path, " A{r} {r} 0 0 1 {tx} {ty}");
            // The centre is half a chord to the right of the oriented segment.
            // A shallow chord crosses a y extremum, a steep one an x extremum.
            let cx = (-0.5_f32).mul_add(dy, x.midpoint(tx));
            let cy = 0.5_f32.mul_add(dx, y.midpoint(ty));
            if dx.abs() >= dy.abs() {
                include(bounds, cx, (-dx.signum()).mul_add(r, cy));
            } else {
                include(bounds, dy.signum().mul_add(r, cx), cy);
            }
            ((dx - dy) / (2.0 * r), (dy + dx) / (2.0 * r))
        }
        ShapeKind::ArrowLinear | ShapeKind::ArrowRoundedCorner => {
            let _ = write!(path, " L{tx} {ty}");
            (dx / length, dy / length)
        }
        _ => return format!("{path} L{tx} {ty}"),
    };
    let head = length.min(8.0);
    let base_x = (-head).mul_add(ux, tx);
    let base_y = (-head).mul_add(uy, ty);
    for side in [-0.5 * head, 0.5 * head] {
        let px = (-side).mul_add(uy, base_x);
        let py = side.mul_add(ux, base_y);
        include(bounds, px, py);
        let _ = write!(path, " M{tx} {ty} L{px} {py}");
    }
    path
}
