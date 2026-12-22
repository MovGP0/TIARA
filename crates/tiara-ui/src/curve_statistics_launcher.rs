//! Curve-only selection gate for the tolerance statistics dialog.

use crate::analysis_results::{
    AnalysisCurveRippleHost, AnalysisCurveStatisticsHost, AnalysisObjectHandle, CurveRenderSample,
    CurveStatistics, PhaseCrossingMagnitude, PhaseMarginResult,
    calculate_curve_ripple_in_current_range, calculate_curve_statistics_in_current_range,
    find_zero_crossing, magnitude_at_phase_crossing, phase_margin_at_zero_db_crossing,
};
use tiara_core::complex_parameter::ComplexPoint;

pub const NO_SELECTED_CURVE_MESSAGE: &str = "There is no selected curve";
const CURVE_SELECTION: u8 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StatisticsCurveHandle(pub u64);

pub trait CurveStatisticsLauncherHost {
    fn show_statistics_dialog(&mut self, curves: &[StatisticsCurveHandle]);
    fn show_selection_error(&mut self, message: &'static str);
}

pub trait SelectedCurveStatisticsHost: AnalysisCurveStatisticsHost {
    fn is_curve(&mut self, object: AnalysisObjectHandle) -> bool;
    fn show_selection_error(&mut self, message: &'static str);
}

pub trait SelectedCurveCrossingHost {
    fn is_curve(&mut self, object: AnalysisObjectHandle) -> bool;
    fn curve_samples(&mut self, curve: AnalysisObjectHandle) -> Vec<CurveRenderSample>;
    fn provider_bounds(&mut self, curve: AnalysisObjectHandle) -> (f64, f64);
    fn show_selection_error(&mut self, message: &'static str);
}

pub trait SelectedCurveGainMarginHost {
    fn is_curve(&mut self, object: AnalysisObjectHandle) -> bool;
    fn complex_samples(&mut self, curve: AnalysisObjectHandle) -> Vec<ComplexPoint>;
    fn provider_bounds(&mut self, curve: AnalysisObjectHandle) -> (f64, f64);
    fn evaluate_response(&mut self, curve: AnalysisObjectHandle, coordinate: f64) -> (f64, f64);
    fn show_selection_error(&mut self, message: &'static str);
}

pub trait SelectedCurvePhaseMarginHost {
    fn is_curve(&mut self, object: AnalysisObjectHandle) -> bool;
    fn complex_samples(&mut self, curve: AnalysisObjectHandle) -> Vec<ComplexPoint>;
    fn provider_bounds(&mut self, curve: AnalysisObjectHandle) -> (f64, f64);
    fn evaluate_response(&mut self, curve: AnalysisObjectHandle, coordinate: f64) -> (f64, f64);
    fn show_selection_error(&mut self, message: &'static str);
}

pub trait SelectedCurveRippleReportHost: AnalysisCurveRippleHost {
    fn is_curve(&mut self, object: AnalysisObjectHandle) -> bool;
    fn curve_name(&mut self, curve: AnalysisObjectHandle) -> String;
    fn format_scalar(&mut self, value: f64) -> String;
    fn show_selection_error(&mut self, message: &'static str);
}

/// Implements Ghidra function `FUN_01ae67f0` at `0x01AE67F0`.
///
/// Opens the existing Iced statistics dialog only when the complete diagram
/// selection category is exactly curve-only. The full selected-curve snapshot
/// is passed to the dialog. Every other category, including empty and mixed
/// selections, displays the common no-selected-curve message.
pub fn open_curve_statistics_for_selection(
    selection_category: u8,
    selected: &[StatisticsCurveHandle],
    host: &mut impl CurveStatisticsLauncherHost,
) -> bool {
    if selection_category == CURVE_SELECTION {
        host.show_statistics_dialog(selected);
        true
    } else {
        host.show_selection_error(NO_SELECTED_CURVE_MESSAGE);
        false
    }
}

/// Implements Ghidra function `FUN_01ae68a0` at `0x01AE68A0`.
///
/// Requires the complete selection category to be exactly curve-only, then
/// verifies and calculates statistics for item zero through the existing
/// current-range statistics implementation. The result contains signed and
/// absolute averages, RMS, and covered X limits. A non-curve category shows
/// the common Iced-facing selection error. A failed item-zero type check
/// returns no statistics without that message.
pub fn calculate_first_selected_curve_statistics(
    selection_category: u8,
    selected: &[AnalysisObjectHandle],
    host: &mut impl SelectedCurveStatisticsHost,
) -> Option<CurveStatistics> {
    if selection_category != CURVE_SELECTION {
        host.show_selection_error(NO_SELECTED_CURVE_MESSAGE);
        return None;
    }

    let curve = selected.first().copied()?;
    if !host.is_curve(curve) {
        return None;
    }
    Some(calculate_curve_statistics_in_current_range(curve, host))
}

/// Implements Ghidra function `FUN_01ae69f0` at `0x01AE69F0`.
///
/// Requires the complete selection category to be curve-only, verifies item
/// zero, and returns its first bounded 0 dB crossing through the existing Rust
/// crossing finder. A category mismatch shows the common Iced-facing
/// selection error. An absent item, failed curve-type check, or missing
/// crossing returns `None` without that message.
pub fn find_first_selected_curve_zero_db_crossing(
    selection_category: u8,
    selected: &[AnalysisObjectHandle],
    host: &mut impl SelectedCurveCrossingHost,
) -> Option<f64> {
    if selection_category != CURVE_SELECTION {
        host.show_selection_error(NO_SELECTED_CURVE_MESSAGE);
        return None;
    }

    let curve = selected.first().copied()?;
    if !host.is_curve(curve) {
        return None;
    }
    let samples = host.curve_samples(curve);
    let (lower, upper) = host.provider_bounds(curve);
    find_zero_crossing(&samples, lower, upper)
}

/// Implements Ghidra function `FUN_01ae6af0` at `0x01AE6AF0`.
///
/// Requires the complete selection category to be curve-only, verifies item
/// zero, and calculates its gain-margin magnitude at the requested phase by
/// using the existing bounded phase-crossing implementation. A category
/// mismatch shows the common Iced-facing selection error. An absent item,
/// failed curve-type check, or missing crossing returns `None` without that
/// message.
pub fn calculate_first_selected_curve_gain_margin(
    selection_category: u8,
    selected: &[AnalysisObjectHandle],
    requested_phase: f64,
    host: &mut impl SelectedCurveGainMarginHost,
) -> Option<PhaseCrossingMagnitude> {
    if selection_category != CURVE_SELECTION {
        host.show_selection_error(NO_SELECTED_CURVE_MESSAGE);
        return None;
    }

    let curve = selected.first().copied()?;
    if !host.is_curve(curve) {
        return None;
    }
    let samples = host.complex_samples(curve);
    let (lower, upper) = host.provider_bounds(curve);
    magnitude_at_phase_crossing(&samples, requested_phase, lower, upper, |coordinate| {
        host.evaluate_response(curve, coordinate)
    })
}

/// Implements Ghidra function `FUN_01ae6c10` at `0x01AE6C10`.
///
/// Requires the complete selection category to be curve-only, verifies item
/// zero, and calculates its phase margin at the first bounded 0 dB crossing by
/// using the existing Rust implementation. A category mismatch shows the
/// common Iced-facing selection error. An absent item, failed curve-type check,
/// or missing crossing returns `None` without that message.
pub fn calculate_first_selected_curve_phase_margin(
    selection_category: u8,
    selected: &[AnalysisObjectHandle],
    reference_phase: f64,
    host: &mut impl SelectedCurvePhaseMarginHost,
) -> Option<PhaseMarginResult> {
    if selection_category != CURVE_SELECTION {
        host.show_selection_error(NO_SELECTED_CURVE_MESSAGE);
        return None;
    }

    let curve = selected.first().copied()?;
    if !host.is_curve(curve) {
        return None;
    }
    let samples = host.complex_samples(curve);
    let (lower, upper) = host.provider_bounds(curve);
    phase_margin_at_zero_db_crossing(&samples, reference_phase, lower, upper, |coordinate| {
        host.evaluate_response(curve, coordinate)
    })
}

/// Implements Ghidra function `FUN_01ae6d30` at `0x01AE6D30`.
///
/// Requires an exact curve-only selection and builds a fixed-width report for
/// every compatible selected curve. Each row contains the curve name plus its
/// absolute and relative ripple over the current X range. A category mismatch
/// shows the common Iced-facing selection error. A curve-only category with no
/// compatible rows returns `None` without that message.
pub fn build_selected_curve_ripple_report(
    selection_category: u8,
    selected: &[AnalysisObjectHandle],
    headers: [&str; 3],
    host: &mut impl SelectedCurveRippleReportHost,
) -> Option<Vec<String>> {
    if selection_category != CURVE_SELECTION {
        host.show_selection_error(NO_SELECTED_CURVE_MESSAGE);
        return None;
    }

    let mut rows = Vec::new();
    for curve in selected.iter().copied() {
        if !host.is_curve(curve) {
            continue;
        }
        let name = host.curve_name(curve);
        let ripple = calculate_curve_ripple_in_current_range(curve, host);
        let absolute = host.format_scalar(ripple.absolute);
        let relative = host.format_scalar(ripple.relative);
        rows.push(format!("{name:<16} {absolute:<18} {relative:<18}"));
    }

    if rows.is_empty() {
        return None;
    }
    rows.insert(
        0,
        format!("{:<16} {:<18} {:<18}", headers[0], headers[1], headers[2]),
    );
    Some(rows)
}

#[cfg(test)]
#[path = "curve_statistics_launcher_tests.rs"]
mod curve_statistics_launcher_tests;
