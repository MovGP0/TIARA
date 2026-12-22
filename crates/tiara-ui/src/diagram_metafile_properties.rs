//! Metafile size and style property editing.

use crate::diagram_figure_deletion::DiagramFigureHandle;
use crate::diagram_figure_properties::EmptyFigureSelection;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MetafileBounds {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MetafileStyle {
    pub border_color: u32,
    pub fill_color: u32,
    pub border_thickness: u8,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MetafilePropertiesDraft {
    pub width_percent: f64,
    pub height_percent: f64,
    pub style: MetafileStyle,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MetafilePropertiesDialogResult {
    Cancelled,
    Accepted(MetafilePropertiesDraft),
}

pub trait DiagramMetafilePropertiesHost {
    fn bounds(&mut self, figure: DiagramFigureHandle) -> MetafileBounds;
    fn style(&mut self, figure: DiagramFigureHandle) -> MetafileStyle;
    fn show_properties(
        &mut self,
        staged: MetafilePropertiesDraft,
    ) -> MetafilePropertiesDialogResult;
    fn erase(&mut self, figure: DiagramFigureHandle);
    fn apply(&mut self, figure: DiagramFigureHandle, bounds: MetafileBounds, style: MetafileStyle);
    fn draw(&mut self, figure: DiagramFigureHandle);
}

/// Implements Ghidra function `FUN_01ae7100` at `0x01AE7100`.
///
/// Recollects item zero, stages its border and fill style with 100-percent
/// width and height, and opens the existing Iced property editor. Only an
/// accepted result commits. Acceptance scales the right and bottom coordinates
/// from the existing left and top coordinates, erases the old drawing, copies
/// the new bounds and style, and draws the metafile again. Cancellation leaves
/// the live object unchanged.
///
/// # Errors
///
/// Returns [`EmptyFigureSelection`] when selection item zero is unavailable.
pub fn edit_first_selected_metafile(
    selected: &[DiagramFigureHandle],
    host: &mut impl DiagramMetafilePropertiesHost,
) -> Result<bool, EmptyFigureSelection> {
    let figure = selected.first().copied().ok_or(EmptyFigureSelection)?;
    let original_bounds = host.bounds(figure);
    let staged = MetafilePropertiesDraft {
        width_percent: 100.0,
        height_percent: 100.0,
        style: host.style(figure),
    };
    let MetafilePropertiesDialogResult::Accepted(accepted) = host.show_properties(staged) else {
        return Ok(false);
    };

    let bounds = MetafileBounds {
        left: original_bounds.left,
        top: original_bounds.top,
        right: scaled_end(
            original_bounds.left,
            original_bounds.right,
            accepted.width_percent,
        ),
        bottom: scaled_end(
            original_bounds.top,
            original_bounds.bottom,
            accepted.height_percent,
        ),
    };
    host.erase(figure);
    host.apply(figure, bounds, accepted.style);
    host.draw(figure);
    Ok(true)
}

#[allow(clippy::cast_possible_truncation)]
fn scaled_end(start: i32, end: i32, percent: f64) -> i32 {
    let scaled_length = ((f64::from(end) - f64::from(start)) * percent / 100.0).round();
    start + scaled_length as i32
}

#[cfg(test)]
#[path = "diagram_metafile_properties_tests.rs"]
mod diagram_metafile_properties_tests;
