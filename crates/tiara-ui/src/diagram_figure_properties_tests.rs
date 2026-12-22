use super::{
    DiagramFigurePenHost, EmptyFigureSelection, PenPropertiesDialogResult,
    edit_first_selected_figure_pen,
};
use crate::coordinate_system_pen_dialog::{PenStyle, PenValue};
use crate::diagram_figure_deletion::{DiagramFigureHandle, DiagramFigureKind};

struct Host {
    kind: DiagramFigureKind,
    result: PenPropertiesDialogResult,
    events: Vec<String>,
}

impl DiagramFigurePenHost for Host {
    fn figure_kind(&mut self, figure: DiagramFigureHandle) -> DiagramFigureKind {
        self.events.push(format!("kind:{}", figure.0));
        self.kind
    }

    fn current_pen(&mut self, figure: DiagramFigureHandle) -> PenValue {
        self.events.push(format!("load:{}", figure.0));
        PenValue::default()
    }

    fn show_pen_properties(&mut self, staged: PenValue) -> PenPropertiesDialogResult {
        self.events.push(format!("show:{}", staged.width));
        self.result
    }

    fn apply_pen(&mut self, figure: DiagramFigureHandle, pen: PenValue) {
        self.events
            .push(format!("apply:{}:{}", figure.0, pen.width));
    }

    fn redraw_figure(&mut self, figure: DiagramFigureHandle) {
        self.events.push(format!("redraw:{}", figure.0));
    }

    fn store_pen_defaults(&mut self, kind: DiagramFigureKind, pen: PenValue) {
        self.events.push(format!(
            "defaults:{kind:?}:{}:{}:{:?}",
            pen.width, pen.color, pen.style
        ));
    }
}

const UPDATED_PEN: PenValue = PenValue {
    color: 0x80,
    width: 3,
    style: PenStyle::Dash,
};

#[test]
fn accepted_circle_pen_is_applied_redrawn_and_stored_as_circle_defaults() {
    let mut host = Host {
        kind: DiagramFigureKind::Circle,
        result: PenPropertiesDialogResult::Accepted(UPDATED_PEN),
        events: Vec::new(),
    };

    assert_eq!(
        edit_first_selected_figure_pen(
            &[DiagramFigureHandle(4), DiagramFigureHandle(5)],
            &mut host,
        ),
        Ok(true)
    );
    assert_eq!(
        host.events,
        [
            "kind:4",
            "load:4",
            "show:1",
            "apply:4:3",
            "redraw:4",
            "defaults:Circle:3:128:Dash",
        ]
    );
}

#[test]
fn cancelled_line_dialog_does_not_change_figure_or_defaults() {
    let mut host = Host {
        kind: DiagramFigureKind::Line,
        result: PenPropertiesDialogResult::Cancelled,
        events: Vec::new(),
    };

    assert_eq!(
        edit_first_selected_figure_pen(&[DiagramFigureHandle(2)], &mut host),
        Ok(false)
    );
    assert_eq!(host.events, ["kind:2", "load:2", "show:1"]);
}

#[test]
fn unsupported_figure_returns_without_opening_dialog() {
    let mut host = Host {
        kind: DiagramFigureKind::Text,
        result: PenPropertiesDialogResult::Accepted(UPDATED_PEN),
        events: Vec::new(),
    };

    assert_eq!(
        edit_first_selected_figure_pen(&[DiagramFigureHandle(2)], &mut host),
        Ok(false)
    );
    assert_eq!(host.events, ["kind:2"]);
}

#[test]
fn empty_selection_is_an_explicit_error() {
    let mut host = Host {
        kind: DiagramFigureKind::Line,
        result: PenPropertiesDialogResult::Cancelled,
        events: Vec::new(),
    };

    assert_eq!(
        edit_first_selected_figure_pen(&[], &mut host),
        Err(EmptyFigureSelection)
    );
    assert!(host.events.is_empty());
}
