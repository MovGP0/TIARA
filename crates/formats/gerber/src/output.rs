//! External RS-274X output records and their text encoder (TIARA-8a4.36.55).
//!
//! Records hold integers: lengths in nanometres and rotations in
//! microdegrees, so encoding is exact and never rounds again. The encoder
//! writes `%FSLAX46Y46*%` with `%MOMM*%`: four integer and six decimal digits.

use super::{MAX_BYTES, invalid};
use std::{fmt, fmt::Write as _, io};

/// One artwork layer: aperture dictionary, then statements in file order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layer {
    pub apertures: Vec<ApertureDefinition>,
    pub statements: Vec<Statement>,
}

/// `%ADD<code><template>*%`. Codes start at 10 as RS-274X requires.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ApertureDefinition {
    pub code: u32,
    pub template: Template,
}

/// Standard aperture templates without holes. Sizes are nanometres.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Template {
    Circle {
        diameter: i64,
    },
    Rectangle {
        x: i64,
        y: i64,
    },
    Obround {
        x: i64,
        y: i64,
    },
    Polygon {
        diameter: i64,
        vertices: u8,
        microdegrees: i64,
    },
}

/// Absolute position in nanometres.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Coordinate {
    pub x: i64,
    pub y: i64,
}

/// Graphics statements. Interpolation is always linear (`G01`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Statement {
    LoadPolarity { clear: bool },
    SelectAperture(u32),
    Move(Coordinate),
    Interpolate(Coordinate),
    Flash(Coordinate),
    RegionStart,
    RegionEnd,
}

/// Fixed-point value with six decimals, written without trailing zeros.
struct Decimal(i64);

impl fmt::Display for Decimal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sign = if self.0 < 0 { "-" } else { "" };
        let magnitude = self.0.unsigned_abs();
        let whole = magnitude / 1_000_000;
        let fraction = format!("{:06}", magnitude % 1_000_000);
        let fraction = fraction.trim_end_matches('0');
        if fraction.is_empty() {
            write!(f, "{sign}{whole}")
        } else {
            write!(f, "{sign}{whole}.{fraction}")
        }
    }
}

struct Text(String);

impl Text {
    fn line(&mut self, args: fmt::Arguments<'_>) -> io::Result<()> {
        self.0
            .write_fmt(args)
            .map_err(|_| invalid("Could not format a Gerber statement."))?;
        self.0.push('\n');
        if self.0.len() > MAX_BYTES {
            return Err(invalid("Gerber export exceeds 8 MiB."));
        }
        Ok(())
    }
}

/// Encodes a complete layer, ending with `M02*`.
///
/// # Errors
/// Reports output beyond [`MAX_BYTES`]. No partial text is returned.
pub fn encode(layer: &Layer) -> io::Result<Vec<u8>> {
    let mut text = Text(String::from("%FSLAX46Y46*%\n%MOMM*%\n"));
    for ApertureDefinition { code, template } in &layer.apertures {
        match *template {
            Template::Circle { diameter } => {
                text.line(format_args!("%ADD{code}C,{}*%", Decimal(diameter)))?;
            }
            Template::Rectangle { x, y } => {
                text.line(format_args!("%ADD{code}R,{}X{}*%", Decimal(x), Decimal(y)))?;
            }
            Template::Obround { x, y } => {
                text.line(format_args!("%ADD{code}O,{}X{}*%", Decimal(x), Decimal(y)))?;
            }
            Template::Polygon {
                diameter,
                vertices,
                microdegrees,
            } => text.line(format_args!(
                "%ADD{code}P,{}X{vertices}X{}*%",
                Decimal(diameter),
                Decimal(microdegrees)
            ))?,
        }
    }
    text.line(format_args!("G01*"))?;
    for statement in &layer.statements {
        match *statement {
            Statement::LoadPolarity { clear } => {
                text.line(format_args!("%LP{}*%", if clear { 'C' } else { 'D' }))?;
            }
            Statement::SelectAperture(code) => text.line(format_args!("D{code}*"))?,
            Statement::Move(Coordinate { x, y }) => text.line(format_args!("X{x}Y{y}D02*"))?,
            Statement::Interpolate(Coordinate { x, y }) => {
                text.line(format_args!("X{x}Y{y}D01*"))?;
            }
            Statement::Flash(Coordinate { x, y }) => text.line(format_args!("X{x}Y{y}D03*"))?,
            Statement::RegionStart => text.line(format_args!("G36*"))?,
            Statement::RegionEnd => text.line(format_args!("G37*"))?,
        }
    }
    text.line(format_args!("M02*"))?;
    Ok(text.0.into_bytes())
}
