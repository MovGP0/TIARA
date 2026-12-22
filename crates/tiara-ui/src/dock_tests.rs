use super::Dock;
use crate::window_catalog::WindowKind;

#[test]
fn the_editor_is_docked_from_the_start_and_on_its_own() {
    let dock = Dock::default();
    assert_eq!(dock.regions(), 1);
    assert_eq!(dock.focused_kind(), WindowKind::SchematicEditor);
    assert_eq!(dock.docked(), [WindowKind::SchematicEditor]);
}

#[test]
fn the_first_instrument_opens_beside_the_circuit_rather_than_over_it() {
    let mut dock = Dock::default();
    dock.show(WindowKind::Oscilloscope);

    assert_eq!(dock.regions(), 2);
    assert_eq!(dock.focused_kind(), WindowKind::Oscilloscope);
    // The circuit is still there, which is the whole point.
    assert!(dock.holds(WindowKind::SchematicEditor));
}

#[test]
fn the_next_instrument_joins_the_first_as_a_tab() {
    let mut dock = Dock::default();
    dock.show(WindowKind::Oscilloscope);
    dock.show(WindowKind::Multimeter);

    // Still two regions: the circuit, and the instruments beside it.
    assert_eq!(dock.regions(), 2);
    assert_eq!(dock.focused_kind(), WindowKind::Multimeter);

    let beside = dock.beside_the_editor().unwrap();
    let group = dock.group(beside).unwrap();
    assert_eq!(
        group.tabs(),
        [WindowKind::Oscilloscope, WindowKind::Multimeter]
    );
    assert_eq!(group.active(), 1);
}

#[test]
fn a_window_already_docked_is_brought_forward_rather_than_opened_twice() {
    let mut dock = Dock::default();
    dock.show(WindowKind::Oscilloscope);
    dock.show(WindowKind::Multimeter);
    dock.show(WindowKind::Oscilloscope);

    assert_eq!(dock.focused_kind(), WindowKind::Oscilloscope);
    assert_eq!(dock.docked().len(), 3);
    let beside = dock.beside_the_editor().unwrap();
    assert_eq!(dock.group(beside).unwrap().active(), 0);
}

#[test]
fn showing_the_editor_gives_the_circuit_the_keyboard_again() {
    let mut dock = Dock::default();
    dock.show(WindowKind::Oscilloscope);
    assert_ne!(dock.focused(), dock.editor);

    dock.show(WindowKind::SchematicEditor);
    assert_eq!(dock.focused(), dock.editor);
    assert_eq!(dock.focused_kind(), WindowKind::SchematicEditor);
}

#[test]
fn a_tab_can_be_brought_forward_by_hand() {
    let mut dock = Dock::default();
    dock.show(WindowKind::Oscilloscope);
    dock.show(WindowKind::Multimeter);
    let beside = dock.beside_the_editor().unwrap();

    dock.select(beside, 0);
    assert_eq!(dock.focused_kind(), WindowKind::Oscilloscope);

    // A tab that is not there is ignored.
    dock.select(beside, 9);
    assert_eq!(dock.focused_kind(), WindowKind::Oscilloscope);
}

#[test]
fn closing_a_tab_leaves_the_others() {
    let mut dock = Dock::default();
    dock.show(WindowKind::Oscilloscope);
    dock.show(WindowKind::Multimeter);
    let beside = dock.beside_the_editor().unwrap();

    dock.close(beside, 0);
    assert_eq!(dock.regions(), 2);
    assert_eq!(dock.group(beside).unwrap().tabs(), [WindowKind::Multimeter]);
    assert_eq!(dock.focused_kind(), WindowKind::Multimeter);
}

#[test]
fn closing_the_last_tab_of_a_region_takes_the_region_away() {
    let mut dock = Dock::default();
    dock.show(WindowKind::Oscilloscope);
    let beside = dock.beside_the_editor().unwrap();

    dock.close(beside, 0);
    assert_eq!(dock.regions(), 1);
    assert_eq!(dock.focused_kind(), WindowKind::SchematicEditor);
    assert_eq!(dock.docked(), [WindowKind::SchematicEditor]);
}

#[test]
fn the_editor_cannot_be_closed() {
    let mut dock = Dock::default();
    let editor = dock.editor;

    dock.close(editor, 0);
    assert_eq!(dock.regions(), 1);
    assert!(dock.holds(WindowKind::SchematicEditor));
}

#[test]
fn closing_a_tab_that_is_not_there_changes_nothing() {
    let mut dock = Dock::default();
    dock.show(WindowKind::Oscilloscope);
    let beside = dock.beside_the_editor().unwrap();

    dock.close(beside, 7);
    assert_eq!(dock.docked().len(), 2);
}

#[test]
fn an_instrument_opens_beside_the_circuit_again_after_being_closed() {
    let mut dock = Dock::default();
    dock.show(WindowKind::Oscilloscope);
    let beside = dock.beside_the_editor().unwrap();
    dock.close(beside, 0);

    dock.show(WindowKind::Multimeter);
    assert_eq!(dock.regions(), 2);
    assert_eq!(dock.focused_kind(), WindowKind::Multimeter);
}

#[test]
fn the_keyboard_follows_the_region_it_is_given_to() {
    let mut dock = Dock::default();
    dock.show(WindowKind::Oscilloscope);
    let editor = dock.editor;

    dock.focus(editor);
    assert_eq!(dock.focused_kind(), WindowKind::SchematicEditor);
}

#[test]
fn a_dialog_can_close_itself_by_kind() {
    let mut dock = Dock::default();
    dock.show(WindowKind::SelectTinaFolder);
    dock.show(WindowKind::Oscilloscope);

    dock.close_window(WindowKind::SelectTinaFolder);

    assert!(!dock.holds(WindowKind::SelectTinaFolder));
    assert!(dock.holds(WindowKind::Oscilloscope));
}
