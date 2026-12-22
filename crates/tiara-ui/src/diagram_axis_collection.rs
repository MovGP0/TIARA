//! Axis removal and curve migration for the diagram Collect Curves command.

use crate::diagram_selection::AXIS_CATEGORY;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CollectAxisHandle(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CollectCoordinateSystemHandle(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AxisOrientation {
    X,
    Y,
}

pub trait DiagramAxisCollectionHost {
    fn resolve_selected_axis(
        &mut self,
        selected_axis: CollectAxisHandle,
    ) -> Option<(CollectCoordinateSystemHandle, AxisOrientation)>;
    fn remove_axis_and_get_primary(
        &mut self,
        coordinate_system: CollectCoordinateSystemHandle,
        selected_axis: CollectAxisHandle,
        orientation: AxisOrientation,
    ) -> Option<CollectAxisHandle>;
    fn migrate_curves(
        &mut self,
        removed_axis: CollectAxisHandle,
        primary_axis: CollectAxisHandle,
        orientation: AxisOrientation,
    );
    fn linked_axis(&mut self, removed_axis: CollectAxisHandle) -> Option<CollectAxisHandle>;
    fn migrate_linked_curves(
        &mut self,
        linked_axis: CollectAxisHandle,
        primary_axis: CollectAxisHandle,
        orientation: AxisOrientation,
    );
    fn repair_or_remove_grids(
        &mut self,
        coordinate_system: CollectCoordinateSystemHandle,
        removed_axis: CollectAxisHandle,
        primary_axis: CollectAxisHandle,
        orientation: AxisOrientation,
    );
    fn destroy_removed_axes(
        &mut self,
        removed_axis: CollectAxisHandle,
        linked_axis: Option<CollectAxisHandle>,
    );
    fn recalculate_coordinate_system(&mut self, coordinate_system: CollectCoordinateSystemHandle);
    fn refresh_coordinate_system(&mut self, coordinate_system: CollectCoordinateSystemHandle);
    fn flush_diagram_refresh(&mut self);
}

/// Implements Ghidra function `FUN_01ad6c70` at `0x01AD6C70`.
///
/// Removes the selected axis from its orientation collection, migrates its
/// curves and any linked twin curves to the first surviving axis, repairs grid
/// links, and destroys the removed axis objects. A non-axis selection, failed
/// owner lookup, or missing survivor is a silent no-op. The optional refresh
/// runs only after a completed migration.
pub fn collect_selected_axis_curves(
    selection_category: u8,
    selected_axis: Option<CollectAxisHandle>,
    refresh: bool,
    host: &mut impl DiagramAxisCollectionHost,
) -> bool {
    if selection_category != AXIS_CATEGORY {
        return false;
    }
    let Some(selected_axis) = selected_axis else {
        return false;
    };
    let Some((coordinate_system, orientation)) = host.resolve_selected_axis(selected_axis) else {
        return false;
    };
    let Some(primary_axis) =
        host.remove_axis_and_get_primary(coordinate_system, selected_axis, orientation)
    else {
        return false;
    };

    host.migrate_curves(selected_axis, primary_axis, orientation);
    let linked_axis = host.linked_axis(selected_axis);
    if let Some(linked_axis) = linked_axis {
        host.migrate_linked_curves(linked_axis, primary_axis, orientation);
    }
    host.repair_or_remove_grids(coordinate_system, selected_axis, primary_axis, orientation);
    host.destroy_removed_axes(selected_axis, linked_axis);

    if refresh {
        host.recalculate_coordinate_system(coordinate_system);
        host.refresh_coordinate_system(coordinate_system);
        host.flush_diagram_refresh();
    }
    true
}

#[cfg(test)]
#[path = "diagram_axis_collection_tests.rs"]
mod diagram_axis_collection_tests;
