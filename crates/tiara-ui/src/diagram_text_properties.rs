//! Staged diagram text-property editing.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DiagramTextHandle(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EmptyTextSelection;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TextPropertiesDialogResult<T> {
    Cancelled,
    Accepted(T),
}

pub trait DiagramTextPropertiesHost {
    type StagedText;

    fn stage_text_properties(&mut self, text: DiagramTextHandle) -> Self::StagedText;
    fn show_text_properties(
        &mut self,
        staged: Self::StagedText,
    ) -> TextPropertiesDialogResult<Self::StagedText>;
    fn erase_text(&mut self, text: DiagramTextHandle);
    fn clear_text_selection(&mut self, text: DiagramTextHandle);
    fn apply_text_properties(&mut self, text: DiagramTextHandle, staged: Self::StagedText);
    fn finalize_text(&mut self, text: DiagramTextHandle);
    fn draw_text(&mut self, text: DiagramTextHandle);
}

/// Implements Ghidra function `FUN_01ae3c10` at `0x01AE3C10` for the
/// recovered text Properties command path.
///
/// Copies selection item zero into an Iced-facing dialog draft. Cancellation
/// leaves the live text object unchanged. Acceptance erases the old drawing,
/// clears selection, applies and finalizes the draft, and draws the updated
/// object. Additional selected objects are ignored.
///
/// # Errors
///
/// Returns [`EmptyTextSelection`] when selection item zero is not available.
pub fn edit_first_selected_diagram_text(
    selected: &[DiagramTextHandle],
    host: &mut impl DiagramTextPropertiesHost,
) -> Result<bool, EmptyTextSelection> {
    let text = selected.first().copied().ok_or(EmptyTextSelection)?;
    let staged = host.stage_text_properties(text);
    let TextPropertiesDialogResult::Accepted(staged) = host.show_text_properties(staged) else {
        return Ok(false);
    };

    host.erase_text(text);
    host.clear_text_selection(text);
    host.apply_text_properties(text, staged);
    host.finalize_text(text);
    host.draw_text(text);
    Ok(true)
}

#[cfg(test)]
#[path = "diagram_text_properties_tests.rs"]
mod diagram_text_properties_tests;
