//! Typed diagram-selection collection and category classification.

pub const AXIS_CATEGORY: u8 = 0x01;
pub const CURVE_CATEGORY: u8 = 0x02;
pub const TAIL_OBJECT_CATEGORY: u8 = 0x04;
pub const SECONDARY_COLLECTION_CATEGORY: u8 = 0x08;
pub const DIRECT_OBJECT_CATEGORY: u8 = 0x10;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DiagramMemberHandle(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GraphViewHandle(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DiagramLayoutHandle(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CoordinateSystemDisplayWindow {
    pub start: i32,
    pub visible_y_axis_span: i32,
}

pub trait CoordinateSystemSelection {
    fn select_all_draw_elements(&mut self, graph_view: GraphViewHandle);
}

pub trait DiagramObjectZoomPreparation {
    fn prepare_for_rectangle_zoom(&mut self, graph_view: GraphViewHandle);
}

pub trait CoordinateSystemZoomPreparation {
    fn prepare_for_rectangle_zoom(&mut self, graph_view: GraphViewHandle);
}

pub trait CoordinateSystemVerticalShift {
    fn shift_displayed_y_axis_window_up(
        &mut self,
        graph_view: GraphViewHandle,
        layout: DiagramLayoutHandle,
    ) -> bool;

    fn shift_displayed_y_axis_window_down(
        &mut self,
        graph_view: GraphViewHandle,
        layout: DiagramLayoutHandle,
    ) -> bool;
}

pub trait DiagramCursorRedraw {
    fn redraw(&mut self, graph_view: GraphViewHandle);
}

pub trait DiagramLayoutRefresh {
    fn recalculate_layout(&mut self);
    fn repaint(&mut self);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SelectableDiagramMember {
    pub handle: DiagramMemberHandle,
    pub selected: bool,
    pub category_mask: u8,
}

/// Implements Ghidra function `FUN_01acff30` at `0x01ACFF30`.
///
/// Clears the caller-owned result, adds every selected member in source order,
/// and returns the bitwise union of their category values. Exact mask checks can
/// therefore distinguish a pure category from a mixed selection.
pub fn collect_selected_diagram_members(
    source_members: &[SelectableDiagramMember],
    selected_members: &mut Vec<DiagramMemberHandle>,
) -> u8 {
    selected_members.clear();
    source_members
        .iter()
        .filter(|member| member.selected)
        .fold(0, |mask, member| {
            selected_members.push(member.handle);
            mask | member.category_mask
        })
}

/// Implements Ghidra function `FUN_01ad0aa0` at `0x01AD0AA0`.
///
/// Applies draw-element select-all to each coordinate system in collection
/// order. An empty collection performs no work.
pub fn select_all_coordinate_system_elements(
    coordinate_systems: &mut [impl CoordinateSystemSelection],
    graph_view: GraphViewHandle,
) {
    for coordinate_system in coordinate_systems {
        coordinate_system.select_all_draw_elements(graph_view);
    }
}

/// Implements Ghidra function `FUN_01ad0ba0` at `0x01AD0BA0`.
///
/// Dispatches pre-zoom canvas preparation to every drawing object and then to
/// every coordinate system. Empty collections perform no work.
pub fn prepare_graph_for_rectangle_zoom(
    drawing_objects: &mut [impl DiagramObjectZoomPreparation],
    coordinate_systems: &mut [impl CoordinateSystemZoomPreparation],
    graph_view: GraphViewHandle,
) {
    for drawing_object in drawing_objects {
        drawing_object.prepare_for_rectangle_zoom(graph_view);
    }
    for coordinate_system in coordinate_systems {
        coordinate_system.prepare_for_rectangle_zoom(graph_view);
    }
}

/// Implements Ghidra function `FUN_01ad1480` at `0x01AD1480`.
///
/// Attempts one upward displayed-Y-axis-window step on every coordinate system.
/// If at least one system changes, redraws each available diagram cursor in
/// slot order. An empty collection or an all-boundary result does not redraw
/// the cursors.
pub fn shift_all_coordinate_systems_up(
    coordinate_systems: &mut [impl CoordinateSystemVerticalShift],
    graph_view: GraphViewHandle,
    layout: DiagramLayoutHandle,
    cursors: &mut [Option<&mut dyn DiagramCursorRedraw>; 2],
) {
    let mut changed = false;
    for coordinate_system in coordinate_systems {
        changed |= coordinate_system.shift_displayed_y_axis_window_up(graph_view, layout);
    }

    if changed {
        for cursor in cursors.iter_mut().flatten() {
            cursor.redraw(graph_view);
        }
    }
}

/// Implements Ghidra function `FUN_01ad1550` at `0x01AD1550`.
///
/// Attempts one downward displayed-Y-axis-window step on every coordinate
/// system. If at least one system changes, redraws each available diagram
/// cursor in slot order. An empty collection or an all-boundary result does not
/// redraw the cursors.
pub fn shift_all_coordinate_systems_down(
    coordinate_systems: &mut [impl CoordinateSystemVerticalShift],
    graph_view: GraphViewHandle,
    layout: DiagramLayoutHandle,
    cursors: &mut [Option<&mut dyn DiagramCursorRedraw>; 2],
) {
    let mut changed = false;
    for coordinate_system in coordinate_systems {
        changed |= coordinate_system.shift_displayed_y_axis_window_down(graph_view, layout);
    }

    if changed {
        for cursor in cursors.iter_mut().flatten() {
            cursor.redraw(graph_view);
        }
    }
}

/// Implements Ghidra function `FUN_01ad1620` at `0x01AD1620`.
///
/// Increases the visible Y-axis span of every coordinate system by one. It
/// then recalculates and repaints the full diagram, including when the
/// collection is empty. This operation does not impose a local upper bound.
pub fn increase_all_visible_y_axis_spans(
    coordinate_systems: &mut [CoordinateSystemDisplayWindow],
    diagram: &mut impl DiagramLayoutRefresh,
) {
    for coordinate_system in coordinate_systems {
        coordinate_system.visible_y_axis_span += 1;
    }

    diagram.recalculate_layout();
    diagram.repaint();
}

/// Implements Ghidra function `FUN_01ad16a0` at `0x01AD16A0`.
///
/// Decreases every coordinate system's visible Y-axis span by one, with a
/// minimum span of two. It then recalculates and repaints the full diagram,
/// even when every span is already at the minimum or the collection is empty.
pub fn decrease_all_visible_y_axis_spans(
    coordinate_systems: &mut [CoordinateSystemDisplayWindow],
    diagram: &mut impl DiagramLayoutRefresh,
) {
    for coordinate_system in coordinate_systems {
        coordinate_system.visible_y_axis_span = (coordinate_system.visible_y_axis_span - 1).max(2);
    }

    diagram.recalculate_layout();
    diagram.repaint();
}

#[cfg(test)]
mod diagram_selection_tests;
