use iced::keyboard::{Key, Modifiers, key::Named};

use super::{Chord, command_for, function_number};
use crate::schematic_editor::command_state::EditorState;
use crate::schematic_editor::menu_tree::{MAIN_MENU, MenuEntry};

fn character(letter: &str) -> Key {
    Key::Character(letter.into())
}

fn drawn() -> EditorState {
    EditorState {
        has_components: true,
        ..EditorState::default()
    }
}

#[test]
fn every_shortcut_the_menu_shows_can_be_read() {
    fn walk(entries: &'static [MenuEntry], unreadable: &mut Vec<&'static str>) {
        for entry in entries {
            if let Some(text) = entry.shortcut
                && Chord::parse(text).is_none()
            {
                unreadable.push(text);
            }
            walk(entry.children, unreadable);
        }
    }

    let mut unreadable = Vec::new();
    walk(MAIN_MENU, &mut unreadable);
    assert!(unreadable.is_empty(), "cannot read {unreadable:?}");
}

#[test]
fn ctrl_n_makes_a_new_document() {
    let found = command_for(&character("n"), Modifiers::CTRL, EditorState::default());
    assert_eq!(found, Some("mnNew"));
}

#[test]
fn the_same_letter_without_control_chooses_nothing() {
    let found = command_for(&character("n"), Modifiers::empty(), EditorState::default());
    assert_eq!(found, None);
}

#[test]
fn shift_and_control_together_are_their_own_shortcut() {
    // `Ctrl+D` is not a shortcut in this menu; `Shift+Ctrl+D` is.
    let both = Modifiers::CTRL | Modifiers::SHIFT;
    assert_eq!(
        command_for(&character("d"), both, EditorState::default()),
        Some("mnAnalysisResults")
    );
    assert_eq!(
        command_for(&character("d"), Modifiers::CTRL, EditorState::default()),
        None
    );
}

#[test]
fn a_shortcut_does_not_fire_while_its_command_is_greyed() {
    // Save is greyed on an empty sheet and offered once something is drawn.
    assert_eq!(
        command_for(&character("s"), Modifiers::CTRL, EditorState::default()),
        None
    );
    assert_eq!(
        command_for(&character("s"), Modifiers::CTRL, drawn()),
        Some("Save")
    );
}

#[test]
fn undo_and_redo_shortcuts_follow_the_active_document_history() {
    let undoable = EditorState {
        can_undo: true,
        ..EditorState::default()
    };
    let redoable = EditorState {
        can_redo: true,
        ..EditorState::default()
    };

    assert_eq!(
        command_for(&character("z"), Modifiers::CTRL, EditorState::default()),
        None
    );
    assert_eq!(
        command_for(&character("z"), Modifiers::CTRL, undoable),
        Some("mnUndo")
    );
    assert_eq!(
        command_for(&character("y"), Modifiers::CTRL, EditorState::default()),
        None
    );
    assert_eq!(
        command_for(&character("y"), Modifiers::CTRL, redoable),
        Some("mnRedo")
    );
}

#[test]
fn a_function_key_is_read_by_its_number() {
    let found = command_for(
        &Key::Named(Named::F5),
        Modifiers::empty(),
        EditorState::default(),
    );
    assert!(found.is_some());
}

#[test]
fn a_letter_matches_whatever_its_case() {
    assert_eq!(
        command_for(&character("N"), Modifiers::CTRL, EditorState::default()),
        Some("mnNew")
    );
}

#[test]
fn a_spelling_this_does_not_know_is_left_alone() {
    assert!(Chord::parse("Ctrl+Meta").is_none());
    assert!(Chord::parse("Ctrl+").is_none());
    assert!(Chord::parse("Shift").is_none());
}

#[test]
fn the_modifiers_have_to_match_exactly() {
    // `Ctrl+Alt+T` must not answer to `Ctrl+T`, which is its own command.
    let ctrl_alt = Modifiers::CTRL | Modifiers::ALT;
    let with_alt = command_for(&character("t"), ctrl_alt, EditorState::default());
    let without = command_for(&character("t"), Modifiers::CTRL, EditorState::default());

    assert!(with_alt.is_some());
    assert!(without.is_some());
    assert_ne!(with_alt, without);
}

#[test]
fn every_function_key_maps_to_its_number() {
    let keys = [
        (Named::F1, 1),
        (Named::F2, 2),
        (Named::F3, 3),
        (Named::F4, 4),
        (Named::F5, 5),
        (Named::F6, 6),
        (Named::F7, 7),
        (Named::F8, 8),
        (Named::F9, 9),
        (Named::F10, 10),
        (Named::F11, 11),
        (Named::F12, 12),
    ];

    for (key, expected) in keys {
        assert_eq!(function_number(key), Some(expected));
    }
    assert_eq!(function_number(Named::Enter), None);
}

#[test]
fn named_editing_keys_match_only_their_own_chords() {
    let empty = Modifiers::empty();
    assert!(
        Chord::parse("Space").is_some_and(|chord| chord.matches(&Key::Named(Named::Space), empty))
    );
    assert!(
        Chord::parse("Ins").is_some_and(|chord| chord.matches(&Key::Named(Named::Insert), empty))
    );
    assert!(
        Chord::parse("Del").is_some_and(|chord| chord.matches(&Key::Named(Named::Delete), empty))
    );
    assert!(
        !Chord::parse("Space")
            .is_some_and(|chord| chord.matches(&Key::Named(Named::Delete), empty))
    );
}
