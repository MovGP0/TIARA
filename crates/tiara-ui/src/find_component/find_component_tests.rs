use std::cell::Cell;

use super::*;

#[test]
fn match_positions_have_stable_labels() {
    assert_eq!(MatchPosition::Start.to_string(), "start");
    assert_eq!(MatchPosition::Anywhere.to_string(), "anywhere");
    assert_eq!(MatchPosition::End.to_string(), "end");
}

fn catalogue() -> Vec<CatalogEntry> {
    vec![
        CatalogEntry {
            component_id: 10,
            name: "OPAMP".to_owned(),
            category: "Tina Macro".to_owned(),
            pass: CatalogPass::AllMacros,
        },
        CatalogEntry {
            component_id: 20,
            name: "OPAMP MODEL".to_owned(),
            category: "Spice Model".to_owned(),
            pass: CatalogPass::Shared,
        },
        CatalogEntry {
            component_id: 30,
            name: "FAST OPAMP".to_owned(),
            category: "Tina Macro".to_owned(),
            pass: CatalogPass::Tina,
        },
    ]
}

#[test]
fn match_modes_preserve_the_recovered_end_limits() {
    assert!(component_name_matches("OPAMP", "OP", MatchPosition::Start));
    assert!(component_name_matches(
        "FAST OPAMP",
        "OP",
        MatchPosition::Anywhere
    ));
    assert!(component_name_matches(
        "FAST OPAMP",
        "OPAMP",
        MatchPosition::End
    ));
    assert!(!component_name_matches(
        "OPAMP",
        "OPAMP",
        MatchPosition::End
    ));
    assert!(!component_name_matches(
        "OPAMP OPAMP",
        "OPAMP",
        MatchPosition::End
    ));
    assert!(!component_name_matches(
        "OPAMP",
        "",
        MatchPosition::Anywhere
    ));
}

#[test]
fn search_uses_pass_order_selects_first_and_records_successful_query() {
    let mut window = Window::new(catalogue());
    window.query = "opamp".to_owned();
    window.match_position = Some(MatchPosition::Anywhere);
    window.search_catalogues();

    assert_eq!(
        window
            .visible_results
            .iter()
            .map(|result| result.component_id)
            .collect::<Vec<_>>(),
        vec![30, 20, 10]
    );
    assert_eq!(window.selected_result, Some(0));
    assert_eq!(window.position_label, "1/3");
    assert!(window.insert_enabled);
    assert_eq!(window.query_history, vec!["opamp"]);

    window.search_catalogues();
    assert_eq!(window.query_history, vec!["opamp"]);
}

#[test]
fn no_match_replaces_results_without_recording_history() {
    let mut window = Window::new(catalogue());
    window.query = "missing".to_owned();
    window.match_position = Some(MatchPosition::Anywhere);
    window.search_catalogues();

    assert!(window.visible_results.is_empty());
    assert_eq!(window.position_label, "0/0");
    assert!(!window.insert_enabled);
    assert!(window.query_history.is_empty());
    assert_eq!(
        window.no_match_message.as_deref(),
        Some("No component matches 'missing'.")
    );
}

#[test]
fn input_change_invalidates_only_visible_result_state() {
    let mut window = Window::new(catalogue());
    window.query = "opamp".to_owned();
    window.match_position = Some(MatchPosition::Anywhere);
    window.search_catalogues();
    let backing = window.backing_results.clone();
    let old_position = window.position_label.clone();
    window.invalidate_visible_results();

    assert!(window.visible_results.is_empty());
    assert_eq!(window.backing_results, backing);
    assert_eq!(window.position_label, old_position);
    assert!(!window.insert_enabled);
}

#[test]
fn insert_and_double_click_share_the_guarded_result_transfer() {
    let mut window = Window::new(catalogue());
    window.query = "opamp".to_owned();
    window.match_position = Some(MatchPosition::Anywhere);
    window.search_catalogues();
    assert_eq!(window.insert_selected_result(), Some(30));

    window.insertion_blocked = true;
    assert_eq!(window.publish_selected_result(), None);

    window.insertion_blocked = false;
    window.selected_result = None;
    assert_eq!(window.publish_selected_result(), None);
}

#[test]
fn list_selection_updates_one_based_position() {
    let mut window = Window::new(catalogue());
    window.query = "opamp".to_owned();
    window.match_position = Some(MatchPosition::Anywhere);
    window.search_catalogues();
    window.update(Message::SelectResult(2));
    assert_eq!(window.position_label, "3/3");
}

struct Inventory {
    calls: Cell<usize>,
}

