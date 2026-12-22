//! Coordinate-system axis visibility updates.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CoordinateSystemHandle(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CoordinateSystemCandidate {
    pub handle: CoordinateSystemHandle,
    pub is_standard: bool,
}

pub trait DiagramAxesVisibilityHost {
    fn set_axes_visible(&mut self, system: CoordinateSystemHandle, visible: bool);
    fn recalculate_diagram(&mut self);
    fn redraw_complete_diagram(&mut self);
}

pub trait DiagramAxesVisibilityQueryHost {
    fn axes_visible(&mut self, system: CoordinateSystemHandle) -> bool;
}

/// Implements Ghidra function `FUN_01ae9060` at `0x01AE9060`.
///
/// Applies one axis-display state to every recovered standard coordinate
/// system. Each matching update is followed immediately by a complete diagram
/// recalculation and redraw. An empty collection or a collection with no class
/// match is a no-op.
pub fn apply_axes_visibility_to_standard_systems(
    systems: &[CoordinateSystemCandidate],
    visible: bool,
    host: &mut impl DiagramAxesVisibilityHost,
) -> usize {
    let mut updated = 0;
    for system in systems.iter().filter(|system| system.is_standard) {
        host.set_axes_visible(system.handle, visible);
        host.recalculate_diagram();
        host.redraw_complete_diagram();
        updated += 1;
    }
    updated
}

/// Implements Ghidra function `FUN_01ae9120` at `0x01AE9120`.
///
/// Finds the first recovered standard coordinate system and returns the axis
/// display state from its first display object through the host adapter. Later
/// matches are not read. When no matching coordinate system exists, the menu
/// state defaults to visible.
pub fn first_standard_system_axes_visible(
    systems: &[CoordinateSystemCandidate],
    host: &mut impl DiagramAxesVisibilityQueryHost,
) -> bool {
    systems
        .iter()
        .find(|system| system.is_standard)
        .is_none_or(|system| host.axes_visible(system.handle))
}

#[cfg(test)]
#[path = "diagram_axes_visibility_tests.rs"]
mod diagram_axes_visibility_tests;
