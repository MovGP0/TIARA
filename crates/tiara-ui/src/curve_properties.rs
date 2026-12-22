//! Typed staging and commit flow for diagram curve properties.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CurveHandle(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CurveDialogGroup {
    SharedSelection,
    SingleCurve,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CurveProperties {
    pub title: String,
    pub color: u32,
    pub line_style: u8,
    pub line_width: u8,
    pub visible: bool,
    pub range_offset: Option<f64>,
    pub selected_channels: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DiagramCurve {
    pub handle: CurveHandle,
    pub owner_type: Option<u8>,
    pub properties: CurveProperties,
}

#[derive(Debug, Clone, PartialEq)]
pub enum CurveDialogResult {
    Cancelled,
    Accepted(CurveProperties),
}

pub trait CurvePropertiesDialogHost {
    fn show_curve_properties(
        &mut self,
        group: CurveDialogGroup,
        staged: CurveProperties,
    ) -> CurveDialogResult;
    fn recalculate_curve(&mut self, curve: CurveHandle);
    fn render_diagram(&mut self);
}

/// Implements Ghidra function `FUN_01ad5480` at `0x01AD5480`.
///
/// Finds the owner of the first selected curve and stages that curve in the
/// matching dialog group. A missing owner and cancellation are silent no-ops.
/// For owner types 0, 5, and 6, acceptance applies the staged display settings
/// to all selected curves. Other owner types update only the first curve. The
/// accepted path recalculates each changed curve and redraws the diagram.
pub fn edit_selected_curve_properties(
    curves: &mut [DiagramCurve],
    selected: &[CurveHandle],
    host: &mut impl CurvePropertiesDialogHost,
) -> bool {
    let Some(first_handle) = selected.first().copied() else {
        return false;
    };
    let Some(first_curve) = curves.iter().find(|curve| curve.handle == first_handle) else {
        return false;
    };
    let Some(owner_type) = first_curve.owner_type else {
        return false;
    };
    let group = dialog_group(owner_type);
    let staged = first_curve.properties.clone();
    let CurveDialogResult::Accepted(accepted) = host.show_curve_properties(group, staged) else {
        return false;
    };

    let targets = if group == CurveDialogGroup::SharedSelection {
        selected
    } else {
        std::slice::from_ref(&first_handle)
    };
    for handle in targets {
        if let Some(curve) = curves.iter_mut().find(|curve| curve.handle == *handle) {
            curve.properties = accepted.clone();
            host.recalculate_curve(*handle);
        }
    }
    host.render_diagram();
    true
}

#[must_use]
pub const fn dialog_group(owner_type: u8) -> CurveDialogGroup {
    match owner_type {
        0 | 5 | 6 => CurveDialogGroup::SharedSelection,
        _ => CurveDialogGroup::SingleCurve,
    }
}

#[cfg(test)]
#[path = "curve_properties_tests.rs"]
mod curve_properties_tests;