impl CatalogueInventorySource for Inventory {
    fn append_tina_models(&self, lines: &mut Vec<String>) -> usize {
        self.calls.set(self.calls.get() + 1);
        lines.extend(["TINA Models".to_owned(), "Model A".to_owned()]);
        1
    }

    fn append_shared_catalogue(&self, lines: &mut Vec<String>) -> usize {
        self.calls.set(self.calls.get() + 1);
        lines.extend(["%SPICE Subcircuits".to_owned(), "Macro B".to_owned()]);
        1
    }
}

#[test]
fn save_inventory_cancel_is_a_noop_and_accept_writes_the_complete_list() -> io::Result<()> {
    let inventory = Inventory {
        calls: Cell::new(0),
    };
    assert!(!Window::save_catalogue_inventory(None, &inventory)?);
    assert_eq!(inventory.calls.get(), 0);

    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.temp");
    fs::create_dir_all(&directory)?;
    let path = directory.join(format!(
        "find-component-inventory-{}.txt",
        std::process::id()
    ));
    assert!(Window::save_catalogue_inventory(Some(&path), &inventory)?);
    let output = fs::read_to_string(&path)?;
    fs::remove_file(path)?;

    assert_eq!(inventory.calls.get(), 2);
    assert!(output.contains("Components in TINA catalogue"));
    assert!(output.contains("TINA Models\r\nModel A"));
    assert!(output.contains("%SPICE Subcircuits\r\nMacro B"));
    assert!(output.ends_with("#Total number of components: 2\r\n"));
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum CreateStep {
    TreeHandler,
    Colors,
    Images,
    ResultList(char),
    ReadName,
    WriteName(String),
    Help(u32),
    CatalogReader,
}

#[derive(Debug, Default)]
struct CreateHost {
    name: String,
    steps: Vec<CreateStep>,
}

impl ComponentFinderCreateHost for CreateHost {
    fn install_tree_handler(&mut self) {
        self.steps.push(CreateStep::TreeHandler);
    }

    fn blend_form_colors(&mut self) {
        self.steps.push(CreateStep::Colors);
    }

    fn attach_shared_images(&mut self) {
        self.steps.push(CreateStep::Images);
    }

    fn create_result_list(&mut self, separator: char) {
        self.steps.push(CreateStep::ResultList(separator));
    }

    fn current_dialog_file_name(&mut self) -> String {
        self.steps.push(CreateStep::ReadName);
        self.name.clone()
    }

    fn set_dialog_file_name(&mut self, name: &str) {
        self.steps.push(CreateStep::WriteName(name.to_owned()));
    }

    fn set_help_context(&mut self, context: u32) {
        self.steps.push(CreateStep::Help(context));
    }

    fn create_catalog_reader(&mut self) {
        self.steps.push(CreateStep::CatalogReader);
    }
}

#[test]
fn create_prepares_the_session_in_the_recovered_order() {
    let mut host = CreateHost {
        name: "parts.tcp".to_owned(),
        steps: Vec::new(),
    };

    assert_eq!(create_component_finder(&mut host), "parts.tcp");

    assert_eq!(
        host.steps,
        [
            CreateStep::TreeHandler,
            CreateStep::Colors,
            CreateStep::Images,
            CreateStep::ResultList(RESULT_LIST_SEPARATOR),
            CreateStep::ReadName,
            CreateStep::WriteName("parts.tcp".to_owned()),
            CreateStep::Help(HELP_CONTEXT),
            CreateStep::CatalogReader,
        ]
    );
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum TeardownStep {
    ResultList,
    Images,
    TreeHandler,
}

#[derive(Debug, Default)]
struct TeardownHost {
    steps: Vec<TeardownStep>,
}

impl ComponentFinderTeardownHost for TeardownHost {
    fn release_result_list(&mut self) {
        self.steps.push(TeardownStep::ResultList);
    }

    fn reset_shared_images(&mut self) {
        self.steps.push(TeardownStep::Images);
    }

    fn restore_tree_handler(&mut self) {
        self.steps.push(TeardownStep::TreeHandler);
    }
}

#[test]
fn destroy_restores_the_tree_handler_last() {
    let mut host = TeardownHost::default();

    destroy_component_finder(&mut host);

    assert_eq!(
        host.steps,
        [
            TeardownStep::ResultList,
            TeardownStep::Images,
            TeardownStep::TreeHandler,
        ]
    );
}

#[test]
fn the_info_tip_shows_only_the_rows_own_description() {
    assert_eq!(
        parts_info_tip(&PartsListRow {
            name: "R1".to_owned(),
            description: "Resistor".to_owned(),
        }),
        "Resistor"
    );
    assert_eq!(parts_info_tip(&PartsListRow::default()), "");
}

#[test]
fn backspace_and_escape_discard_the_prefix_but_reach_the_list() {
    let mut search = IncrementalSearch::default();
    assert_eq!(
        search.apply_key('r', 0),
        IncrementalSearchOutcome::Search("r".to_owned())
    );

    assert_eq!(
        search.apply_key('\u{8}', 10),
        IncrementalSearchOutcome::Cleared
    );
    assert_eq!(search.prefix(), "");

    assert_eq!(
        search.apply_key('x', 20),
        IncrementalSearchOutcome::Search("x".to_owned())
    );
    assert_eq!(
        search.apply_key('\u{1b}', 30),
        IncrementalSearchOutcome::Cleared
    );
    assert_eq!(search.prefix(), "");
}

#[test]
fn typing_accumulates_a_prefix_until_the_recovered_timeout_elapses() {
    let mut search = IncrementalSearch::default();

    assert_eq!(
        search.apply_key('r', 1_000),
        IncrementalSearchOutcome::Search("r".to_owned())
    );
    assert_eq!(
        search.apply_key('e', 1_500),
        IncrementalSearchOutcome::Search("re".to_owned())
    );
    assert_eq!(
        search.apply_key('s', 1_500 + INCREMENTAL_SEARCH_TIMEOUT_MS + 1),
        IncrementalSearchOutcome::Search("s".to_owned())
    );
}

#[test]
fn the_prefix_stops_growing_at_the_recovered_limit_but_still_searches() {
    let mut search = IncrementalSearch::default();
    for index in 0..INCREMENTAL_SEARCH_MAX_LENGTH {
        let outcome = search.apply_key('a', i32::try_from(index).unwrap_or(0));
        assert!(matches!(outcome, IncrementalSearchOutcome::Search(_)));
    }
    assert_eq!(search.prefix().len(), INCREMENTAL_SEARCH_MAX_LENGTH);

    let outcome = search.apply_key('b', 60);

    assert_eq!(search.prefix().len(), INCREMENTAL_SEARCH_MAX_LENGTH);
    assert_eq!(
        outcome,
        IncrementalSearchOutcome::Search(search.prefix().to_owned())
    );
}

#[test]
fn control_characters_outside_the_recovered_range_are_ignored() {
    let mut search = IncrementalSearch::default();

    assert_eq!(search.apply_key('\t', 0), IncrementalSearchOutcome::Ignored);
    assert_eq!(search.apply_key('\r', 0), IncrementalSearchOutcome::Ignored);
    assert_eq!(search.prefix(), "");
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum SearchStep {
    Window(String, String),
    Pump,
    Search(String),
    Close,
}

#[derive(Debug, Default)]
struct SearchHost {
    selected: Option<String>,
    steps: Vec<SearchStep>,
}

impl LibrarySearchHost for SearchHost {
    fn selected_library_file(&mut self) -> Option<String> {
        self.selected.clone()
    }

    fn show_search_window(&mut self, title: &str, status: &str) {
        self.steps
            .push(SearchStep::Window(title.to_owned(), status.to_owned()));
    }

    fn process_application_messages(&mut self) {
        self.steps.push(SearchStep::Pump);
    }

    fn search_library(&mut self, file: &str) {
        self.steps.push(SearchStep::Search(file.to_owned()));
    }

    fn close_search_window(&mut self) {
        self.steps.push(SearchStep::Close);
    }
}

#[test]
fn a_double_click_with_a_selection_shows_the_window_then_searches() {
    let mut host = SearchHost {
        selected: Some("lib.tlb".to_owned()),
        steps: Vec::new(),
    };

    assert!(search_selected_library(&mut host));

    assert_eq!(
        host.steps,
        [
            SearchStep::Window(
                SEARCH_WINDOW_TITLE.to_owned(),
                SEARCH_WINDOW_STATUS.to_owned()
            ),
            SearchStep::Pump,
            SearchStep::Search("lib.tlb".to_owned()),
            SearchStep::Close,
        ]
    );
}

#[test]
fn a_double_click_without_a_selection_shows_no_window_at_all() {
    let mut host = SearchHost::default();

    assert!(!search_selected_library(&mut host));

    assert!(host.steps.is_empty());
}

#[test]
fn the_catalogue_combo_only_invalidates_the_visible_results() {
    let mut window = Window::new(catalogue());
    window.update(Message::MatchPositionChanged(MatchPosition::Start));
    window.update(Message::QueryChanged("opamp".to_owned()));
    window.search_catalogues();
    assert!(!window.visible_results.is_empty());

    window.catalogue_selection_changed();

    assert!(window.visible_results.is_empty());
    assert_eq!(window.selected_result, None);
    assert!(!window.insert_enabled);
    assert!(!window.backing_results.is_empty());
}
