//! Validated presentation for solver-table and archived diagram axes.

use serde::{Deserialize, Serialize};

#[cfg(any(feature = "desktop", test))]
pub mod font_picker;

#[cfg(test)]
#[path = "result_axis/font_picker_tests.rs"]
mod font_picker_tests;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AxisScale {
    Linear,
    Logarithmic,
    Decibels,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AxisNumberFormat {
    General,
    Fixed,
    Scientific,
    Decimal,
    Engineering,
    ArchiveScientific,
}

impl AxisNumberFormat {
    const fn uses_archive_numbering(self) -> bool {
        matches!(
            self,
            Self::Decimal | Self::Engineering | Self::ArchiveScientific
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "Independent EquationFont style flags"
)]
pub struct AxisFont {
    pub family: String,
    pub size_points: u16,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strikeout: bool,
    pub color: Option<String>,
}

impl AxisFont {
    fn validate(&self) -> Result<(), String> {
        self.validate_for("Axis")
    }

    pub(crate) fn validate_for(&self, owner: &str) -> Result<(), String> {
        if self.family.trim().is_empty() || self.family.len() > 256 {
            return Err(format!("{owner} font family must contain 1 to 256 bytes"));
        }
        if !(1..=144).contains(&self.size_points) {
            return Err(format!(
                "{owner} font size must be between 1 and 144 points"
            ));
        }
        if self.color.as_ref().is_some_and(|color| {
            !matches!(color.len(), 7 | 9)
                || !color.starts_with('#')
                || !color.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit)
        }) {
            return Err(format!(
                "{owner} font color must be #RRGGBB, #RRGGBBAA or the theme color"
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AxisPresentation {
    pub lower: f64,
    pub upper: f64,
    pub scale: AxisScale,
    pub divisions: u32,
    pub precision: u8,
    pub number_format: AxisNumberFormat,
    pub divide_by_factor: f64,
    pub title: String,
    pub axis_font: AxisFont,
    pub number_font: AxisFont,
    pub manual_scale: bool,
}

impl AxisPresentation {
    /// Validates the complete staged edit. Equal endpoints follow `FUN_01ad4310`.
    /// # Errors
    /// Refuses unsupported numeric ranges, fonts and presentation limits.
    pub fn validated(mut self) -> Result<Self, String> {
        if matches!(
            self.lower.partial_cmp(&self.upper),
            Some(std::cmp::Ordering::Equal)
        ) {
            self.upper = self.lower + 1e-9;
        }
        if !self.lower.is_finite()
            || !self.upper.is_finite()
            || !(self.upper - self.lower).is_finite()
            || self.lower >= self.upper
        {
            return Err("Axis limits must be finite and lower must be less than upper".into());
        }
        if self.scale == AxisScale::Logarithmic && self.lower <= 0.0 {
            return Err("Logarithmic axis limits must be positive".into());
        }
        if self.scale == AxisScale::Logarithmic && self.lower.log10() >= self.upper.log10() {
            return Err("Logarithmic axis limits must have a representable span".into());
        }
        if !(1..=20).contains(&self.divisions) {
            return Err("Axis divisions must be between 1 and 20".into());
        }
        if self.precision > 15
            || (self.precision == 0 && self.number_format == AxisNumberFormat::General)
        {
            return Err(
                "Axis precision must be 1 to 15 for General, or 0 to 15 for the other formats"
                    .into(),
            );
        }
        let automatic_factor =
            self.number_format.uses_archive_numbering() && self.divide_by_factor == 0.0;
        if !self.divide_by_factor.is_finite() || (self.divide_by_factor <= 0.0 && !automatic_factor)
        {
            return Err("Axis division factor must be finite and positive".into());
        }
        if !automatic_factor
            && (!(self.lower / self.divide_by_factor).is_finite()
                || !(self.upper / self.divide_by_factor).is_finite())
        {
            return Err("Axis labels exceed the supported number range".into());
        }
        if self.title.len() > 1024 {
            return Err("Axis title must not exceed 1024 bytes".into());
        }
        self.axis_font.validate()?;
        self.number_font.validate()?;
        Ok(self)
    }
}

#[cfg(test)]
#[path = "result_axis_tests.rs"]
mod result_axis_tests;
