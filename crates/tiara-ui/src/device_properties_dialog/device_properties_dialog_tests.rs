use iced::Task;

use super::{Message, NameHintLayout, NameHintPopup, Point, State};

fn discard(task: Task<Message>) {
    drop(task);
}

#[test]
fn create_message_constructs_hidden_empty_name_hint_state() {
    let mut state = State::new();
    assert!(state.name_hint_popup().is_none());

    discard(state.update(Message::Created));

    let popup = state.name_hint_popup().expect("created hint popup");
    assert!(!popup.is_visible());
    assert!(popup.text().is_empty());
}

#[test]
fn repeated_create_replaces_the_owned_helper_with_default_state() {
    let mut state = State::new();

    state.on_create();
    state.on_create();

    let popup = state.name_hint_popup().expect("recreated hint popup");
    assert!(!popup.is_visible());
    assert!(popup.text().is_empty());
}

#[test]
fn destroy_message_removes_the_owned_hint_and_is_repeatable() {
    let mut state = State::new();
    state.on_create();

    discard(state.update(Message::Destroyed));
    assert!(state.name_hint_popup().is_none());

    state.on_destroy();
    assert!(state.name_hint_popup().is_none());
}

#[test]
fn every_name_key_down_hides_hint_without_changing_text() {
    let mut state = State::new();
    state.on_create();
    let popup = state.name_hint_popup.as_mut().expect("created hint popup");
    popup.text = "Expected name syntax".to_owned();
    popup.visible = true;

    discard(state.update(Message::NameKeyDown));

    let popup = state.name_hint_popup().expect("retained hint popup");
    assert!(!popup.is_visible());
    assert_eq!(popup.text(), "Expected name syntax");
}

#[test]
fn name_key_down_without_created_helper_is_a_no_op() {
    let mut state = State::new();

    state.on_name_key_down();

    assert!(state.name_hint_popup().is_none());
}

#[test]
fn star_key_is_consumed_and_shows_centered_hint_below_editor() {
    let mut state = State::new();
    state.on_create();

    discard(state.update(Message::NameKeyPressed {
        character: '*',
        hint_text: "Localized name syntax".to_owned(),
        layout: NameHintLayout {
            editor_left: 100,
            editor_top: 40,
            editor_width: 80,
            editor_height: 20,
            popup_width: 30,
        },
    }));

    let popup = state.name_hint_popup().expect("visible hint popup");
    assert!(state.last_key_consumed());
    assert!(popup.is_visible());
    assert_eq!(popup.text(), "Localized name syntax");
    assert_eq!(popup.position(), Point { x: 125, y: 70 });
}

#[test]
fn colon_also_triggers_but_other_characters_are_unchanged() {
    let mut state = State::new();
    state.on_create();
    let layout = NameHintLayout {
        editor_left: 100,
        editor_top: 40,
        editor_width: 80,
        editor_height: 20,
        popup_width: 100,
    };

    assert!(state.on_name_key_press(':', "Syntax", layout));
    assert_eq!(
        state.name_hint_popup().map(NameHintPopup::position),
        Some(Point { x: 90, y: 70 })
    );
    assert!(!state.on_name_key_press(';', "Replacement", layout));

    let popup = state.name_hint_popup().expect("retained hint popup");
    assert!(popup.is_visible());
    assert_eq!(popup.text(), "Syntax");
    assert_eq!(popup.position(), Point { x: 90, y: 70 });
}
