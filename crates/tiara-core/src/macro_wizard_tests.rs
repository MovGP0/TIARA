use super::{
    BackNavigationHost, MacroSource, PAGES, PageLayout, RenameGrid, SHAPE_CONTROL_COUNT,
    SOURCE_PAGE_HEIGHT, ShapeSource, SourceChoiceHost, SourceControlStates, SourceKind,
    SubCircuitHost, WindowMode, WizardNavigation, WizardPage, page_before, page_layout,
    shape_mode_control_states, source_chosen, source_control_states, source_page_complete,
    step_back, subcircuit_chosen, subcircuit_page_complete, wizard_page_at,
};

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| (*item).to_owned()).collect()
}

#[test]
fn navigation_walks_forward_only_when_the_page_allows_it() {
    let mut navigation = WizardNavigation::new();
    assert_eq!(navigation.wizard_page(), WizardPage::Source);
    assert!(!navigation.can_go_back());

    assert!(!navigation.next(false));
    assert_eq!(navigation.page(), 0);

    assert!(navigation.next(true));
    assert_eq!(navigation.wizard_page(), WizardPage::SubCircuit);
    assert_eq!(navigation.layout(), page_layout(WizardPage::SubCircuit));
    assert!(navigation.can_go_back());
}

#[test]
fn navigation_finishes_on_the_last_page_and_steps_back() {
    let mut navigation = WizardNavigation::new();
    for _ in 1..PAGES.len() {
        assert!(navigation.next(true));
    }
    assert!(navigation.on_the_last_page());
    assert_eq!(navigation.wizard_page(), WizardPage::Other);
    assert_eq!(navigation.finished(), None);

    assert!(navigation.next(true));
    assert_eq!(navigation.finished(), Some(true));
    assert_eq!(navigation.page(), PAGES.len() - 1);

    assert!(navigation.back());
    assert_eq!(navigation.wizard_page(), WizardPage::Rename);
}

#[test]
fn navigation_back_stops_at_the_first_page_and_cancel_gives_up() {
    let mut navigation = WizardNavigation::default();
    assert!(!navigation.back());
    assert_eq!(navigation.page(), 0);

    navigation.cancel();
    assert_eq!(navigation.finished(), Some(false));
}

#[test]
fn navigation_ignores_a_chosen_page_past_the_last() {
    let mut navigation = WizardNavigation::new();
    assert!(navigation.choose_page(3));
    assert_eq!(navigation.wizard_page(), WizardPage::Pair);
    assert!(!navigation.choose_page(PAGES.len()));
    assert_eq!(navigation.page(), 3);
}

#[test]
fn page_positions_match_the_page_table() {
    for (index, (_, page)) in PAGES.iter().enumerate() {
        assert_eq!(wizard_page_at(index), *page);
    }
    assert_eq!(wizard_page_at(PAGES.len()), WizardPage::Other);
}

#[test]
fn page_layouts_follow_the_recovered_rule() {
    let source = page_layout(WizardPage::Source);
    assert_eq!(source.form_height, Some(SOURCE_PAGE_HEIGHT));
    assert_eq!(source.mode, Some(WindowMode::Fixed));
    assert!(source.remembers_height);

    let pair = page_layout(WizardPage::Pair);
    assert_eq!(pair.mode, Some(WindowMode::Resizable));
    assert!(pair.restores_height && pair.refreshes_preview);

    let other: PageLayout = page_layout(WizardPage::Other);
    assert_eq!(other.form_height, None);
    assert_eq!(other.mode, None);
}

#[test]
fn source_page_needs_a_name_and_a_settled_source() {
    assert!(!source_page_complete("  ", MacroSource::EmptyCircuit, ""));
    assert!(source_page_complete("amp", MacroSource::EmptyCircuit, ""));
    assert!(source_page_complete("amp", MacroSource::CurrentCircuit, ""));
    assert!(!source_page_complete("amp", MacroSource::FromFile, " "));
    assert!(source_page_complete(
        "amp",
        MacroSource::FromFile,
        "amp.cir"
    ));
    assert!(!source_page_complete(
        "amp",
        MacroSource::FromWeb,
        "amp.cir"
    ));
}

