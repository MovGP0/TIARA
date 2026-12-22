use super::{
    DiagramMetafilePropertiesHost, MetafileBounds, MetafilePropertiesDialogResult,
    MetafilePropertiesDraft, MetafileStyle, edit_first_selected_metafile,
};
use crate::diagram_figure_deletion::DiagramFigureHandle;
use crate::diagram_figure_properties::EmptyFigureSelection;

const ORIGINAL_STYLE: MetafileStyle = MetafileStyle {
    border_color: 1,
    fill_color: 2,
    border_thickness: 3,
};
const UPDATED_STYLE: MetafileStyle = MetafileStyle {
    border_color: 4,
    fill_color: 5,
    border_thickness: 6,
};

struct Host {
    result: MetafilePropertiesDialogResult,
    events: Vec<String>,
}

impl DiagramMetafilePropertiesHost for Host {
    fn bounds(&mut self, figure: DiagramFigureHandle) -> MetafileBounds {
        self.events.push(format!("bounds:{}", figure.0));
        MetafileBounds {
            left: 10,
            top: 20,
            right: 110,
            bottom: 220,
        }
    }

    fn style(&mut self, figure: DiagramFigureHandle) -> MetafileStyle {
        self.events.push(format!("style:{}", figure.0));
        ORIGINAL_STYLE
    }

    fn show_properties(
        &mut self,
        staged: MetafilePropertiesDraft,
    ) -> MetafilePropertiesDialogResult {
        self.events.push(format!(
            "show:{}:{}:{:?}",
            staged.width_percent, staged.height_percent, staged.style
        ));
        self.result
    }

    fn erase(&mut self, figure: DiagramFigureHandle) {
        self.events.push(format!("erase:{}", figure.0));
    }

    fn apply(&mut self, figure: DiagramFigureHandle, bounds: MetafileBounds, style: MetafileStyle) {
        self.events
            .push(format!("apply:{}:{bounds:?}:{style:?}", figure.0));
    }

    fn draw(&mut self, figure: DiagramFigureHandle) {
        self.events.push(format!("draw:{}", figure.0));
    }
}

#[test]
fn accepted_properties_scale_from_origin_and_redraw_item_zero() {
    let mut host = Host {
        result: MetafilePropertiesDialogResult::Accepted(MetafilePropertiesDraft {
            width_percent: 150.0,
            height_percent: 25.0,
            style: UPDATED_STYLE,
        }),
        events: Vec::new(),
    };

    assert_eq!(
        edit_first_selected_metafile(&[DiagramFigureHandle(7), DiagramFigureHandle(9)], &mut host,),
        Ok(true)
    );
    assert_eq!(
        host.events,
        [
            "bounds:7",
            "style:7",
            "show:100:100:MetafileStyle { border_color: 1, fill_color: 2, border_thickness: 3 }",
            "erase:7",
            "apply:7:MetafileBounds { left: 10, top: 20, right: 160, bottom: 70 }:MetafileStyle { border_color: 4, fill_color: 5, border_thickness: 6 }",
            "draw:7",
        ]
    );
}

#[test]
fn cancelled_properties_leave_the_live_metafile_unchanged() {
    let mut host = Host {
        result: MetafilePropertiesDialogResult::Cancelled,
        events: Vec::new(),
    };

    assert_eq!(
        edit_first_selected_metafile(&[DiagramFigureHandle(7)], &mut host),
        Ok(false)
    );
    assert_eq!(
        host.events,
        [
            "bounds:7",
            "style:7",
            "show:100:100:MetafileStyle { border_color: 1, fill_color: 2, border_thickness: 3 }",
        ]
    );
}

#[test]
fn empty_selection_is_an_explicit_error() {
    let mut host = Host {
        result: MetafilePropertiesDialogResult::Cancelled,
        events: Vec::new(),
    };

    assert_eq!(
        edit_first_selected_metafile(&[], &mut host),
        Err(EmptyFigureSelection)
    );
    assert!(host.events.is_empty());
}
