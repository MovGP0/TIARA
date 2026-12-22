//! Configured source ranges used by analyzer sweep controls.

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ConfiguredSourceRange {
    pub start: f64,
    pub stop: f64,
    pub numeric_format: u16,
    pub unit: Option<String>,
}

impl ConfiguredSourceRange {
    fn available(&self) -> Option<SourceRange> {
        Some(SourceRange {
            start: self.start,
            stop: self.stop,
            numeric_format: self.numeric_format,
            unit: self.unit.clone()?,
        })
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct SourceRangeConfiguration {
    pub primary: ConfiguredSourceRange,
    pub secondary: ConfiguredSourceRange,
    pub secondary_enabled: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SourceRange {
    pub start: f64,
    pub stop: f64,
    pub numeric_format: u16,
    pub unit: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct SourceRanges {
    pub primary: Option<SourceRange>,
    pub secondary: Option<SourceRange>,
}

/// Reads the configured primary and optional secondary source ranges.
///
/// Reimplements Ghidra function `FUN_0153b700` at `0x0153B700`. Selector zero
/// reads the source-range configuration. A missing primary unit omits the
/// primary range. A missing or disabled secondary unit omits the secondary
/// range. Every other selector is a no-op and returns `None`.
///
/// Rust's standard [`Option`] type represents both recovered null-unit checks,
/// so no external configuration or nullable-value crate is required.
#[must_use]
pub fn read_configured_source_ranges(
    configuration: &SourceRangeConfiguration,
    selector: u32,
) -> Option<SourceRanges> {
    if selector != 0 {
        return None;
    }

    Some(SourceRanges {
        primary: configuration.primary.available(),
        secondary: configuration
            .secondary_enabled
            .then(|| configuration.secondary.available())
            .flatten(),
    })
}

#[cfg(test)]
#[path = "source_ranges_tests.rs"]
mod source_ranges_tests;
