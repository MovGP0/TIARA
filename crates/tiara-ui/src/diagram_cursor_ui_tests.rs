use super::{
    CursorControlState, CursorDisplayKind, CursorPresence, CursorUiDescriptor, CursorUiInput,
    DerivedCursorReadouts, DiagramCursorUiHost, reconcile_diagram_cursor_ui,
};

#[derive(Default)]
struct Host {
    states: Vec<CursorControlState>,
    events: Vec<String>,
}

impl DiagramCursorUiHost for Host {
    fn select_cursor_page(&mut self, page: i32) {
        self.events.push(format!("page:{page}"));
    }

    fn apply_cursor_controls(&mut self, state: CursorControlState) {
        self.events.push("controls".to_owned());
        self.states.push(state);
    }

    fn refresh_pair_readouts(&mut self) {
        self.events.push("readouts".to_owned());
    }

    fn rebuild_all_curves_grid(&mut self, cursor_a: bool, cursor_b: bool) {
        self.events.push(format!("grid:{cursor_a}:{cursor_b}"));
    }

    fn adjust_cursor_panel_layout(&mut self) {
        self.events.push("panel-layout".to_owned());
    }

    fn adjust_cursor_grid_layout(&mut self) {
        self.events.push("grid-layout".to_owned());
    }

    fn format_cursor_readouts(&mut self) {
        self.events.push("format".to_owned());
    }

    fn layout_and_repaint_diagram(&mut self) {
        self.events.push("repaint".to_owned());
    }
}

const fn descriptor(kind: CursorDisplayKind) -> CursorUiDescriptor {
    CursorUiDescriptor { kind }
}

const fn input(
    cursor_a: Option<CursorUiDescriptor>,
    cursor_b: Option<CursorUiDescriptor>,
) -> CursorUiInput {
    CursorUiInput {
        cursor_a,
        cursor_b,
        default_page: 4,
        show_generic_pair_option: true,
        panel_allowed: true,
    }
}

#[test]
fn no_cursor_hides_controls_and_repaints_without_readout_work() {
    let mut host = Host::default();

    reconcile_diagram_cursor_ui(input(None, None), &mut host);

    assert_eq!(host.events, ["controls", "repaint"]);
    assert_eq!(
        host.states,
        [CursorControlState {
            presence: CursorPresence::None,
            derived_readouts: DerivedCursorReadouts::Hidden,
            panel_visible: false,
            generic_pair_option_visible: false,
        }]
    );
}

#[test]
fn a_only_selects_its_page_and_hides_paired_values() {
    let mut host = Host::default();

    reconcile_diagram_cursor_ui(
        input(Some(descriptor(CursorDisplayKind::ConvertedProvider)), None),
        &mut host,
    );

    assert_eq!(host.events[0], "page:1");
    assert_eq!(host.states[0].presence, CursorPresence::AOnly);
    assert_eq!(
        host.states[0].derived_readouts,
        DerivedCursorReadouts::Hidden
    );
    assert_eq!(host.events.last().map(String::as_str), Some("repaint"));
}

#[test]
fn b_only_uses_b_as_the_first_cursor() {
    let mut host = Host::default();

    reconcile_diagram_cursor_ui(
        input(
            None,
            Some(descriptor(CursorDisplayKind::SpecializedProvider)),
        ),
        &mut host,
    );

    assert_eq!(host.events[0], "page:2");
    assert_eq!(host.states[0].presence, CursorPresence::BOnly);
    assert!(host.events.iter().any(|event| event == "grid:false:true"));
}

#[test]
fn paired_generic_cursors_show_derived_and_optional_controls() {
    let mut host = Host::default();

    reconcile_diagram_cursor_ui(
        input(
            Some(descriptor(CursorDisplayKind::Generic)),
            Some(descriptor(CursorDisplayKind::ConvertedProvider)),
        ),
        &mut host,
    );

    assert_eq!(host.events[0], "page:4");
    assert_eq!(host.states[0].presence, CursorPresence::Both);
    assert_eq!(
        host.states[0].derived_readouts,
        DerivedCursorReadouts::Visible
    );
    assert!(host.states[0].generic_pair_option_visible);
    assert_eq!(
        host.events,
        [
            "page:4",
            "controls",
            "readouts",
            "grid:true:true",
            "panel-layout",
            "grid-layout",
            "format",
            "repaint",
        ]
    );
}
