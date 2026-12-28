//! Generate a standalone, editable `KiCad` library footprint. Dimensions refer
//! to the top view with X to the right, Y down and the package centred at zero.
use serde::Deserialize;
use std::io::Result;
use tiara_kicad_sexpr::invalid;

mod encode;
mod layout;
#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "UPPERCASE")]
pub enum Family {
    Dip,
    Sip,
    Zip,
    Pga,
    Spga,
    Sop,
    Lcc,
    Qfp,
    Bga,
    Sbga,
}

impl Family {
    #[must_use]
    pub const fn through_hole(self) -> bool {
        matches!(
            self,
            Self::Dip | Self::Sip | Self::Zip | Self::Pga | Self::Spga
        )
    }

    #[must_use]
    pub const fn grid(self) -> bool {
        matches!(self, Self::Pga | Self::Spga | Self::Bga | Self::Sbga)
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Shape {
    Round,
    Square,
    Octagon,
    Rect,
    RoundRect,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Numbering {
    Numeric,
    Grid,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Unit {
    Mm,
    Mil,
}

/// Linear dimensions all use the same unit. Width is along X, length along Y.
///
/// For quad packages, count pins per side and give centre-to-centre spans.
/// For dual rows, pitch X is the row spacing. For ZIP, columns counts every
/// pin and pitch X is the step between consecutive pins, across both rows.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Spec {
    pub name: String,
    pub family: Family,
    pub unit: Unit,
    pub body_width: f64,
    pub body_length: f64,
    pub height: f64,
    /// Notch radius on DIP and SOP, corner cut on others. Zero omits it.
    pub mark: f64,
    pub columns: u32,
    pub rows: u32,
    pub pitch_x: f64,
    pub pitch_y: f64,
    pub span_x: f64,
    pub span_y: f64,
    pub pad_width: f64,
    pub pad_length: f64,
    pub shape: Shape,
    pub drill_width: f64,
    pub drill_length: f64,
    pub numbering: Numbering,
    pub clockwise: bool,
}

#[derive(Debug)]
struct Land {
    number: String,
    x: f64,
    y: f64,
    angle: i16,
}

impl Spec {
    /// Suggest a portable filename for the native save dialog.
    ///
    /// # Errors
    /// Rejects names containing path syntax, reserved names or nonportable characters.
    pub fn filename(&self) -> Result<String> {
        validate_name(&self.name)?;
        Ok(format!("{}.kicad_mod", self.name))
    }

    fn millimetres(&self) -> Result<Self> {
        let factor = match self.unit {
            Unit::Mm => 1.0,
            Unit::Mil => 0.0254,
        };
        let mut spec = self.clone();
        spec.unit = Unit::Mm;
        for dimension in [
            &mut spec.body_width,
            &mut spec.body_length,
            &mut spec.height,
            &mut spec.mark,
            &mut spec.pitch_x,
            &mut spec.pitch_y,
            &mut spec.span_x,
            &mut spec.span_y,
            &mut spec.pad_width,
            &mut spec.pad_length,
            &mut spec.drill_width,
            &mut spec.drill_length,
        ] {
            let mm = *dimension * factor;
            if !(0.0..=1000.0).contains(&mm) {
                return Err(invalid("Enter finite dimensions from 0 to 1000 mm."));
            }
            // Validate and write at the same nanometre precision.
            *dimension = (mm * 1_000_000.0).round() / 1_000_000.0;
        }
        Ok(spec)
    }
}

/// Generate a new footprint without reading or changing any existing library.
///
/// # Errors
/// Returns an error for unsafe names, invalid dimensions, unsupported pad
/// configurations, overlapping pads or numbering outside the package limits.
pub fn footprint(spec: &Spec) -> Result<String> {
    validate_name(&spec.name)?;
    let spec = spec.millimetres()?;
    let lands = layout::layout(&spec)?;
    encode::encode(&spec, &lands)
}

pub(super) fn validate_name(name: &str) -> Result<()> {
    // The same name is a KiCad identifier and the suggested filename.
    let stem = name
        .split('.')
        .next()
        .unwrap_or_default()
        .to_ascii_uppercase();
    let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || stem
            .strip_prefix("COM")
            .or_else(|| stem.strip_prefix("LPT"))
            .is_some_and(|n| matches!(n.as_bytes(), [b'1'..=b'9']));
    if name.len() > 128
        || stem.is_empty()
        || reserved
        || name.ends_with('.')
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'_' | b'.'))
    {
        return Err(invalid(
            "Choose a portable footprint name up to 128 characters using letters, digits, +, -, _ or an internal period.",
        ));
    }
    Ok(())
}
