//! Diagram arrow property and attachment editing.

use crate::coordinate_system_pen_dialog::PenValue;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DiagramArrowHandle(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EmptyArrowSelection;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArrowProperties {
    pub text: String,
    pub pen: PenValue,
    pub arrow_option: u8,
    pub target: Option<DiagramArrowHandle>,
    pub attachment_enabled: bool,
    pub numeric_option: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArrowPropertiesDialogResult {
    Cancelled,
    Accepted(ArrowProperties),
}

pub trait DiagramArrowPropertiesHost {
    fn is_arrow(&mut self, object: DiagramArrowHandle) -> bool;
    fn current_arrow_properties(&mut self, arrow: DiagramArrowHandle) -> ArrowProperties;
    fn arrow_objects(&mut self) -> Vec<DiagramArrowHandle>;
    fn show_arrow_properties(
        &mut self,
        staged: ArrowProperties,
        targets: &[DiagramArrowHandle],
    ) -> ArrowPropertiesDialogResult;
    fn apply_arrow_properties(&mut self, arrow: DiagramArrowHandle, staged: ArrowProperties);
    fn recalculate_attached_object(&mut self, arrow: DiagramArrowHandle);
    fn redraw_arrow(&mut self, arrow: DiagramArrowHandle);
}

/// Implements Ghidra function `FUN_01ae5040` at `0x01AE5040`.
///
/// Recollects selection item zero, verifies that it is an arrow, and stages
/// its text, pen, arrow option, attachment state, target, and numeric option in
/// an Iced-facing dialog. Other arrows are offered as targets. Cancellation
/// leaves the live arrow unchanged. Acceptance applies or clears attachment
/// state, recalculates an attached object when present, and redraws the arrow.
///
/// # Errors
///
/// Returns [`EmptyArrowSelection`] when selection item zero is unavailable.
pub fn edit_first_selected_arrow(
    selected: &[DiagramArrowHandle],
    host: &mut impl DiagramArrowPropertiesHost,
) -> Result<bool, EmptyArrowSelection> {
    let arrow = selected.first().copied().ok_or(EmptyArrowSelection)?;
    if !host.is_arrow(arrow) {
        return Ok(false);
    }

    let staged = host.current_arrow_properties(arrow);
    let targets: Vec<_> = host
        .arrow_objects()
        .into_iter()
        .filter(|candidate| *candidate != arrow)
        .collect();
    let ArrowPropertiesDialogResult::Accepted(staged) =
        host.show_arrow_properties(staged, &targets)
    else {
        return Ok(false);
    };
    let has_target = staged.target.is_some();
    host.apply_arrow_properties(arrow, staged);
    if has_target {
        host.recalculate_attached_object(arrow);
    }
    host.redraw_arrow(arrow);
    Ok(true)
}

#[cfg(test)]
#[path = "diagram_arrow_properties_tests.rs"]
mod diagram_arrow_properties_tests;
