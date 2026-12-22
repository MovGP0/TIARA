//! Typed comparison profiles for the recovered export-dialog defaults.

use crate::analysis_request::{AnalysisSettings, Spacing, StartingPoint};
use crate::expression;

use super::{AnalysisKind, AnalysisSelection, AnalysisSettingsGroup, create_spice_export_dialog};

/// Preselects only the analysis groups that differ from the reference settings.
///
/// The field set follows `FUN_01bae540`, not complete dialog-object equality.
/// When no group differs, the recovered rule selects Transient.
/// Counts use exact numeric values without narrowing the owned port's wider
/// count range to the legacy record's sixteen-bit fields. Native records and
/// native reference defaults are not decoded by this adapter.
///
/// # Errors
/// Refuses an invalid numeric comparison field without running an analysis.
pub fn analysis_selection(
    live: &AnalysisSettings,
    reference: &AnalysisSettings,
) -> Result<AnalysisSelection, String> {
    let live = groups(live)?;
    let reference = groups(reference)?;
    // Target visibility is applied separately by SpiceTarget::offered.
    let (changed, _) = create_spice_export_dialog(live.each_ref(), reference.each_ref(), true);
    let mut selection = AnalysisSelection::default();
    selection.set(AnalysisKind::Transient, changed.first);
    selection.set(AnalysisKind::DcTransfer, changed.second);
    selection.set(AnalysisKind::AcTransfer, changed.third);
    Ok(selection)
}

fn number(field: &str, text: &str) -> Result<f64, String> {
    if text.len() <= 256
        && let Ok(value) = expression::evaluate(text)
        && value.is_finite()
    {
        return Ok(value);
    }
    Err(format!(
        "{field} needs a finite number for export preselection."
    ))
}

fn points(field: &str, text: &str, ac_fallback: bool) -> Result<f64, String> {
    if text.len() > 256 {
        return Err(format!("{field} is too long for export preselection."));
    }
    let count = text
        .trim()
        .parse::<u32>()
        .ok()
        .or_else(|| ac_fallback.then_some(100));
    count
        .filter(|count| (1..=100_000).contains(count))
        .map(f64::from)
        .ok_or_else(|| format!("{field} needs 1 through 100000 points for export preselection."))
}

fn groups(settings: &AnalysisSettings) -> Result<[AnalysisSettingsGroup; 3], String> {
    let transient = &settings.transient;
    let dc = &settings.dc_transfer;
    let ac = &settings.ac_transfer;
    Ok([
        AnalysisSettingsGroup {
            // Global record +0x2ad: (radio index + 1) modulo 3.
            bytes: vec![match transient.starting_point {
                StartingPoint::CalculateOperatingPoint => 1,
                StartingPoint::UseInitialConditions => 2,
                StartingPoint::ZeroInitialValues => 0,
            }],
            // +0x2b0 and +0x2b8. Draw excitation and switch model are omitted.
            values: vec![
                number("Transient Start display", &transient.start_display)?,
                number("Transient End display", &transient.end_display)?,
            ],
            ..AnalysisSettingsGroup::default()
        },
        AnalysisSettingsGroup {
            // +0x260/262/26a and +0x272/274/27c: both counts and numeric ranges.
            values: vec![
                points("DC Main count", &dc.main.points, false)?,
                number("DC Main start", &dc.main.start)?,
                number("DC Main end", &dc.main.end)?,
                points("DC Nested count", &dc.nested.points, false)?,
                number("DC Nested start", &dc.nested.start)?,
                number("DC Nested end", &dc.nested.end)?,
            ],
            // +0x7ce is the main input. +0x7d6 (nested input), both spacing
            // bytes and enable/hysteresis/fine flags are not compared.
            text: dc.main.input.clone(),
            ..AnalysisSettingsGroup::default()
        },
        AnalysisSettingsGroup {
            // +0x39d: spacing. Diagram flags and loop-gain preference are omitted.
            bytes: vec![match ac.sweep_type {
                Spacing::Linear => 0,
                Spacing::Logarithmic => 1,
            }],
            // +0x38b/38d/395: count and both frequencies. The current typed AC
            // request uses 100 when the integer text cannot be parsed.
            values: vec![
                points("AC count", &ac.points, true)?,
                number("AC start frequency", &ac.start_frequency)?,
                number("AC end frequency", &ac.end_frequency)?,
            ],
            ..AnalysisSettingsGroup::default()
        },
    ])
}

#[cfg(test)]
mod tests;
