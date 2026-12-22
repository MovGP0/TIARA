//! Coordination for selected diagram curve deletion.

use crate::diagram_selection::CURVE_CATEGORY;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DeletableCurveHandle(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CurveOwnerHandle(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CurveDeletionChange {
    pub axis_removed: bool,
    pub coordinate_system_removed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CurveDeletionStatus {
    NotApplicable,
    Cancelled,
    PartialFailure,
    Completed,
}

pub trait DiagramCurveDeletionHost {
    fn confirm_curve_deletion(&mut self) -> bool;
    fn resolve_curve_owner(&mut self, curve: DeletableCurveHandle) -> Option<CurveOwnerHandle>;
    fn owner_type(&mut self, owner: CurveOwnerHandle) -> u8;
    fn clear_special_curve_selection(&mut self, curve: DeletableCurveHandle);
    fn detach_cursor_references(&mut self, curve: DeletableCurveHandle);
    fn delete_normal_curve(
        &mut self,
        curve: DeletableCurveHandle,
        owner: CurveOwnerHandle,
        remove_empty_containers: bool,
    ) -> CurveDeletionChange;
    fn diagram_is_empty(&mut self) -> bool;
    fn notify_empty_diagram_owner(&mut self);
    fn recalculate_full_layout(&mut self);
    fn recalculate_owner_layout(&mut self, owner: CurveOwnerHandle);
    fn repaint_diagram(&mut self);
    fn refresh_surviving_owner(&mut self, owner: CurveOwnerHandle);
    fn serialize_manual_scale_if_needed(&mut self, context: &str);
}

/// Implements Ghidra function `FUN_01ad6320` at `0x01AD6320`.
///
/// Requires an exact curve-only selection and optional confirmation. It handles
/// selected curves in order, detaches cursor references, deletes normal curves
/// and empty containers through the host, and keeps type-five curves alive by
/// clearing only their selected state. Owner resolution failure stops after any
/// earlier changes without rollback or final refresh. A completed operation
/// selects the recovered empty-diagram or surviving-diagram refresh path.
pub fn delete_selected_diagram_curves(
    selection_category: u8,
    selected: &[DeletableCurveHandle],
    remove_empty_containers: bool,
    confirmation_required: bool,
    serialization_context: &str,
    host: &mut impl DiagramCurveDeletionHost,
) -> CurveDeletionStatus {
    if selection_category != CURVE_CATEGORY || selected.is_empty() {
        return CurveDeletionStatus::NotApplicable;
    }
    if confirmation_required && !host.confirm_curve_deletion() {
        return CurveDeletionStatus::Cancelled;
    }

    let mut axis_removed = false;
    let mut coordinate_system_removed = false;
    let mut last_owner = None;
    for curve in selected {
        let Some(owner) = host.resolve_curve_owner(*curve) else {
            return CurveDeletionStatus::PartialFailure;
        };
        last_owner = Some(owner);
        if host.owner_type(owner) == 5 {
            host.clear_special_curve_selection(*curve);
            continue;
        }

        host.detach_cursor_references(*curve);
        let change = host.delete_normal_curve(*curve, owner, remove_empty_containers);
        axis_removed |= change.axis_removed;
        coordinate_system_removed |= change.coordinate_system_removed;
    }

    if remove_empty_containers && host.diagram_is_empty() {
        host.notify_empty_diagram_owner();
        return CurveDeletionStatus::Completed;
    }

    if axis_removed {
        if coordinate_system_removed {
            host.recalculate_full_layout();
        } else if let Some(owner) = last_owner {
            host.recalculate_owner_layout(owner);
        }
    }
    if coordinate_system_removed {
        host.repaint_diagram();
    } else if let Some(owner) = last_owner {
        host.refresh_surviving_owner(owner);
    }
    host.serialize_manual_scale_if_needed(serialization_context);
    CurveDeletionStatus::Completed
}

#[cfg(test)]
#[path = "diagram_curve_deletion_tests.rs"]
mod diagram_curve_deletion_tests;
