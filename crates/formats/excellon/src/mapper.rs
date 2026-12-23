// SPDX-License-Identifier: MIT
//! Translate parsed drill statements into ordered TIARA artwork. Units, digit
//! formats, zero modes, tools and modal axes are resolved here.
//!
//! Drill hits become dark circular flashes and `G85` slots become dark strokes with the
//! tool diameter as their width. Comments, machine directives, tool feeds and
//! speeds have no artwork equivalent and are dropped.

use crate::record::{
    DrillFile, FixedFormat, Line, Number, Position, Statement, ToolDefinition, Unit, ZeroMode,
};
use crate::{ExcellonError, MAX_COORDINATE_MM, MAX_DIAMETER_MM, MAX_MARKS};
use std::collections::BTreeMap;
use tiara_artwork::{ApertureShape, Artwork, Point, Primitive, PrimitivePolarity};
use tiara_format_ports::ImportMapper;

/// Maps a [`DrillFile`] to one artwork layer, or refuses it as a whole.
pub struct ArtworkMapper;

impl ImportMapper<DrillFile, Artwork> for ArtworkMapper {
    type Error = ExcellonError;

    fn to_model(&self, file: &DrillFile) -> Result<Artwork, ExcellonError> {
        let mut state = State::default();
        for line in file.preamble.iter().chain(&file.header) {
            if matches!(
                line.statement,
                Statement::ToolSelect(_) | Statement::Hit(_) | Statement::Slot { .. }
            ) {
                return Err(ExcellonError::unsupported(
                    line.number,
                    "tool selection or drilling in the header",
                ));
            }
            state.apply(line)?;
        }
        for line in &file.body {
            state.apply(line)?;
        }
        if file.end.is_none() {
            return Err(ExcellonError::MissingEnd);
        }
        if let Some(line) = file
            .trailer
            .iter()
            .find(|line| !matches!(line.statement, Statement::Comment(_)))
        {
            return Err(ExcellonError::unsupported(
                line.number,
                "data after the end of program",
            ));
        }
        Artwork::from_primitives(state.marks).ok_or(ExcellonError::NoMarks)
    }
}

#[derive(Default)]
struct State {
    unit: Option<Unit>,
    zeros: Option<ZeroMode>,
    format: Option<FixedFormat>,
    /// Tool diameters in millimetres.
    tools: BTreeMap<u32, f64>,
    tool: Option<u32>,
    /// Modal axes in millimetres.
    x: Option<f64>,
    y: Option<f64>,
    marks: Vec<Primitive>,
}

impl State {
    fn apply(&mut self, line: &Line) -> Result<(), ExcellonError> {
        let number = line.number;
        match &line.statement {
            Statement::Comment(_)
            | Statement::Directive(_)
            | Statement::Message(_)
            | Statement::Absolute
            | Statement::DrillMode
            | Statement::FormatVersion(2)
            | Statement::IncrementalInput(false) => Ok(()),
            Statement::FileFormat { format, .. } => self.set_format(*format, number),
            Statement::Units {
                unit,
                zeros,
                format,
            } => {
                self.set_unit(*unit, number)?;
                if let Some(zeros) = zeros {
                    self.set_zeros(*zeros, number)?;
                }
                if let Some(format) = format {
                    self.set_format(*format, number)?;
                }
                Ok(())
            }
            Statement::UnitCode(unit) => self.set_unit(*unit, number),
            Statement::ToolDefinition(tool) => self.define(tool, number),
            Statement::ToolSelect(0) => {
                self.tool = None;
                Ok(())
            }
            Statement::ToolSelect(tool) => self.select(*tool, number),
            Statement::Hit(position) => self.hit(position, number),
            Statement::Slot { start, end } => self.slot(start, end, number),
            Statement::FormatVersion(version) => Err(ExcellonError::unsupported(
                number,
                format!("format version FMAT,{version}"),
            )),
            Statement::IncrementalInput(true) | Statement::Incremental => Err(
                ExcellonError::unsupported(number, "incremental coordinates"),
            ),
            Statement::Unknown(text) => Err(ExcellonError::unsupported(
                number,
                format!("command {text}"),
            )),
        }
    }

    fn set_unit(&mut self, unit: Unit, line: usize) -> Result<(), ExcellonError> {
        if self.format.is_some() && self.unit.is_some_and(|old| old != unit) {
            return Err(ExcellonError::ambiguous(
                line,
                "units change while a fixed digit format is declared",
            ));
        }
        self.unit = Some(unit);
        Ok(())
    }

    fn set_zeros(&mut self, zeros: ZeroMode, line: usize) -> Result<(), ExcellonError> {
        if self.zeros.is_some_and(|old| old != zeros) {
            return Err(ExcellonError::ambiguous(
                line,
                "both LZ and TZ zero modes are declared",
            ));
        }
        self.zeros = Some(zeros);
        Ok(())
    }

    fn set_format(&mut self, format: FixedFormat, line: usize) -> Result<(), ExcellonError> {
        if let Some(old) = self.format
            && old != format
        {
            return Err(ExcellonError::ambiguous(
                line,
                format!(
                    "digit formats {}:{} and {}:{} conflict",
                    old.integer, old.decimal, format.integer, format.decimal
                ),
            ));
        }
        self.format = Some(format);
        Ok(())
    }

