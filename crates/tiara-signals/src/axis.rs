//! Axis quantities shared by the result model and chart codecs.

/// How an axis divides its range.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AxisScale {
    /// Recovered value 2: the range is divided by ratio.
    Logarithmic,
    /// Recovered value 3, and the value every unrecognised code falls to:
    /// the range is divided by difference.
    #[default]
    Linear,
}

impl AxisScale {
    /// Recovers a scale from the byte the axis stores.
    ///
    /// Part of Ghidra function `FUN_01cd3cd0` at `0x01CD3CD0`.
    ///
    /// Only one value means logarithmic. Everything else — including the two
    /// below it, which the recovered code lets fall through — behaves
    /// linearly, so an axis with an unset or unknown scale still works.
    #[must_use]
    pub const fn from_code(code: u8) -> Self {
        if code == 2 {
            Self::Logarithmic
        } else {
            Self::Linear
        }
    }
}

/// A closed range on an axis.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AxisRange {
    /// The low end.
    pub minimum: f64,
    /// The high end.
    pub maximum: f64,
}

impl AxisRange {
    /// Builds a range.
    #[must_use]
    pub const fn new(minimum: f64, maximum: f64) -> Self {
        Self { minimum, maximum }
    }

    /// How wide it is.
    #[must_use]
    pub fn span(self) -> f64 {
        self.maximum - self.minimum
    }

    /// How wide it is measured by ratio rather than difference.
    #[must_use]
    pub fn log_span(self) -> f64 {
        self.maximum.log10() - self.minimum.log10()
    }

    /// Whether this range already shows every part of another.
    ///
    /// Part of Ghidra function `FUN_01cd3740` at `0x01CD3740`.
    #[must_use]
    pub fn contains(self, other: Self) -> bool {
        self.minimum <= other.minimum && other.maximum <= self.maximum
    }

    /// Widens this range to take in another.
    ///
    /// Part of Ghidra function `FUN_01cd3400` at `0x01CD3400`.
    #[must_use]
    pub const fn union(self, other: Self) -> Self {
        Self {
            minimum: self.minimum.min(other.minimum),
            maximum: self.maximum.max(other.maximum),
        }
    }
}
