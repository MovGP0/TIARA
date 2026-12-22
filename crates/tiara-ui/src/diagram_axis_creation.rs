//! Axis creation from selected diagram curves.

use crate::diagram_selection::CURVE_CATEGORY;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AxisCreationCurveHandle(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AxisCreationPlotHandle(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CreatedAxisHandle(pub u64);

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CurveRange {
    pub lower: f64,
    pub upper: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct YAxisCurveCandidate {
    pub handle: AxisCreationCurveHandle,
    pub plot: AxisCreationPlotHandle,
    pub current_y_axis: CreatedAxisHandle,
    pub current_y_axis_has_twin: bool,
    pub scale_mode: u8,
    pub range: CurveRange,
    pub color: u32,
    pub caption: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct YAxisSeed {
    pub scale_mode: u8,
    pub range: CurveRange,
    pub color: u32,
    pub caption: String,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct XAxisCurveCandidate {
    pub handle: AxisCreationCurveHandle,
    pub plot: AxisCreationPlotHandle,
    pub current_x_axis: CreatedAxisHandle,
    pub range: CurveRange,
}

pub trait DiagramYAxisCreationHost {
    fn normalize_y_axis_range(&mut self, range: CurveRange) -> CurveRange;
    fn create_y_axis(&mut self, plot: AxisCreationPlotHandle, seed: YAxisSeed)
    -> CreatedAxisHandle;
    fn plot_supports_twin_axis(&mut self, plot: AxisCreationPlotHandle) -> bool;
    fn attach_y_axis(
        &mut self,
        plot: AxisCreationPlotHandle,
        current_axis: CreatedAxisHandle,
        new_axis: CreatedAxisHandle,
        as_twin: bool,
    );
    fn transfer_curve_y_axis(
        &mut self,
        curve: AxisCreationCurveHandle,
        old_axis: CreatedAxisHandle,
        new_axis: CreatedAxisHandle,
    );
    fn recalculate_plot(&mut self, plot: AxisCreationPlotHandle);
    fn refresh_plot(&mut self, plot: AxisCreationPlotHandle);
    fn redraw_diagram(&mut self);
}

pub trait DiagramXAxisCreationHost {
    fn normalize_x_axis_range(&mut self, range: CurveRange) -> CurveRange;
    fn create_linear_x_axis(
        &mut self,
        plot: AxisCreationPlotHandle,
        range: CurveRange,
    ) -> CreatedAxisHandle;
    fn attach_x_axis(&mut self, plot: AxisCreationPlotHandle, new_axis: CreatedAxisHandle);
    fn transfer_curve_x_axis(
        &mut self,
        curve: AxisCreationCurveHandle,
        old_axis: CreatedAxisHandle,
        new_axis: CreatedAxisHandle,
    );
    fn disable_automatic_x_axis_adjustment(&mut self);
    fn recalculate_plot(&mut self, plot: AxisCreationPlotHandle);
    fn refresh_plot(&mut self, plot: AxisCreationPlotHandle);
    fn redraw_diagram(&mut self);
    fn serialize_manual_scale_if_needed(&mut self);
}

/// Implements Ghidra function `FUN_01ad72b0` at `0x01AD72B0`.
///
/// Creates a Y axis only for a curve-only selection whose members share one
/// plot. The optional Twin mode also requires the first curve's current Y axis
/// to have no Twin. The new axis inherits the first curve's scale, color, and
/// caption and spans every selected curve range. Every selected curve then
/// moves from its old Y axis to the new axis. Optional refresh runs last.
pub fn create_y_axis_from_selected_curves(
    selection_category: u8,
    selected: &[YAxisCurveCandidate],
    refresh: bool,
    prefer_twin: bool,
    host: &mut impl DiagramYAxisCreationHost,
) -> Option<CreatedAxisHandle> {
    if selection_category != CURVE_CATEGORY {
        return None;
    }
    let first = selected.first()?;
    if selected.iter().any(|curve| curve.plot != first.plot) {
        return None;
    }
    if prefer_twin && first.current_y_axis_has_twin {
        return None;
    }

    let range = selected
        .iter()
        .skip(1)
        .fold(first.range, |range, curve| CurveRange {
            lower: range.lower.min(curve.range.lower),
            upper: range.upper.max(curve.range.upper),
        });
    let seed = YAxisSeed {
        scale_mode: first.scale_mode,
        range: host.normalize_y_axis_range(range),
        color: first.color,
        caption: first.caption.clone(),
    };
    let new_axis = host.create_y_axis(first.plot, seed);
    let as_twin = prefer_twin && host.plot_supports_twin_axis(first.plot);
    host.attach_y_axis(first.plot, first.current_y_axis, new_axis, as_twin);
    for curve in selected {
        host.transfer_curve_y_axis(curve.handle, curve.current_y_axis, new_axis);
    }

    if refresh {
        host.recalculate_plot(first.plot);
        host.refresh_plot(first.plot);
        host.redraw_diagram();
    }
    Some(new_axis)
}

/// Implements Ghidra function `FUN_01ad78b0` at `0x01AD78B0`.
///
/// Creates a linear X axis only for a curve-only selection whose members share
/// one plot. The new range spans the selected curve data. The axis is added to
/// the plot before every selected curve moves from its old X axis. Creation
/// disables automatic X-axis adjustment, optionally refreshes the plot, and
/// always performs the recovered manual-scale serialization check.
pub fn create_x_axis_from_selected_curves(
    selection_category: u8,
    selected: &[XAxisCurveCandidate],
    refresh: bool,
    host: &mut impl DiagramXAxisCreationHost,
) -> Option<CreatedAxisHandle> {
    if selection_category != CURVE_CATEGORY {
        return None;
    }
    let first = selected.first()?;
    if selected.iter().any(|curve| curve.plot != first.plot) {
        return None;
    }

    let range = selected
        .iter()
        .skip(1)
        .fold(first.range, |range, curve| CurveRange {
            lower: range.lower.min(curve.range.lower),
            upper: range.upper.max(curve.range.upper),
        });
    let range = host.normalize_x_axis_range(range);
    let new_axis = host.create_linear_x_axis(first.plot, range);
    host.attach_x_axis(first.plot, new_axis);
    for curve in selected {
        host.transfer_curve_x_axis(curve.handle, curve.current_x_axis, new_axis);
    }
    host.disable_automatic_x_axis_adjustment();

    if refresh {
        host.recalculate_plot(first.plot);
        host.refresh_plot(first.plot);
        host.redraw_diagram();
    }
    host.serialize_manual_scale_if_needed();
    Some(new_axis)
}

#[cfg(test)]
#[path = "diagram_axis_creation_tests.rs"]
mod diagram_axis_creation_tests;
