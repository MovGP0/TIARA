//! Circle and line pen-property editing.

use crate::coordinate_system_pen_dialog::PenValue;
use crate::diagram_figure_deletion::{DiagramFigureHandle, DiagramFigureKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EmptyFigureSelection;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PenPropertiesDialogResult {
    Cancelled,
    Accepted(PenValue),
}

pub trait DiagramFigurePenHost {
    fn figure_kind(&mut self, figure: DiagramFigureHandle) -> DiagramFigureKind;
    fn current_pen(&mut self, figure: DiagramFigureHandle) -> PenValue;
    fn show_pen_properties(&mut self, staged: PenValue) -> PenPropertiesDialogResult;
    fn apply_pen(&mut self, figure: DiagramFigureHandle, pen: PenValue);
    fn redraw_figure(&mut self, figure: DiagramFigureHandle);
    fn store_pen_defaults(&mut self, kind: DiagramFigureKind, pen: PenValue);
}

/// Implements Ghidra function `FUN_01ae4cc0` at `0x01AE4CC0`.
///
/// Recollects selection item zero and opens the existing Iced pen editor only
/// for a circle or line. Cancellation leaves the live figure and defaults
/// unchanged. Acceptance copies the staged pen to the figure, redraws it, and
/// stores the matching circle or line width, color, and style defaults.
///
/// # Errors
///
/// Returns [`EmptyFigureSelection`] when selection item zero is unavailable.
pub fn edit_first_selected_figure_pen(
    selected: &[DiagramFigureHandle],
    host: &mut impl DiagramFigurePenHost,
) -> Result<bool, EmptyFigureSelection> {
    let figure = selected.first().copied().ok_or(EmptyFigureSelection)?;
    let kind = host.figure_kind(figure);
    if !matches!(kind, DiagramFigureKind::Circle | DiagramFigureKind::Line) {
        return Ok(false);
    }

    let staged = host.current_pen(figure);
    let PenPropertiesDialogResult::Accepted(staged) = host.show_pen_properties(staged) else {
        return Ok(false);
    };
    host.apply_pen(figure, staged);
    host.redraw_figure(figure);
    host.store_pen_defaults(kind, staged);
    Ok(true)
}

#[cfg(test)]
#[path = "diagram_figure_properties_tests.rs"]
mod diagram_figure_properties_tests;
