//! Flash outlines all wind in the same direction, so a nonzero fill
//! produces their union even when several apertures overlap.
use std::f64::consts::{FRAC_PI_2, PI, TAU};

use tiara_artwork::{ApertureShape, Point};
use wasm_bindgen::JsValue;
use web_sys::Path2d;

pub(super) fn circle(path: &Path2d, at: Point, radius: f64) -> Result<(), JsValue> {
    if radius > 0.0 {
        path.move_to(at.x + radius, at.y);
        path.arc(at.x, at.y, radius, 0.0, TAU)?;
        path.close_path();
    }
    Ok(())
}

pub(super) fn flash(path: &Path2d, at: Point, shape: &ApertureShape) -> Result<(), JsValue> {
    match *shape {
        ApertureShape::Circle { diameter } => circle(path, at, diameter / 2.0)?,
        ApertureShape::Rectangle { width, height } if width > 0.0 && height > 0.0 => {
            path.rect(at.x - width / 2.0, at.y - height / 2.0, width, height);
        }
        ApertureShape::Obround { width, height } if width > 0.0 && height > 0.0 => {
            obround(path, at, width, height)?;
        }
        ApertureShape::Polygon {
            diameter,
            vertices,
            rotation_degrees,
        } if diameter > 0.0 && vertices >= 3 => {
            let radius = diameter / 2.0;
            for index in 0..vertices {
                let angle = (rotation_degrees + f64::from(index) * 360.0 / f64::from(vertices))
                    .to_radians();
                let (sin, cos) = angle.sin_cos();
                let x = radius.mul_add(cos, at.x);
                let y = radius.mul_add(sin, at.y);
                if index == 0 {
                    path.move_to(x, y);
                } else {
                    path.line_to(x, y);
                }
            }
            path.close_path();
        }
        _ => {}
    }
    Ok(())
}

fn obround(path: &Path2d, at: Point, width: f64, height: f64) -> Result<(), JsValue> {
    let radius = width.min(height) / 2.0;
    if width >= height {
        let reach = width / 2.0 - radius;
        path.move_to(at.x + reach, at.y - radius);
        path.arc(at.x + reach, at.y, radius, -FRAC_PI_2, FRAC_PI_2)?;
        path.line_to(at.x - reach, at.y + radius);
        path.arc(at.x - reach, at.y, radius, FRAC_PI_2, 3.0 * FRAC_PI_2)?;
    } else {
        let reach = height / 2.0 - radius;
        path.move_to(at.x + radius, at.y + reach);
        path.arc(at.x, at.y + reach, radius, 0.0, PI)?;
        path.line_to(at.x - radius, at.y - reach);
        path.arc(at.x, at.y - reach, radius, PI, TAU)?;
    }
    path.close_path();
    Ok(())
}