#[test]
fn subcircuit_page_needs_a_choice_only_when_offered() {
    assert!(subcircuit_page_complete(&[], None));
    let offered = strings(&["A", "B"]);
    assert!(!subcircuit_page_complete(&offered, None));
    assert!(subcircuit_page_complete(&offered, Some("B")));
}

#[test]
fn source_controls_chain_from_the_radios() {
    assert_eq!(
        MacroSource::FromFile.control_states(),
        SourceControlStates {
            first_field: true,
            first_field_option: true,
            second_field: false,
            accept: true,
        }
    );
    assert_eq!(
        MacroSource::CurrentCircuit.control_states(),
        source_control_states(false, true)
    );
    assert!(!MacroSource::EmptyCircuit.control_states().accept);
    assert_eq!(MacroSource::FromWeb.kind(), SourceKind::Third);
    assert_eq!(SourceKind::from_code(9), SourceKind::Other);
}

#[test]
fn shape_controls_are_not_mirror_images() {
    assert_eq!(
        ShapeSource::FromLibrary.control_states(),
        [Some(false); SHAPE_CONTROL_COUNT]
    );
    let generated = ShapeSource::Generated.control_states();
    assert_eq!(generated, shape_mode_control_states(false));
    assert_eq!(
        generated
            .iter()
            .filter(|state| **state == Some(true))
            .count(),
        4
    );
    assert_eq!(generated.iter().filter(|state| state.is_none()).count(), 3);
}

fn grid() -> RenameGrid {
    RenameGrid {
        rows: vec![
            strings(&["#", "Name"]),
            strings(&["1", "IN"]),
            strings(&["2", "OUT"]),
            strings(&["3", "GND"]),
            strings(&["", ""]),
        ],
        indices: vec![10, 20, 30, 40],
        selected_row: 1,
    }
}

#[test]
fn rename_rows_move_down_with_their_indices() {
    let mut grid = grid();
    assert!(grid.move_selected_row_down());
    assert_eq!(grid.selected_row, 2);
    assert_eq!(grid.rows[1], strings(&["2", "OUT"]));
    assert_eq!(grid.rows[2], strings(&["1", "IN"]));
    assert_eq!(grid.indices, [20, 10, 30, 40]);

    assert!(grid.move_selected_row_down());
    assert_eq!(grid.indices, [20, 30, 10, 40]);
    assert!(!grid.move_selected_row_down(), "blank tail stops the move");
    assert_eq!(grid.selected_row, 3);
}

#[test]
fn rename_rows_move_up_but_never_into_the_header() {
    let mut grid = grid();
    grid.selected_row = 3;
    assert!(grid.move_selected_row_up());
    assert!(grid.move_selected_row_up());
    assert_eq!(grid.selected_row, 1);
    assert_eq!(grid.rows[1], strings(&["3", "GND"]));
    assert_eq!(grid.indices, [30, 10, 20, 40]);
    assert!(!grid.move_selected_row_up());

    grid.selected_row = 0;
    assert!(!grid.move_selected_row_down());
    assert_eq!(grid.rows[0], strings(&["#", "Name"]));
}

#[test]
fn page_before_walks_the_page_order() {
    assert_eq!(page_before(WizardPage::Source), None);
    assert_eq!(page_before(WizardPage::Pair), Some(WizardPage::Shape));
    assert_eq!(page_before(WizardPage::Other), None);
}

#[derive(Default)]
struct BackHost {
    page: Option<WizardPage>,
    skipped: Vec<WizardPage>,
    shown: Vec<WizardPage>,
    refreshes: usize,
}

impl BackNavigationHost for BackHost {
    fn active_page(&mut self) -> WizardPage {
        self.page.unwrap_or(WizardPage::Other)
    }

    fn show_page(&mut self, page: WizardPage) {
        self.page = Some(page);
        self.shown.push(page);
    }

    fn page_is_skipped(&mut self, page: WizardPage) -> bool {
        self.skipped.contains(&page)
    }

    fn refresh_page(&mut self) {
        self.refreshes += 1;
    }

    fn refresh_buttons(&mut self) {}

    fn clear_forward_flag(&mut self) {}
}

