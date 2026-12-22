use iced::Task;
use tiara_core::hdl_picker::{CatalogDevice, HdlCatalog, PickerTarget};

use super::{CategoryChoice, HelpEventResult, Message, ModalResult, State};

fn catalog() -> HdlCatalog {
    HdlCatalog::new(
        vec!["Logic".to_owned(), "Unlisted".to_owned()],
        vec![
            CatalogDevice {
                name: "and2".to_owned(),
                category_index: 0,
            },
            CatalogDevice {
                name: "missing".to_owned(),
                category_index: 1,
            },
        ],
        [("and2".to_owned(), "Two-input AND".to_owned())],
    )
}

fn state() -> State {
    State::new("All", vec!["AND2".to_owned(), "RAM".to_owned()], catalog())
}

fn discard(task: Task<Message>) {
    drop(task);
}

#[test]
fn create_initializes_help_description_and_selection_state() {
    let state = state();

    assert_eq!(state.help_topic(), "");
    assert_eq!(state.help_context(), 1);
    assert!(state.descriptions_enabled());
    assert_eq!(state.staged_complete_index(), None);
}

#[test]
fn create_message_clears_stale_lifecycle_values() {
    let mut state = state();
    state.help_topic = "stale topic".to_owned();
    state.help_context = 99;
    state.descriptions_enabled = false;
    state.selected_visible_index = Some(1);
    state.staged_complete_index = Some(1);

    discard(state.update(Message::Created));

    assert_eq!(state.help_topic(), "");
    assert_eq!(state.help_context(), 1);
    assert!(state.descriptions_enabled());
    assert_eq!(state.selected_visible_index, None);
    assert_eq!(state.staged_complete_index(), None);
}

#[test]
fn help_suppresses_default_and_queues_exact_nonempty_topic() {
    let mut state = state();
    state.set_help_topic("HDL picker overview");

    let result = state.on_help();

    assert_eq!(
        result,
        HelpEventResult {
            handled: true,
            call_default_help: false,
        }
    );
    assert_eq!(state.help_requests(), ["HDL picker overview"]);
    assert_eq!(state.take_help_requests(), ["HDL picker overview"]);
    assert!(state.help_requests().is_empty());
}

#[test]
fn empty_help_topic_is_handled_without_host_request() {
    let mut state = state();

    discard(state.update(Message::HelpRequested));

    assert!(state.help_requests().is_empty());
}

#[test]
fn show_rebuilds_description_mode_categories_and_all_rows() {
    let mut state = state();
    state.categories.clear();
    state.select_category(1);
    state.select_visible_entry(0);

    discard(state.update(Message::Shown));

    assert_eq!(state.category_labels(), ["All", "Logic", "Unlisted"]);
    assert_eq!(state.lists().category_index, 0);
    assert_eq!(state.lists().active_entries, ["AND2", "RAM"]);
    assert_eq!(state.selected_visible_index(), None);
    assert_eq!(state.position_text(), "0/2");
}

#[test]
fn show_in_alternate_mode_only_selects_visible_row_zero() {
    let mut state = state();
    state.descriptions_enabled = false;
    state.select_category(1);

    state.on_show();

    assert_eq!(state.lists().category_index, 1);
    assert_eq!(state.lists().active_entries, ["AND2"]);
    assert_eq!(state.selected_visible_index(), Some(0));
}

#[test]
fn destroy_releases_catalog_and_all_four_owned_lists() {
    let mut state = state();

    discard(state.update(Message::Destroyed));

    assert_eq!(state.catalog, HdlCatalog::default());
    assert!(state.categories.is_empty());
    assert!(state.lists.complete_entries.is_empty());
    assert!(state.lists.active_entries.is_empty());
    assert!(state.lists.display_entries.is_empty());

    state.on_destroy();
    assert_eq!(state.catalog, HdlCatalog::default());
    assert!(state.categories.is_empty());
}

#[test]
fn category_rebuild_resets_selection_and_position() {
    let mut state = state();
    discard(state.update(Message::EntrySelected(1)));
    assert_eq!(state.position_text(), "2/2");
    discard(state.update(Message::CategorySelected(CategoryChoice {
        index: 1,
        label: "Logic".to_owned(),
    })));
    assert_eq!(state.lists().active_entries, ["AND2"]);
    assert_eq!(state.position_text(), "0/1");
    assert_eq!(state.staged_complete_index(), None);
}

#[test]
fn ok_maps_unpadded_active_name_to_complete_index() {
    let mut state = state();
    discard(state.update(Message::CategorySelected(CategoryChoice {
        index: 1,
        label: "Logic".to_owned(),
    })));
    assert!(state.lists().display_entries[0].contains("Two-input AND"));
    discard(state.update(Message::EntrySelected(0)));
    discard(state.update(Message::Ok));
    assert_eq!(state.modal_result(), ModalResult::Ok);
    assert_eq!(state.staged_complete_index(), Some(0));
}

#[test]
fn ok_with_no_selection_accepts_modal_but_stages_no_index() {
    let mut state = state();
    discard(state.update(Message::Ok));
    assert_eq!(state.modal_result(), ModalResult::Ok);
    assert_eq!(state.staged_complete_index(), None);
}

#[test]
fn catalog_name_absent_from_complete_list_stages_no_index() {
    let mut state = state();
    discard(state.update(Message::CategorySelected(CategoryChoice {
        index: 2,
        label: "Unlisted".to_owned(),
    })));
    discard(state.update(Message::EntrySelected(0)));
    discard(state.update(Message::Ok));
    assert_eq!(state.staged_complete_index(), None);
}

#[test]
fn copy_back_is_transactional_for_cancel_invalid_and_valid_results() {
    let original = PickerTarget {
        selected_entry: "OLD".to_owned(),
        secondary_text: "keep".to_owned(),
        reset_value: 9,
    };
    let mut state = state();
    let mut target = original.clone();
    assert_eq!(state.copy_back(&mut target), -1);
    assert_eq!(target, original);
    discard(state.update(Message::EntrySelected(1)));
    discard(state.update(Message::Ok));
    assert_eq!(state.copy_back(&mut target), 57);
    assert_eq!(target.selected_entry, "RAM");
    assert!(target.secondary_text.is_empty());
    assert_eq!(target.reset_value, 0);
}
