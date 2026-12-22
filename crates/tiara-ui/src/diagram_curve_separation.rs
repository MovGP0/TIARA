//! Whole-diagram curve separation coordination.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SeparationCoordinateSystemHandle(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CurveSeparationMode {
    ByCurve,
    ByOutput,
}

pub trait DiagramCurveSeparationHost {
    fn prepare_diagram(&mut self);
    fn coordinate_systems(&mut self) -> Vec<SeparationCoordinateSystemHandle>;
    fn separate_coordinate_system(
        &mut self,
        coordinate_system: SeparationCoordinateSystemHandle,
        mode: CurveSeparationMode,
    );
    fn serialize_diagram(&mut self);
    fn recalculate_geometry(&mut self);
    fn recalculate_axes(&mut self);
    fn render_diagram(&mut self);
}

pub trait DiagramCurveCollectionHost {
    fn prepare_diagram(&mut self);
    fn coordinate_systems(&mut self) -> Vec<SeparationCoordinateSystemHandle>;
    fn collect_separated_y_axes(&mut self, coordinate_system: SeparationCoordinateSystemHandle);
    fn serialize_diagram(&mut self);
    fn refresh_axis_state(&mut self);
    fn recalculate_geometry(&mut self);
    fn refresh_layout_associations(&mut self);
    fn render_diagram(&mut self);
}

/// Implements Ghidra function `FUN_01ae6250` at `0x01AE6250`, likely
/// `TDiagram.SeparateCurves`.
///
/// Prepares the diagram, visits every coordinate system in list order, applies
/// the requested curve or output grouping, and serializes the complete diagram
/// after every system. It then recalculates geometry and axes and renders the
/// Iced-facing result. No per-system result, rollback, page traversal, or undo
/// snapshot is added.
pub fn separate_all_coordinate_system_curves(
    mode: CurveSeparationMode,
    host: &mut impl DiagramCurveSeparationHost,
) -> usize {
    host.prepare_diagram();
    let coordinate_systems = host.coordinate_systems();
    for coordinate_system in &coordinate_systems {
        host.separate_coordinate_system(*coordinate_system, mode);
        host.serialize_diagram();
    }
    host.recalculate_geometry();
    host.recalculate_axes();
    host.render_diagram();
    coordinate_systems.len()
}

/// Implements Ghidra function `FUN_01ae6350` at `0x01AE6350`, likely
/// `TDiagram.CollectCurves`.
///
/// Prepares the diagram, visits every coordinate system in list order,
/// collects its separated Y axes, and serializes the complete diagram after
/// each system. It then refreshes axis state, geometry, layout and render
/// associations, and the Iced-facing output. It does not filter by selection
/// or move curves between coordinate systems.
pub fn collect_all_coordinate_system_curves(host: &mut impl DiagramCurveCollectionHost) -> usize {
    host.prepare_diagram();
    let coordinate_systems = host.coordinate_systems();
    for coordinate_system in &coordinate_systems {
        host.collect_separated_y_axes(*coordinate_system);
        host.serialize_diagram();
    }
    host.refresh_axis_state();
    host.recalculate_geometry();
    host.refresh_layout_associations();
    host.render_diagram();
    coordinate_systems.len()
}

#[cfg(test)]
#[path = "diagram_curve_separation_tests.rs"]
mod diagram_curve_separation_tests;