#[test]
fn step_back_skips_pages_that_do_not_apply() {
    let mut host = BackHost {
        page: Some(WizardPage::Shape),
        skipped: vec![WizardPage::SubCircuit],
        ..BackHost::default()
    };
    assert_eq!(step_back(&mut host), WizardPage::Source);
    assert_eq!(host.shown, [WizardPage::SubCircuit, WizardPage::Source]);
    assert_eq!(host.refreshes, 1);
}

#[derive(Default)]
struct ChoiceHost {
    first: bool,
    second: bool,
    kind: Option<SourceKind>,
    applied: Option<SourceControlStates>,
    configured: Option<(bool, u32)>,
    calls: Vec<&'static str>,
}

impl SourceChoiceHost for ChoiceHost {
    fn first_source_chosen(&mut self) -> bool {
        self.first
    }

    fn second_source_chosen(&mut self) -> bool {
        self.second
    }

    fn apply_control_states(&mut self, states: SourceControlStates) {
        self.applied = Some(states);
    }

    fn source_kind(&mut self) -> SourceKind {
        self.kind.unwrap_or(SourceKind::Other)
    }

    fn resolve_source_name(&mut self) -> u32 {
        7
    }

    fn configure_source_page(&mut self, flag: bool, value: u32) {
        self.configured = Some((flag, value));
    }

    fn discard_parsed_source(&mut self) {
        self.calls.push("discard");
    }

    fn prepare_next_page(&mut self) {
        self.calls.push("prepare");
    }

    fn hide_progress(&mut self) {
        self.calls.push("hide");
    }

    fn clear_subcircuit_choice(&mut self) {
        self.calls.push("subcircuit");
    }

    fn reset_device_choice(&mut self) {
        self.calls.push("device");
    }

    fn refresh_buttons(&mut self) {
        self.calls.push("buttons");
    }
}

#[test]
fn choosing_a_source_resets_everything_downstream() {
    let mut host = ChoiceHost {
        second: true,
        kind: Some(SourceKind::Third),
        ..ChoiceHost::default()
    };
    assert_eq!(source_chosen(&mut host), SourceKind::Third);
    assert_eq!(host.applied, Some(source_control_states(false, true)));
    assert_eq!(host.configured, Some((false, 7)));
    assert_eq!(
        host.calls,
        [
            "discard",
            "prepare",
            "hide",
            "subcircuit",
            "device",
            "buttons"
        ]
    );
}

#[derive(Default)]
struct NodeHost {
    row: Option<usize>,
    range: (usize, usize),
    names: Vec<String>,
    nodes: Vec<String>,
    cleared: usize,
}

impl SubCircuitHost for NodeHost {
    fn clear_nodes(&mut self) {
        self.cleared += 1;
        self.nodes.clear();
    }

    fn chosen_row(&mut self) -> Option<usize> {
        self.row
    }

    fn node_range(&mut self, _row: usize) -> (usize, usize) {
        self.range
    }

    fn node_name(&mut self, index: usize) -> String {
        self.names.get(index).cloned().unwrap_or_default()
    }

    fn set_nodes(&mut self, names: Vec<String>) {
        self.nodes = names;
    }

    fn reset_scroll_extent(&mut self) {}

    fn refresh_buttons(&mut self) {}
}

#[test]
fn choosing_a_subcircuit_takes_its_inclusive_slice() {
    let mut host = NodeHost {
        row: Some(1),
        range: (1, 3),
        names: strings(&["A", "B", "C", "D", "E"]),
        ..NodeHost::default()
    };
    assert_eq!(subcircuit_chosen(&mut host), strings(&["B", "C", "D"]));
    assert_eq!(host.nodes, strings(&["B", "C", "D"]));
}

#[test]
fn a_backwards_range_or_no_choice_leaves_the_list_empty() {
    let mut host = NodeHost {
        row: Some(0),
        range: (3, 2),
        names: strings(&["A", "B", "C", "D"]),
        nodes: strings(&["stale"]),
        ..NodeHost::default()
    };
    assert!(subcircuit_chosen(&mut host).is_empty());
    assert!(host.nodes.is_empty());

    host.row = None;
    host.nodes = strings(&["stale"]);
    assert!(subcircuit_chosen(&mut host).is_empty());
    assert!(host.nodes.is_empty());
    assert_eq!(host.cleared, 2);
}