    fn define(&mut self, tool: &ToolDefinition, line: usize) -> Result<(), ExcellonError> {
        let number = tool.number;
        if number == 0 {
            return Err(ExcellonError::unsupported(
                line,
                "a definition of T0, which unloads the tool",
            ));
        }
        let unit = self.unit.ok_or_else(|| {
            ExcellonError::ambiguous(
                line,
                format!("tool T{number} precedes METRIC, INCH, M71 or M72"),
            )
        })?;
        if tool.diameter.fraction.is_none() {
            return Err(ExcellonError::ambiguous(
                line,
                format!("tool T{number} diameter has no decimal point"),
            ));
        }
        let diameter = decimal(&tool.diameter, line)? * unit.millimetres();
        let valid = diameter > 0.0 && diameter <= MAX_DIAMETER_MM;
        if !valid {
            return Err(ExcellonError::InvalidDiameter { line });
        }
        if let Some(old) = self.tools.insert(number, diameter)
            && (old - diameter).abs() > 1e-9
        {
            return Err(ExcellonError::ambiguous(
                line,
                format!("tool T{number} is redefined with another diameter"),
            ));
        }
        Ok(())
    }

    fn select(&mut self, tool: u32, line: usize) -> Result<(), ExcellonError> {
        if !self.tools.contains_key(&tool) {
            return Err(ExcellonError::UnknownTool { line, tool });
        }
        self.tool = Some(tool);
        Ok(())
    }

    fn diameter(&self, line: usize) -> Result<f64, ExcellonError> {
        let tool = self.tool.ok_or(ExcellonError::NoToolSelected { line })?;
        self.tools
            .get(&tool)
            .copied()
            .ok_or(ExcellonError::UnknownTool { line, tool })
    }

    fn hit(&mut self, position: &Position, line: usize) -> Result<(), ExcellonError> {
        let diameter = self.diameter(line)?;
        let point = self.resolve(position, self.x, self.y, line)?;
        self.x = Some(point.x);
        self.y = Some(point.y);
        self.push(Primitive::Flash {
            position: point,
            aperture: ApertureShape::Circle { diameter },
            polarity: PrimitivePolarity::Dark,
        })
    }

    fn slot(&mut self, start: &Position, end: &Position, line: usize) -> Result<(), ExcellonError> {
        let width = self.diameter(line)?;
        let from = self.resolve(start, self.x, self.y, line)?;
        let to = self.resolve(end, Some(from.x), Some(from.y), line)?;
        self.x = Some(to.x);
        self.y = Some(to.y);
        self.push(Primitive::Stroke {
            start: from,
            end: to,
            width,
            polarity: PrimitivePolarity::Dark,
        })
    }

    fn push(&mut self, mark: Primitive) -> Result<(), ExcellonError> {
        if self.marks.len() >= MAX_MARKS {
            return Err(ExcellonError::TooManyMarks);
        }
        self.marks.push(mark);
        Ok(())
    }

    /// Fills missing axes from `x` and `y`, the modal values in millimetres.
    fn resolve(
        &self,
        position: &Position,
        x: Option<f64>,
        y: Option<f64>,
        line: usize,
    ) -> Result<Point, ExcellonError> {
        let x = position
            .x
            .as_ref()
            .map(|n| self.coordinate(n, line))
            .transpose()?
            .or(x)
            .ok_or(ExcellonError::MissingAxis { line, axis: 'X' })?;
        let y = position
            .y
            .as_ref()
            .map(|n| self.coordinate(n, line))
            .transpose()?
            .or(y)
            .ok_or(ExcellonError::MissingAxis { line, axis: 'Y' })?;
        Ok(Point { x, y })
    }

    /// One coordinate in millimetres.
    fn coordinate(&self, number: &Number, line: usize) -> Result<f64, ExcellonError> {
        let unit = self.unit.ok_or_else(|| {
            ExcellonError::ambiguous(line, "coordinates precede METRIC, INCH, M71 or M72")
        })?;
        // Zero is zero in every digit format.
        let value = if number.fraction.is_some() || number.integer.bytes().all(|b| b == b'0') {
            decimal(number, line)?
        } else {
            self.fixed(number, line)?
        };
        let millimetres = value * unit.millimetres();
        if millimetres.is_finite() && millimetres.abs() <= MAX_COORDINATE_MM {
            Ok(millimetres)
        } else {
            Err(ExcellonError::OutOfRange { line })
        }
    }

    /// A coordinate without a decimal point, in source units.
    fn fixed(&self, number: &Number, line: usize) -> Result<f64, ExcellonError> {
        let digits = &number.integer;
        let format = self.format.ok_or_else(|| {
            ExcellonError::ambiguous(
                line,
                format!("coordinate {digits} has no decimal point and no declared digit format"),
            )
        })?;
        let zeros = self.zeros.ok_or_else(|| {
            ExcellonError::ambiguous(
                line,
                format!("coordinate {digits} has no decimal point and no LZ or TZ zero mode"),
            )
        })?;
        let integer = usize::from(format.integer);
        let width = integer + usize::from(format.decimal);
        if digits.len() > width {
            return Err(ExcellonError::syntax(
                line,
                format!(
                    "coordinate {digits} has more digits than the {}:{} format",
                    format.integer, format.decimal
                ),
            ));
        }
        let padded = match zeros {
            ZeroMode::Leading => format!("{digits:0<width$}"),
            ZeroMode::Trailing => format!("{digits:0>width$}"),
        };
        let (whole, fraction) = padded.split_at(integer);
        decimal(
            &Number {
                negative: number.negative,
                integer: whole.to_owned(),
                fraction: Some(fraction.to_owned()),
            },
            line,
        )
    }
}

/// A number read with its written or implied decimal point, in source units.
fn decimal(number: &Number, line: usize) -> Result<f64, ExcellonError> {
    let sign = if number.negative { "-" } else { "" };
    let fraction = number.fraction.as_deref().unwrap_or_default();
    format!("{sign}{}.{fraction}", number.integer)
        .parse::<f64>()
        .map_err(|_| {
            ExcellonError::syntax(
                line,
                format!("invalid number {}.{fraction}", number.integer),
            )
        })
}
