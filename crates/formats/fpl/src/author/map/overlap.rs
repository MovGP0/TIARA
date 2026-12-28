//! Check both the source and the actual FPL contours. A rectangle has
//! independently rounded corners; a circle has a rounded centre and radius.
use super::{Land, Result, invalid};
use crate::author::mil;
use tiara_parts::CopperFace;

struct Contour<'a> {
    number: &'a str,
    low: [f64; 2],
    high: [f64; 2],
    // A circle is a zero-area core expanded by its radius; a rectangle
    // has a nonzero core and zero expansion.
    radius: f64,
}

impl<'a> Contour<'a> {
    fn new(pad: &'a Land, face: &CopperFace, stored: bool) -> Result<Self> {
        let scalar = |value| {
            if stored {
                mil(value).map(f64::from)
            } else {
                Ok(value)
            }
        };
        let [x, y] = std::array::from_fn(|i| pad.at_mm[i] + face.offset_mm[i]);
        let [width, height] = face.size_mm.map(|v| v / 2.0);
        let (low, high, radius) = if face.shape == "circle" {
            let at = [scalar(x)?, scalar(y)?];
            let radius = scalar(width)?;
            if radius <= 0.0 {
                return Err(invalid("Copper circle is below the available precision"));
            }
            (at, at, radius)
        } else {
            let low = [scalar(x - width)?, scalar(y - height)?];
            let high = [scalar(x + width)?, scalar(y + height)?];
            if (0..2).any(|axis| low[axis] >= high[axis]) {
                return Err(invalid(
                    "Copper rectangle collapses at the available precision",
                ));
            }
            (low, high, 0.0)
        };
        if let Some(drill) = pad.drill_mm {
            let center = [scalar(pad.at_mm[0])?, scalar(pad.at_mm[1])?];
            let hole = scalar(drill / 2.0)?;
            let annulus = if radius > 0.0 {
                (center[0] - low[0]).hypot(center[1] - low[1]) + hole < radius
            } else {
                (0..2)
                    .all(|axis| center[axis] - hole > low[axis] && center[axis] + hole < high[axis])
            };
            if !annulus || hole <= 0.0 {
                return Err(invalid(
                    "The drill must leave copper on every face at FPL precision",
                ));
            }
        }
        Ok(Self {
            number: &pad.number,
            low,
            high,
            radius,
        })
    }

    fn touches(&self, other: &Self) -> bool {
        let [dx, dy] = std::array::from_fn(|i| {
            (self.low[i] - other.high[i])
                .max(other.low[i] - self.high[i])
                .max(0.0)
        });
        dx.hypot(dy) <= self.radius + other.radius
    }
}

fn layer(pads: &[Land], name: &str, stored: bool) -> Result<()> {
    let mut faces = Vec::new();
    let mut span = [0.0; 2];
    for pad in pads {
        if let Some(face) = pad.layers.iter().find(|f| f.layer == name) {
            let shape = Contour::new(pad, face, stored)
                .map_err(|why| invalid(&format!("Pad {} on {name}: {why}", pad.number)))?;
            for (i, total) in span.iter_mut().enumerate() {
                *total += 2.0_f64.mul_add(shape.radius, shape.high[i] - shape.low[i]);
            }
            faces.push(shape);
        }
    }
    // Sweep along the smaller aggregate projection, e.g. perpendicular
    // to the long axis in a row of parallel SMD fingers.
    let axis = usize::from(span[0] > span[1]);
    let begin = |face: &Contour<'_>| face.low[axis] - face.radius;
    faces.sort_unstable_by(|a, b| begin(a).total_cmp(&begin(b)));
    for (index, left) in faces.iter().enumerate() {
        for right in &faces[index + 1..] {
            if begin(right) > left.high[axis] + left.radius {
                break;
            }
            if left.touches(right) {
                let when = if stored {
                    "after rounding to FPL precision"
                } else {
                    "in the original footprint"
                };
                return Err(invalid(&format!(
                    "Pads {} and {} touch or overlap on {name} {when}.",
                    left.number, right.number
                )));
            }
        }
    }
    Ok(())
}

pub(super) fn check(pads: &[Land]) -> Result<()> {
    for name in ["F.Cu", "In1.Cu", "B.Cu"] {
        layer(pads, name, false)?;
        layer(pads, name, true)?;
    }
    Ok(())
}
