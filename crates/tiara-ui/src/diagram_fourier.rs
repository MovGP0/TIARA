//! Fourier analysis dispatch for selected diagram curve members.

use crate::analysis_results::FourierAnalysisMode;
use crate::diagram_selection::CURVE_CATEGORY;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FourierMemberHandle(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FourierSeriesHandle(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FourierReferenceHandle(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SelectedFourierMember {
    pub handle: FourierMemberHandle,
    pub series: FourierSeriesHandle,
    pub reference: FourierReferenceHandle,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FourierCurveOwner {
    pub curve_type: u8,
    pub members: Vec<FourierMemberHandle>,
}

pub trait DiagramFourierHost {
    fn show_selection_required_error(&mut self);
    fn open_fourier_series(
        &mut self,
        series: FourierSeriesHandle,
        reference: FourierReferenceHandle,
    );
    fn open_fourier_spectrum(
        &mut self,
        series: FourierSeriesHandle,
        reference: FourierReferenceHandle,
    );
}

pub trait ComponentParameterViewerHost {
    fn open_component_parameters(
        &mut self,
        series: FourierSeriesHandle,
        reference: FourierReferenceHandle,
    );
}

/// Implements Ghidra function `FUN_01ad6030` at `0x01AD6030`.
///
/// Uses selected item zero, finds its containing curve, and accepts only the
/// recovered curve type zero. An empty selection reports the common selection
/// error. Missing membership and unsupported owner types return silently. A
/// supported member supplies its series and reference handles to the requested
/// Fourier Series or Frequency Spectrum dialog.
pub fn dispatch_selected_fourier_analysis(
    selection: &[SelectedFourierMember],
    owners: &[FourierCurveOwner],
    mode: FourierAnalysisMode,
    host: &mut impl DiagramFourierHost,
) -> bool {
    let Some(selected) = selection.first() else {
        host.show_selection_required_error();
        return false;
    };
    let Some(owner) = owners
        .iter()
        .find(|owner| owner.members.contains(&selected.handle))
    else {
        return false;
    };
    if owner.curve_type != 0 {
        return false;
    }

    match mode {
        FourierAnalysisMode::Series => {
            host.open_fourier_series(selected.series, selected.reference);
        }
        FourierAnalysisMode::Spectrum => {
            host.open_fourier_spectrum(selected.series, selected.reference);
        }
    }
    true
}

/// Implements Ghidra function `FUN_01ad6200` at `0x01AD6200`.
///
/// Opens the Component Parameters viewer only for an exact curve-only
/// selection whose first member belongs to a recovered type-zero curve. A
/// category mismatch, empty selection, missing owner, or rejected owner type
/// is a silent no-op. This function does not modify diagram data.
pub fn open_selected_component_parameters(
    selection_category: u8,
    selection: &[SelectedFourierMember],
    owners: &[FourierCurveOwner],
    host: &mut impl ComponentParameterViewerHost,
) -> bool {
    if selection_category != CURVE_CATEGORY {
        return false;
    }
    let Some(selected) = selection.first() else {
        return false;
    };
    let Some(owner) = owners
        .iter()
        .find(|owner| owner.members.contains(&selected.handle))
    else {
        return false;
    };
    if owner.curve_type != 0 {
        return false;
    }

    host.open_component_parameters(selected.series, selected.reference);
    true
}

#[cfg(test)]
#[path = "diagram_fourier_tests.rs"]
mod diagram_fourier_tests;
