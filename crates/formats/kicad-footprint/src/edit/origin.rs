//! Translate the library coordinate frame by changing only the affected
//! numeric atoms. Never move a drill or a primitive inside its pad frame.
use super::{MAX_DOCUMENT, Node, Result, document, parse_document, protect, tag, validate};
use std::fmt::Write;

mod fields;

const NM: f64 = 1_000_000.0;
const LIMIT: f64 = 2_147_483_647.0;

// Integer nanometres (including sums of two signed 32-bit coordinates) are
// exactly representable. Allow only the roundoff of scaling an f64 by 10^6.
fn nanometres(value: f64) -> Result<f64> {
    let scaled = value * NM;
    let rounded = scaled.round();
    if !value.is_finite() || rounded.abs() > LIMIT {
        return Err("Origin or position exceeds the KiCad coordinate limit.".into());
    }
    if (scaled - rounded).abs() > 2.0 * f64::EPSILON * scaled.abs() {
        return Err("Use coordinates on the KiCad grid (at most six decimals in mm).".into());
    }
    Ok(rounded)
}

#[derive(Clone, Copy)]
struct Shift {
    x: f64,
    y: f64,
}

impl Shift {
    fn coordinate(node: &Node, index: usize, delta: f64) -> Result<f64> {
        let next = nanometres(node.number(index).map_err(|why| why.to_string())?)? + delta;
        if next.abs() > LIMIT {
            return Err("Moving the origin would exceed the KiCad coordinate limit.".into());
        }
        Ok(next / NM)
    }

    fn translated(self, source: &str, key: &str, out: &mut String) -> Result<()> {
        let (node, spans) = parse_document(source, key).map_err(|why| why.to_string())?;
        let mut cursor = 0;
        if matches!(
            key,
            "at" | "start" | "mid" | "end" | "center" | "xy" | "xyz"
        ) {
            // 2D footprint coordinates grow down the page. A 3D model's
            // translation is in the assembly frame, where Y grows upward.
            let vertical = if key == "xyz" { -self.y } else { self.y };
            for (index, delta) in [(1, self.x), (2, vertical)] {
                let value = Self::coordinate(&node, index, delta)?;
                let span = &spans[index];
                if source[span.clone()].starts_with('"') {
                    return Err("Quoted position coordinates are unsupported.".into());
                }
                if delta != 0.0 {
                    out.push_str(&source[cursor..span.start]);
                    out.push_str(&value.to_string());
                    cursor = span.end;
                }
            }
        } else {
            if key == "arc" {
                validate::unique(&node, &[])?;
            }
            for (item, span) in node.items().iter().zip(spans).skip(1) {
                if item.text().is_some() {
                    continue;
                }
                let field = item.at(0).ok_or("Malformed footprint field.")?;
                if fields::translate(key, field)? {
                    out.push_str(&source[cursor..span.start]);
                    self.translated(&source[span.clone()], field, out)?;
                    cursor = span.end;
                }
            }
            if key == "model" && node.child("offset").is_none() {
                // A missing transform means zero offset. Make the new offset
                // explicit without changing the model path, scale or rotation.
                cursor = source.len() - 1;
                out.push_str(&source[..cursor]);
                let [x, y] = [self.x, -self.y].map(|n| if n == 0.0 { 0.0 } else { n / NM });
                write!(out, " (offset (xyz {x} {y} 0))").map_err(|why| why.to_string())?;
            }
        }
        out.push_str(&source[cursor..]);
        if out.len() > MAX_DOCUMENT {
            return Err("Recentered footprint exceeds 16 MiB.".into());
        }
        Ok(())
    }
}

/// Move the local origin to `(x, y)` in mm, measured in the old top-view
/// coordinate frame. Pad-local geometry and orientation stay unchanged.
///
/// # Errors
/// Refuses misplaced or ambiguous records, unsupported geometry, unsafe
/// coordinate precision and changes to component or electrical identity.
pub fn recenter(source: &str, x: f64, y: f64) -> Result<String> {
    let shift = Shift {
        x: -nanometres(x)?,
        y: -nanometres(y)?,
    };
    let (root, spans) = document(source)?;
    if shift.x == 0.0 && shift.y == 0.0 {
        return Ok(source.into());
    }
    let mut out = String::with_capacity(source.len());
    let mut cursor = 0;
    for (node, span) in root.items().iter().zip(spans).skip(2) {
        if !fields::spatial(node)? {
            continue;
        }
        let key = tag(node);
        validate::record(node).map_err(|why| format!("Cannot move {key}: {why}"))?;
        out.push_str(&source[cursor..span.start]);
        cursor = span.end;
        let start = out.len();
        shift.translated(&source[span], key, &mut out)?;
        let (next, _) = parse_document(&out[start..], key).map_err(|why| why.to_string())?;
        protect::check(Some(node), Some(&next), false)?;
        validate::record(&next).map_err(|why| format!("Invalid translated {key}: {why}"))?;
    }
    out.push_str(&source[cursor..]);
    drop(root);
    let (result, _) = document(&out)?;
    protect::verify(&result)?;
    Ok(out)
}
