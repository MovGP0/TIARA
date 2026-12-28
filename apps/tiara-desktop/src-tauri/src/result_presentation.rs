use serde::{Deserialize, Serialize};
use tiara_core::user_settings::UserSettings;

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ResultDefaults {
    pub curve_width: u8,
    pub vector_style: u8,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum DefaultChange {
    Width { value: u8 },
    VectorStyle { value: u8 },
}

pub struct ResultPreferences {
    settings: UserSettings,
}

impl ResultPreferences {
    #[must_use]
    pub const fn new(settings: UserSettings) -> Self {
        Self { settings }
    }

    #[must_use]
    pub fn current(&self) -> ResultDefaults {
        let read = |key, maximum| {
            self.settings
                .get(key)
                .and_then(|text| text.parse::<u8>().ok())
                .filter(|value| *value <= maximum)
                .unwrap_or(0)
        };
        ResultDefaults {
            curve_width: read("Result.DefaultCurveWidth", 6),
            vector_style: read("Result.VectorStyle", 3),
        }
    }

    /// Changes one preference with the reference's best-effort storage behavior.
    /// # Errors
    /// Refuses widths and vector-label styles outside the reference choices.
    pub fn change(&mut self, change: DefaultChange) -> Result<ResultDefaults, String> {
        let (key, value) = match change {
            DefaultChange::Width { value } if value <= 6 => ("Result.DefaultCurveWidth", value),
            DefaultChange::VectorStyle { value } if (1..=3).contains(&value) => {
                ("Result.VectorStyle", value)
            }
            DefaultChange::Width { .. } => {
                return Err("Default curve width must be between 0 and 6".into());
            }
            DefaultChange::VectorStyle { .. } => {
                return Err("Vector label style must be 1, 2 or 3".into());
            }
        };
        self.settings.set(key, &value.to_string());
        Ok(self.current())
    }

    #[must_use]
    pub fn drawing_pen(&self, kind: DrawingKind) -> DrawingPen {
        self.settings
            .get(kind.pen_key())
            .and_then(|json| serde_json::from_str::<DrawingPen>(json).ok())
            .filter(|pen| pen.validate().is_ok())
            .unwrap_or_default()
    }

    /// Validates and remembers the pen for new annotations of this kind.
    ///
    /// # Errors
    /// Rejects invalid colors and widths before any preferences change.
    pub fn change_drawing_pen(
        &mut self,
        kind: DrawingKind,
        pen: DrawingPen,
    ) -> Result<DrawingPen, String> {
        pen.validate()?;
        let json = serde_json::to_string(&pen).map_err(|why| why.to_string())?;
        self.settings.set(kind.pen_key(), &json);
        Ok(pen)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PenStyle {
    Solid,
    Dash,
    Dot,
    DashDot,
    DashDotDot,
    Clear,
    InsideFrame,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DrawingKind {
    Line,
    Circle,
}

impl DrawingKind {
    const fn pen_key(self) -> &'static str {
        match self {
            Self::Line => "Result.LinePen",
            Self::Circle => "Result.CirclePen",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DrawingPen {
    pub color: Option<String>,
    pub line_style: PenStyle,
    pub line_width: u8,
}

impl Default for DrawingPen {
    fn default() -> Self {
        // The recovered Delphi TColor is 0x00FF0000 (blue in BGR order).
        Self {
            color: Some("#0000ff".into()),
            line_style: PenStyle::Solid,
            line_width: 2,
        }
    }
}

impl DrawingPen {
    pub(crate) fn validate(&self) -> Result<(), String> {
        validate_pen(self.color.as_deref(), self.line_width, "Drawing")
    }
}

fn validate_pen(color: Option<&str>, width: u8, name: &str) -> Result<(), String> {
    if width > 6 {
        return Err(format!("{name} width must be between 0 and 6"));
    }
    if color.is_some_and(|color| {
        color.len() != 7
            || !color.starts_with('#')
            || !color.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit)
    }) {
        return Err(format!("{name} color must be #RRGGBB or the theme color"));
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BusDisplay {
    pub numbers: u8,
    /// MSB-first, matching the displayed names and states.
    pub checked: Vec<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Markers {
    pub marker: u8,
    pub count: i32,
    pub size: i32,
}

use tiara_core::diagram_persistence::tdr::AnalogOptions;

impl From<AnalogOptions> for Markers {
    fn from(options: AnalogOptions) -> Self {
        Self {
            marker: options.marker,
            count: options.count,
            size: options.size,
        }
    }
}

impl From<Markers> for AnalogOptions {
    fn from(options: Markers) -> Self {
        Self {
            marker: options.marker,
            count: options.count,
            size: options.size,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CurvePresentation {
    pub title: String,
    pub color: Option<String>,
    pub line_style: PenStyle,
    pub line_width: u8,
    pub visible: bool,
    pub range_offset: Option<String>,
    pub selected_channels: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bus: Option<BusDisplay>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub markers: Option<Markers>,
    // Horizontal offset is a display transform. The native payload contains
    // marker parameters and the original samples, never displaced data.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shift: Option<f64>,
}

impl CurvePresentation {
    /// Validates a staged standard-curve edit before any visible state changes.
    /// # Errors
    /// Names unsupported bindings and malformed presentation values.
    pub fn validated(self) -> Result<Self, String> {
        if self.title.len() > 1024 {
            return Err("Curve title must not exceed 1024 bytes".into());
        }
        validate_pen(self.color.as_deref(), self.line_width, "Curve")?;
        if let Some(bus) = &self.bus {
            if bus.numbers > 3 || !(1..=100).contains(&bus.checked.len()) {
                return Err("Invalid digital bus representation or member count.".into());
            }
            if self.markers.is_some() || self.shift.is_some() {
                return Err("Digital buses cannot use analog marker or shift settings.".into());
            }
        }
        if let Some(markers) = self.markers {
            AnalogOptions::from(markers)
                .validate()
                .map_err(|why| why.to_string())?;
        }
        if self.shift.is_some_and(|x| !x.is_finite()) {
            return Err("Curve shift must be finite.".into());
        }
        if self.range_offset.is_some() {
            return Err("Range-offset geometry is not connected for solver-table curves".into());
        }
        if !self.selected_channels.is_empty() {
            return Err("Channel binding is not connected for solver-table curves".into());
        }
        Ok(self)
    }
}

#[cfg(test)]
#[path = "result_presentation_tests.rs"]
mod result_presentation_tests;
