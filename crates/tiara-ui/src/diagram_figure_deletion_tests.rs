use super::{
    DiagramFigureDeletionHost, DiagramFigureHandle, DiagramFigureKind,
    delete_selected_diagram_figures,
};
use std::collections::{HashMap, HashSet};

struct Host {
    live: HashSet<DiagramFigureHandle>,
    kinds: HashMap<DiagramFigureHandle, DiagramFigureKind>,
    events: Vec<String>,
}

impl DiagramFigureDeletionHost for Host {
    fn contains_figure(&mut self, figure: DiagramFigureHandle) -> bool {
        self.events.push(format!("contains:{}", figure.0));
        self.live.contains(&figure)
    }

    fn remove_figure(&mut self, figure: DiagramFigureHandle) {
        self.events.push(format!("remove:{}", figure.0));
        self.live.remove(&figure);
    }

    fn figure_kind(&mut self, figure: DiagramFigureHandle) -> DiagramFigureKind {
        self.events.push(format!("kind:{}", figure.0));
        self.kinds[&figure]
    }

    fn clear_text_references(&mut self, text: DiagramFigureHandle) {
        self.events.push(format!("clear-text:{}", text.0));
    }

    fn invalidate_figure_bounds(&mut self, figure: DiagramFigureHandle) {
        self.events.push(format!("invalidate:{}", figure.0));
    }

    fn detach_figure_association(&mut self, figure: DiagramFigureHandle) {
        self.events.push(format!("detach:{}", figure.0));
    }

    fn destroy_figure(&mut self, figure: DiagramFigureHandle) {
        self.events.push(format!("destroy:{}", figure.0));
    }
}

fn host(kinds: &[(u64, DiagramFigureKind)]) -> Host {
    Host {
        live: kinds
            .iter()
            .map(|(handle, _)| DiagramFigureHandle(*handle))
            .collect(),
        kinds: kinds
            .iter()
            .map(|(handle, kind)| (DiagramFigureHandle(*handle), *kind))
            .collect(),
        events: Vec::new(),
    }
}

#[test]
fn text_is_removed_then_references_bounds_and_association_are_cleaned() {
    let mut host = host(&[(1, DiagramFigureKind::Text)]);

    assert_eq!(
        delete_selected_diagram_figures(8, &[DiagramFigureHandle(1)], &mut host),
        1
    );
    assert_eq!(
        host.events,
        [
            "contains:1",
            "remove:1",
            "kind:1",
            "clear-text:1",
            "invalidate:1",
            "detach:1",
            "destroy:1",
        ]
    );
}

#[test]
fn each_recognized_shape_gets_only_its_recovered_cleanup() {
    let mut host = host(&[
        (2, DiagramFigureKind::Circle),
        (3, DiagramFigureKind::Line),
        (4, DiagramFigureKind::Metafile),
        (5, DiagramFigureKind::Other),
    ]);
    let selected = [
        DiagramFigureHandle(2),
        DiagramFigureHandle(3),
        DiagramFigureHandle(4),
        DiagramFigureHandle(5),
    ];

    assert_eq!(delete_selected_diagram_figures(8, &selected, &mut host), 4);
    assert!(host.events.iter().any(|event| event == "detach:2"));
    assert!(host.events.iter().any(|event| event == "detach:3"));
    assert!(host.events.iter().any(|event| event == "invalidate:4"));
    assert!(!host.events.iter().any(|event| event == "detach:4"));
    assert!(!host.events.iter().any(|event| event == "invalidate:5"));
    assert!(host.events.iter().any(|event| event == "destroy:5"));
}

#[test]
fn stale_entries_are_skipped_while_later_live_entries_are_deleted() {
    let mut host = host(&[(2, DiagramFigureKind::Circle)]);

    assert_eq!(
        delete_selected_diagram_figures(
            8,
            &[DiagramFigureHandle(1), DiagramFigureHandle(2)],
            &mut host,
        ),
        1
    );
    assert_eq!(host.events[0], "contains:1");
    assert!(!host.events.iter().any(|event| event == "destroy:1"));
    assert!(host.events.iter().any(|event| event == "destroy:2"));
}

#[test]
fn mixed_selection_is_unchanged() {
    let mut host = host(&[(1, DiagramFigureKind::Text)]);

    assert_eq!(
        delete_selected_diagram_figures(10, &[DiagramFigureHandle(1)], &mut host),
        0
    );
    assert!(host.events.is_empty());
}
