//! Diagram figure removal and subtype cleanup.

const FIGURE_SELECTION: u8 = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DiagramFigureHandle(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagramFigureKind {
    Text,
    Circle,
    Line,
    Metafile,
    Other,
}

pub trait DiagramFigureDeletionHost {
    fn contains_figure(&mut self, figure: DiagramFigureHandle) -> bool;
    fn remove_figure(&mut self, figure: DiagramFigureHandle);
    fn figure_kind(&mut self, figure: DiagramFigureHandle) -> DiagramFigureKind;
    fn clear_text_references(&mut self, text: DiagramFigureHandle);
    fn invalidate_figure_bounds(&mut self, figure: DiagramFigureHandle);
    fn detach_figure_association(&mut self, figure: DiagramFigureHandle);
    fn destroy_figure(&mut self, figure: DiagramFigureHandle);
}

/// Implements Ghidra function `FUN_01ae3e90` at `0x01AE3E90`.
///
/// Deletes the selected-figure snapshot only when its complete category is
/// exactly the figure category. Each figure that is still live is removed from
/// the collection before subtype cleanup. Text, circle, line, and metafile
/// figures invalidate their Iced-facing drawing bounds as recovered. Text
/// references and optional text or shape associations are detached before the
/// object is destroyed. Stale snapshot entries are skipped, and mixed or empty
/// selections are unchanged.
pub fn delete_selected_diagram_figures(
    selection_category: u8,
    selected: &[DiagramFigureHandle],
    host: &mut impl DiagramFigureDeletionHost,
) -> usize {
    if selection_category != FIGURE_SELECTION {
        return 0;
    }

    let mut deleted = 0;
    for figure in selected {
        if !host.contains_figure(*figure) {
            continue;
        }

        host.remove_figure(*figure);
        match host.figure_kind(*figure) {
            DiagramFigureKind::Text => {
                host.clear_text_references(*figure);
                host.invalidate_figure_bounds(*figure);
                host.detach_figure_association(*figure);
            }
            DiagramFigureKind::Circle | DiagramFigureKind::Line => {
                host.invalidate_figure_bounds(*figure);
                host.detach_figure_association(*figure);
            }
            DiagramFigureKind::Metafile => host.invalidate_figure_bounds(*figure),
            DiagramFigureKind::Other => {}
        }
        host.destroy_figure(*figure);
        deleted += 1;
    }
    deleted
}

#[cfg(test)]
#[path = "diagram_figure_deletion_tests.rs"]
mod diagram_figure_deletion_tests;
