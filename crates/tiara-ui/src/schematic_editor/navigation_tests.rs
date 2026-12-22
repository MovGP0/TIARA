use super::{object_of, page_of};
use crate::component_explorer::{PageId, SchematicNavigation};
use crate::schematic_editor::{Message, SchematicEditor};
use tiara_core::schematic_document::Point;

/// An editor with one part on each of two circuits.
fn two_circuits() -> SchematicEditor {
    let mut editor = SchematicEditor::default();
    editor.sheet_mut().place("R", Point::new(2, 2));
    editor.update(Message::MenuCommand("mnNew"));
    editor.sheet_mut().place("C", Point::new(60, 40));
    editor
}

#[test]
fn a_page_is_one_of_the_open_circuits() {
    let editor = two_circuits();

    assert_eq!(editor.active_page_index(), Some(1));
    assert_eq!(editor.open_page_index(page_of(0)), Some(0));
    assert_eq!(editor.open_page_index(page_of(1)), Some(1));
    // A page that is not open is not there.
    assert_eq!(editor.open_page_index(PageId(9)), None);
}

#[test]
fn revealing_a_part_opens_its_circuit_and_picks_it_out() {
    let mut editor = two_circuits();
    let first = editor.workspace.all()[0].sheet().document().parts()[0].id;
    let target = object_of(0, first, Point::new(2, 2));

    editor.activate_page(target.owning_page);
    assert_eq!(editor.workspace.active_index(), 0);

    editor.clear_active_selection();
    editor.select_target_and_identity_matches(target);
    assert!(editor.sheet().document().is_selected(first));
}

#[test]
fn the_visible_rectangle_is_the_window_the_editor_draws() {
    let editor = SchematicEditor::default();
    let window = editor.visible_rectangle();

    assert!((window.x - 0.0).abs() < f32::EPSILON);
    assert!((window.y - 0.0).abs() < f32::EPSILON);
    assert!(window.width > 0.0);
    assert!(window.height > 0.0);
}

#[test]
fn something_already_in_view_moves_the_window_nowhere() {
    let mut editor = SchematicEditor::default();
    let before = editor.visible_rectangle();

    let id = editor.sheet_mut().place("R", Point::new(3, 3));
    editor.pan_to_reveal(object_of(0, id, Point::new(3, 3)), 1.0);

    let after = editor.visible_rectangle();
    assert!((before.x - after.x).abs() < f32::EPSILON);
    assert!((before.y - after.y).abs() < f32::EPSILON);
}

#[test]
fn something_off_the_edge_brings_the_window_to_it() {
    let mut editor = SchematicEditor::default();
    let far = Point::new(200, 120);
    let id = editor.sheet_mut().place("R", far);

    editor.pan_to_reveal(object_of(0, id, far), 2.0);

    let window = editor.visible_rectangle();
    assert!(window.x > 0.0, "the window should have moved across");
    assert!(window.y > 0.0, "the window should have moved down");
    assert!(window.contains(iced::Point::new(200.0, 120.0)));
}

#[test]
fn the_window_never_goes_past_the_top_left_of_the_sheet() {
    let mut editor = SchematicEditor::default();
    let far = Point::new(200, 120);
    let id = editor.sheet_mut().place("R", far);
    editor.pan_to_reveal(object_of(0, id, far), 2.0);

    // Coming back to something at the corner puts the window back at it
    // and no further.
    let near = Point::new(0, 0);
    let close = editor.sheet_mut().place("C", near);
    editor.pan_to_reveal(object_of(0, close, near), 2.0);

    let window = editor.visible_rectangle();
    assert!((window.x - 0.0).abs() < f32::EPSILON);
    assert!((window.y - 0.0).abs() < f32::EPSILON);
}

#[test]
fn a_part_is_drawn_where_the_window_puts_it() {
    let mut editor = SchematicEditor::default();
    editor.sheet_mut().place("R", Point::new(5, 5));

    // With the window at the corner, the part is five squares in.
    let at = editor.transform().project(iced::Point::new(40.0, 40.0));
    assert_eq!(at, iced::Point::new(52.0, 52.0));

    editor.bring_into_view(Point::new(60, 40), 0);
    let moved = editor.transform().project(iced::Point::new(480.0, 320.0));
    assert!(moved.x >= 12.0 && moved.y >= 12.0);
    assert!(moved.x < editor.viewport_size.width && moved.y < editor.viewport_size.height);
    // And what is now behind the window is not drawn at all.
    let hidden = editor.transform().project(iced::Point::ORIGIN);
    assert!(hidden.x < 0.0 && hidden.y < 0.0);
}
