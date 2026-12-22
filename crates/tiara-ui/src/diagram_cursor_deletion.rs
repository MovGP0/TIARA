//! Selected diagram cursor deletion dispatch.

use iced::Point;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagramCursorId {
    A,
    B,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SelectedDiagramCursor {
    pub is_cursor_a: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EmptyCursorSelection;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DiagramCursorObjectHandle(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DiagramCursorOwnerHandle(pub u64);

pub trait SelectedCursorDeletionHost {
    fn cursor_exists(&mut self, cursor: DiagramCursorId) -> bool;
    fn release_cursor_button(&mut self, cursor: DiagramCursorId);
    fn invoke_cursor_button(&mut self, cursor: DiagramCursorId);
}

pub trait DiagramCursorRemovalHost {
    fn cursor_object(&mut self, cursor: DiagramCursorId) -> Option<DiagramCursorObjectHandle>;
    fn cursor_owner(
        &mut self,
        cursor: DiagramCursorObjectHandle,
    ) -> Option<DiagramCursorOwnerHandle>;
    fn detach_from_owner(
        &mut self,
        owner: DiagramCursorOwnerHandle,
        cursor: DiagramCursorObjectHandle,
    );
    fn erase_cursor(&mut self, cursor: DiagramCursorObjectHandle);
    fn update_diagram(&mut self, cursor: DiagramCursorObjectHandle, origin: Point);
    fn destroy_cursor(&mut self, cursor: DiagramCursorObjectHandle);
    fn clear_cursor_slot(&mut self, cursor: DiagramCursorId);
}

/// Implements Ghidra function `FUN_01ae28b0` at `0x01AE28B0`.
///
/// Classifies the first selected diagram cursor as A or B. If the matching
/// cursor still exists, this function releases its Iced-facing button state
/// and invokes the shared button action so that the existing deletion branch
/// runs. Additional selections are ignored. An absent matching cursor is a
/// silent no-op. The recovered unchecked empty-list failure is represented by
/// an explicit error.
///
/// # Errors
///
/// Returns [`EmptyCursorSelection`] when no selected object is available for
/// the recovered item-zero classification.
pub fn dispatch_selected_cursor_deletion(
    selection: &[SelectedDiagramCursor],
    host: &mut impl SelectedCursorDeletionHost,
) -> Result<Option<DiagramCursorId>, EmptyCursorSelection> {
    let selected = selection.first().ok_or(EmptyCursorSelection)?;
    let cursor = if selected.is_cursor_a {
        DiagramCursorId::A
    } else {
        DiagramCursorId::B
    };

    if !host.cursor_exists(cursor) {
        return Ok(None);
    }

    host.release_cursor_button(cursor);
    host.invoke_cursor_button(cursor);
    Ok(Some(cursor))
}

/// Implements Ghidra function `FUN_01ae2980` at `0x01AE2980`.
///
/// Removes cursor A or B through the same ordered lifecycle. An associated
/// owner is notified first. The cursor is then erased, updates the diagram at
/// the Iced coordinate origin, is destroyed, and is finally removed from its
/// manager slot. A missing cursor is a silent no-op. Each operation completes
/// before the next one starts; this function does not add rollback behavior.
pub fn remove_diagram_cursor(
    cursor: DiagramCursorId,
    host: &mut impl DiagramCursorRemovalHost,
) -> bool {
    let Some(cursor_object) = host.cursor_object(cursor) else {
        return false;
    };

    if let Some(owner) = host.cursor_owner(cursor_object) {
        host.detach_from_owner(owner, cursor_object);
    }
    host.erase_cursor(cursor_object);
    host.update_diagram(cursor_object, Point::ORIGIN);
    host.destroy_cursor(cursor_object);
    host.clear_cursor_slot(cursor);
    true
}

#[cfg(test)]
#[path = "diagram_cursor_deletion_tests.rs"]
mod diagram_cursor_deletion_tests;
