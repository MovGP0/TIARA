use super::{
    Arrange, Document, HISTORY_DEPTH, NoteKind, Point, Rotation, ShapeKind, Sheet, WireKind,
};

fn sheet_with(kinds: &[&str]) -> Sheet {
    let mut sheet = Sheet::default();
    for (index, kind) in kinds.iter().enumerate() {
        let at = Point::new(
            i32::try_from(index).unwrap_or(0) * 10,
            i32::try_from(index).unwrap_or(0) * 10,
        );
        sheet.place(*kind, at);
    }
    sheet.clear_selection();
    sheet
}

#[test]
fn macro_instance_edits_keep_outer_pins_and_copy_bodies_by_value() {
    let mut body = Sheet::default();
    let child = body.place("R", Point::new(1, 2));
    body.set_value(child, "1k");
    let mut sheet = Sheet::default();
    let instance = sheet.place_with_pins(
        "U",
        Point::new(10, 10),
        Rotation::None,
        false,
        "U1",
        vec![super::Pin::new("IN", Point::new(-2, 0))],
    );
    assert!(sheet.set_macro_body(instance, body.document().clone()));
    sheet.select(instance, false);
    sheet.copy_selection();
    sheet.paste(Point::new(20, 0));
    let copied = sheet.document().selected_parts()[0].id;
    let outside = sheet.document().parts().to_vec();
    sheet.select(instance, false);
    assert!(sheet.enter_macro());
    sheet.set_value(child, "2k");
    assert!(sheet.leave_macro());
    assert_eq!(sheet.document().parts(), outside);
    assert_eq!(
        sheet.document().macro_body(instance).unwrap().parts()[0].value,
        "2k"
    );
    assert_eq!(
        sheet.document().macro_body(copied).unwrap().parts()[0].value,
        "1k"
    );
    sheet.select(copied, false);
    sheet.delete_selection();
    assert!(sheet.document().macro_body(copied).is_none());
    sheet.undo();
    assert!(sheet.document().macro_body(copied).is_some());
}

#[test]
fn a_new_sheet_is_empty_and_unmodified() {
    let sheet = Sheet::default();
    assert!(sheet.document().is_empty());
    assert!(!sheet.document().is_modified());
    assert!(!sheet.document().has_selection());
    assert!(!sheet.can_undo());
    assert!(!sheet.can_redo());
    assert!(!sheet.clipboard_has_content());
}

#[test]
fn generator_matching_is_one_edit_and_an_unchanged_choice_preserves_redo() -> Result<(), String> {
    let mut sheet = Sheet::default();
    assert!(!sheet.generator_matching());
    assert_eq!(sheet.generator_matching_unavailable(), None);
    sheet.set_generator_matching(false)?;
    assert!(!sheet.can_undo());
    assert!(!sheet.is_modified());
    let selected = sheet.place("R", Point::new(1, 2));
    sheet.mark_saved();
    let before = sheet.document().clone();
    sheet.set_generator_matching(true)?;
    sheet.set_generator_matching(true)?;
    assert!(sheet.is_modified());
    assert!(sheet.document().generator_matching());
    assert!(sheet.document().is_selected(selected));
    assert!(!before.same_contents(sheet.document()));
    sheet.undo();
    assert_eq!(sheet.document(), &before);
    assert!(!sheet.is_modified());
    sheet.set_generator_matching(false)?;
    assert!(sheet.can_redo());
    sheet.redo();
    sheet.mark_saved();
    assert!(!sheet.is_modified());
    sheet.undo();
    assert!(sheet.is_modified());
    sheet.redo();
    assert!(sheet.generator_matching());
    assert!(!sheet.is_modified());
    Ok(())
}

#[test]
fn generator_matching_uses_the_project_root_through_both_kinds_of_scope() -> Result<(), String> {
    let mut body = Sheet::default();
    let part = body.place("R", Point::new(2, 0));
    let mut sheet = Sheet::default();
    let instance = sheet.place("U", Point::new(0, 0));
    assert!(sheet.set_macro_body(instance, body.document().clone()));
    sheet.set_generator_matching(true)?;
    sheet.mark_saved();
    assert!(sheet.enter_macro());
    assert!(!sheet.document().generator_matching());
    assert!(sheet.generator_matching());
    sheet.select(part, false);
    assert!(sheet.enter_macro());
    for depth in [2, 1] {
        assert_eq!(sheet.macro_depth(), depth);
        assert!(sheet.generator_matching());
        assert!(sheet.project_document().generator_matching());
        let reason = sheet
            .generator_matching_unavailable()
            .ok_or("nested scope")?;
        assert!(reason.contains("top-level"));
        assert_eq!(sheet.set_generator_matching(false), Err(reason.into()));
        assert!(!sheet.can_undo());
        assert!(!sheet.is_modified());
        assert!(sheet.leave_macro());
    }
    assert_eq!(sheet.generator_matching_unavailable(), None);
    assert!(sheet.generator_matching());
    assert!(!sheet.is_modified());
    sheet.undo();
    assert!(!sheet.generator_matching());
    Ok(())
}

#[test]
fn generator_matching_rejects_native_edits_and_lossy_native_export()
-> Result<(), Box<dyn std::error::Error>> {
    use crate::schematic_file::{Error, new_document, validate_write};
    let original = new_document()?;
    let mut native = Sheet::holding(original.clone());
    let reason = native
        .generator_matching_unavailable()
        .ok_or("native source")?;
    assert!(reason.contains("native TSC"));
    assert_eq!(native.set_generator_matching(true), Err(reason.into()));
    assert_eq!(native.document(), &original);
    assert!(!native.can_undo());
    assert!(!native.is_modified());
    validate_write(&native)?;
    let mut draft = Sheet::default();
    draft.set_generator_matching(true)?;
    assert_eq!(
        validate_write(&draft),
        Err(Error::NativeGeneratorMatchingUnsupported)
    );
    assert!(draft.is_modified());
    draft.undo();
    validate_write(&draft)?;
    Ok(())
}

#[test]
fn placing_a_part_fills_the_sheet_and_selects_what_was_placed() {
    let mut sheet = Sheet::default();
    let id = sheet.place("R", Point::new(4, 4));

    assert!(!sheet.document().is_empty());
    assert!(sheet.document().is_modified());
    assert!(sheet.document().is_selected(id));
    assert_eq!(sheet.document().parts().len(), 1);
}

#[test]
fn placing_a_part_with_its_default_value_is_one_undo_step() {
    let mut sheet = Sheet::default();
    sheet.place_pinned_with_value("R", Point::new(4, 4), Vec::new(), "1k");

    assert_eq!(sheet.document().parts()[0].value, "1k");
    sheet.undo();
    assert!(sheet.document().is_empty());
    assert!(!sheet.can_undo());
}

#[test]
fn each_kind_is_numbered_from_one_and_keeps_counting() {
    let mut sheet = Sheet::default();
    sheet.place("R", Point::new(0, 0));
    sheet.place("R", Point::new(10, 0));
    sheet.place("C", Point::new(20, 0));

    let labels: Vec<&str> = sheet
        .document()
        .parts()
        .iter()
        .map(|part| part.label.as_str())
        .collect();
    assert_eq!(labels, ["R1", "R2", "C1"]);
}

#[test]
fn a_wire_from_a_place_to_itself_is_not_drawn() {
    let mut sheet = Sheet::default();
    assert!(
        sheet
            .draw_wire(Point::new(1, 1), Point::new(1, 1), WireKind::Wire)
            .is_none()
    );
    assert!(sheet.document().is_empty());

    assert!(
        sheet
            .draw_wire(Point::new(1, 1), Point::new(5, 1), WireKind::Wire)
            .is_some()
    );
    assert_eq!(sheet.document().wires().len(), 1);
}

#[test]
fn a_bus_is_a_line_that_says_it_is_one() {
    let mut sheet = Sheet::default();
    sheet.draw_wire(Point::new(0, 0), Point::new(8, 0), WireKind::Bus);

    assert_eq!(sheet.document().wires()[0].kind, WireKind::Bus);
    assert_eq!(WireKind::default(), WireKind::Wire);
}

#[test]
fn the_eight_shapes_are_the_ones_the_resource_offers() {
    assert_eq!(ShapeKind::ALL.len(), 8);
    assert_eq!(ShapeKind::Line.command(), "mnLine");
    assert_eq!(ShapeKind::Arc.command(), "mnArc");
    assert_eq!(
        ShapeKind::from_command("mnRectangle"),
        Some(ShapeKind::Rectangle)
    );
    assert_eq!(ShapeKind::from_command("mnWire"), None);
}

#[test]
fn a_shape_needs_two_different_places() {
    let mut sheet = Sheet::default();
    assert!(
        sheet
            .draw_shape(ShapeKind::Rectangle, Point::new(1, 1), Point::new(1, 1))
            .is_none()
    );
    assert!(sheet.document().is_empty());

    assert!(
        sheet
            .draw_shape(ShapeKind::Rectangle, Point::new(1, 1), Point::new(9, 5))
            .is_some()
    );
    assert_eq!(sheet.document().shapes().len(), 1);
}

#[test]
fn a_shape_is_selected_moved_and_deleted_like_everything_else() {
    let mut sheet = Sheet::default();
    sheet.draw_shape(ShapeKind::Ellipse, Point::new(0, 0), Point::new(8, 8));
    sheet.select_all();

    sheet.move_selection(2, 3);
    assert_eq!(sheet.document().shapes()[0].from, Point::new(2, 3));
    assert_eq!(sheet.document().shapes()[0].to, Point::new(10, 11));

    sheet.delete_selection();
    assert!(sheet.document().is_empty());
}

#[test]
fn a_macro_is_not_entered_without_a_selection() {
    let mut sheet = sheet_with(&["R"]);
    assert!(!sheet.enter_macro());
    assert!(!sheet.inside_macro());
}

// SE-MACRO-PERSIST-001: leaving must retain the edited component value.
#[test]
fn macro_edits_survive_leaving_and_form_one_outer_undo_transaction() {
    let mut sheet = sheet_with(&["R", "C"]);
    let selected = sheet.document().parts()[1].id;
    sheet.select(selected, false);
    let before = sheet.document().clone();
    assert!(sheet.enter_macro());
    let inner_id = sheet.document().parts()[0].id;
    sheet.set_value(inner_id, "2u");
    sheet.place("L", Point::new(9, 9));
    assert!(sheet.leave_macro());
    assert_eq!(sheet.document().parts()[1].value, "2u");
    assert_eq!(sheet.document().parts().len(), 3);
    sheet.undo();
    assert_eq!(sheet.document(), &before);
    sheet.redo();
    assert_eq!(sheet.document().parts()[1].value, "2u");
}

#[test]
fn macro_scope_preserves_the_global_component_identity() {
    let mut sheet = sheet_with(&["R", "C"]);
    let selected = sheet.document().parts()[1].id;
    sheet.select(selected, false);
    assert!(sheet.enter_macro());
    assert_eq!(sheet.document().parts()[0].id, selected);
}

#[test]
fn macro_scope_preserves_parent_wires_to_unselected_input_ports() {
    use super::Pin;
    let mut sheet = Sheet::default();
    let part = sheet.place_pinned(
        "R",
        Point::new(0, 0),
        vec![
            Pin::new("1", Point::new(0, 0)),
            Pin::new("2", Point::new(8, 0)),
        ],
    );
    let boundary = sheet
        .draw_wire(Point::new(0, 0), Point::new(16, 0), WireKind::Wire)
        .unwrap();
    let internal = sheet
        .draw_wire(Point::new(8, 0), Point::new(8, 8), WireKind::Wire)
        .unwrap();
    let input_id = sheet.write(NoteKind::Input, Point::new(16, 0));
    sheet.select(part, false);
    sheet.enter_macro();
    assert_eq!(sheet.document().wires().len(), 1);
    assert_eq!(sheet.document().wires()[0].id, internal);
    sheet.select(internal, false);
    sheet.delete_selection();
    sheet.leave_macro();
    assert_eq!(sheet.document().wires().len(), 1);
    assert_eq!(sheet.document().wires()[0].id, boundary);
    assert_eq!(sheet.document().notes()[0].id, input_id);
}

#[test]
fn entering_a_macro_opens_what_was_selected_on_a_sheet_of_its_own() {
    let mut sheet = sheet_with(&["R", "C", "L"]);
    sheet.select(sheet.document().parts()[1].id, false);

    assert!(sheet.enter_macro());
    assert!(sheet.inside_macro());
    assert_eq!(sheet.macro_depth(), 1);

    let inside: Vec<&str> = sheet
        .document()
        .parts()
        .iter()
        .map(|part| part.kind.as_str())
        .collect();
    assert_eq!(inside, ["C"]);
}

#[test]
fn leaving_a_macro_keeps_parent_components_and_new_content() {
    let mut sheet = sheet_with(&["R", "C"]);
    sheet.select_all();
    sheet.enter_macro();
    sheet.place("L", Point::new(5, 5));

    assert!(sheet.leave_macro());
    assert!(!sheet.inside_macro());

    let outside: Vec<&str> = sheet
        .document()
        .parts()
        .iter()
        .map(|part| part.kind.as_str())
        .collect();
    assert_eq!(outside, ["R", "C", "L"]);
}

#[test]
fn a_macro_has_its_own_history() {
    let mut sheet = sheet_with(&["R"]);
    sheet.select_all();
    sheet.enter_macro();
    assert!(!sheet.can_undo());

    sheet.place("C", Point::new(9, 9));
    assert!(sheet.can_undo());

    sheet.leave_macro();

    // The entire inner edit is one outer transaction. The earlier outer
    // history remains available behind it.
    sheet.undo();
    assert_eq!(sheet.document().parts().len(), 1);
    assert_eq!(sheet.document().parts()[0].kind, "R");
    sheet.undo();
    assert!(sheet.document().is_empty());
}

#[test]
fn macro_scope_reserves_parent_labels_and_ids_for_new_and_nested_components() {
    let mut sheet = sheet_with(&["R", "R", "C"]);
    let parent_ids: Vec<_> = sheet
        .document()
        .parts()
        .iter()
        .map(|part| part.id)
        .collect();
    sheet.select(parent_ids[2], false);
    sheet.enter_macro();
    let added = sheet.place("R", Point::new(30, 30));
    assert_eq!(sheet.document().parts()[1].label, "R3");
    assert!(!parent_ids.contains(&added));
    sheet.enter_macro();
    let nested = sheet.place("R", Point::new(40, 40));
    assert_eq!(sheet.document().parts()[1].label, "R4");
    sheet.set_value(added, "2k");
    sheet.leave_macro();
    sheet.leave_macro();
    assert_eq!(sheet.document().parts().len(), 5);
    assert!(
        sheet
            .document()
            .parts()
            .iter()
            .any(|part| part.id == added && part.value == "2k")
    );
    assert!(
        sheet
            .document()
            .parts()
            .iter()
            .any(|part| part.id == nested)
    );
    let ids: std::collections::BTreeSet<_> = sheet
        .document()
        .parts()
        .iter()
        .map(|part| part.id)
        .collect();
    assert_eq!(ids.len(), 5);
    sheet.undo();
    assert_eq!(sheet.document().parts().len(), 3);
    sheet.redo();
    assert_eq!(sheet.document().parts().len(), 5);
}

#[test]
fn macro_scope_without_final_changes_preserves_parent_redo_and_saved_state() {
    let mut sheet = sheet_with(&["R"]);
    sheet.place("C", Point::new(10, 10));
    sheet.undo();
    sheet.mark_saved();
    let selected = sheet.document().parts()[0].id;
    sheet.select(selected, false);
    let before = sheet.document().clone();
    assert!(sheet.can_redo());
    sheet.enter_macro();
    sheet.place("L", Point::new(20, 20));
    sheet.undo();
    sheet.clear_selection();
    sheet.leave_macro();
    assert_eq!(sheet.document(), &before);
    assert!(sheet.can_redo());
    assert!(!sheet.document().is_modified());
    sheet.redo();
    assert_eq!(sheet.document().parts().len(), 2);
}

#[test]
fn macro_scope_keeps_drawing_edits_and_removals_without_changing_outside_notes() {
    let mut sheet = sheet_with(&["R", "C"]);
    let selected = sheet.document().parts()[0].id;
    let note = sheet.write(NoteKind::Text, Point::new(1, 2));
    let shape = sheet
        .draw_shape(ShapeKind::Rectangle, Point::new(0, 0), Point::new(8, 8))
        .unwrap();
    let outside = sheet.write(NoteKind::Text, Point::new(30, 30));
    let outside_note = sheet
        .document()
        .notes()
        .iter()
        .find(|note| note.id == outside)
        .unwrap()
        .clone();
    sheet.select(selected, false);
    sheet.select(note, true);
    sheet.select(shape, true);
    sheet.enter_macro();
    assert_eq!(sheet.document().notes().len(), 1);
    sheet.select(note, false);
    sheet.move_selection(2, 3);
    sheet.select(shape, false);
    sheet.delete_selection();
    let added = sheet.write(NoteKind::Output, Point::new(20, 20));
    sheet.leave_macro();
    assert!(sheet.document().shapes().is_empty());
    assert!(
        sheet
            .document()
            .notes()
            .iter()
            .any(|item| item.id == note && item.at == Point::new(3, 5))
    );
    assert!(sheet.document().notes().iter().any(|item| item.id == added));
    assert_eq!(
        sheet
            .document()
            .notes()
            .iter()
            .find(|note| note.id == outside),
        Some(&outside_note)
    );
}

#[test]
fn macro_scope_keeps_changed_component_order_between_unchanged_outer_components() {
    let mut sheet = sheet_with(&["R", "C", "L"]);
    let before = sheet.document().parts().to_vec();
    sheet.select(before[0].id, false);
    sheet.select(before[2].id, true);
    sheet.enter_macro();
    sheet.select(before[2].id, false);
    sheet.arrange(Arrange::ToBack);
    sheet.leave_macro();
    assert_eq!(
        sheet.document().parts(),
        &[before[2].clone(), before[1].clone(), before[0].clone()]
    );
}

#[test]
fn macro_scope_keeps_internal_wires_and_preserves_boundary_records() {
    use super::Pin;
    let mut sheet = Sheet::default();
    let a = sheet.place_pinned(
        "R",
        Point::new(0, 0),
        vec![
            Pin::new("1", Point::new(0, 0)),
            Pin::new("2", Point::new(8, 0)),
        ],
    );
    let b = sheet.place_pinned(
        "C",
        Point::new(16, 0),
        vec![
            Pin::new("1", Point::new(0, 0)),
            Pin::new("2", Point::new(8, 0)),
        ],
    );
    let outside = sheet.place_pinned(
        "V",
        Point::new(32, 0),
        vec![Pin::new("1", Point::new(0, 0))],
    );
    sheet.draw_wire(Point::new(8, 0), Point::new(16, 0), WireKind::Wire);
    sheet.draw_wire(Point::new(24, 0), Point::new(32, 0), WireKind::Wire);
    let before = sheet.document().clone();
    let internal = before.wires()[0].clone();
    let boundary = before.wires()[1].clone();
    sheet.select(a, false);
    sheet.select(b, true);
    sheet.enter_macro();
    assert_eq!(sheet.document().wires(), &[internal]);
    sheet.set_value(b, "2u");
    sheet.select(a, false);
    sheet.delete_selection();
    sheet.leave_macro();
    assert!(sheet.document().parts().iter().all(|part| part.id != a));
    assert_eq!(
        sheet
            .document()
            .parts()
            .iter()
            .find(|part| part.id == outside),
        before.parts().iter().find(|part| part.id == outside)
    );
    assert_eq!(sheet.document().wires()[1], boundary);
    assert!(
        sheet
            .document()
            .selection
            .iter()
            .all(|id| sheet.document().element_ids().contains(id))
    );
}

#[test]
fn leaving_when_not_inside_one_does_nothing() {
    let mut sheet = sheet_with(&["R"]);
    assert!(!sheet.leave_macro());
    assert_eq!(sheet.document().parts().len(), 1);
}

#[test]
fn hiding_takes_a_part_out_of_the_circuit_and_puts_it_back() {
    let mut sheet = sheet_with(&["R"]);
    sheet.select_all();

    sheet.hide_or_reconnect_selection();
    assert!(sheet.document().parts()[0].hidden);

    sheet.hide_or_reconnect_selection();
    assert!(!sheet.document().parts()[0].hidden);
}

#[test]
fn a_locked_part_is_not_moved_turned_flipped_or_deleted() {
    let mut sheet = sheet_with(&["R"]);
    sheet.select_all();
    sheet.set_selection_locked(true);
    let before = sheet.document().parts()[0].clone();

    sheet.move_selection(5, 5);
    sheet.rotate_selection(true);
    sheet.mirror_selection();
    sheet.hide_or_reconnect_selection();
    sheet.delete_selection();

    assert_eq!(sheet.document().parts().len(), 1);
    assert_eq!(sheet.document().parts()[0].at, before.at);
    assert_eq!(sheet.document().parts()[0].rotation, before.rotation);
    assert!(!sheet.document().parts()[0].mirrored);
    assert!(!sheet.document().parts()[0].hidden);
}

#[test]
fn a_locked_part_that_survives_a_delete_stays_selected() {
    let mut sheet = sheet_with(&["R", "C"]);
    sheet.select_all();
    sheet.set_selection_locked(true);

    sheet.delete_selection();
    assert_eq!(sheet.document().parts().len(), 2);
    assert!(sheet.document().has_selection());

    // Which means unlocking them is still reachable.
    sheet.set_selection_locked(false);
    sheet.delete_selection();
    assert!(sheet.document().is_empty());
}

#[test]
fn unlocking_gives_a_part_back() {
    let mut sheet = sheet_with(&["R"]);
    sheet.select_all();
    sheet.set_selection_locked(true);
    sheet.set_selection_locked(false);

    sheet.move_selection(5, 5);
    assert_eq!(sheet.document().parts()[0].at, Point::new(5, 5));
}

#[test]
fn clearing_the_locks_takes_every_one_off_whatever_is_selected() {
    let mut sheet = sheet_with(&["R", "C"]);
    sheet.select_all();
    sheet.set_selection_locked(true);
    sheet.clear_selection();

    sheet.clear_locks();
    assert!(sheet.document().parts().iter().all(|part| !part.locked));
}

#[test]
fn clearing_the_locks_when_there_are_none_is_not_a_change() {
    let mut sheet = sheet_with(&["R"]);
    let behind = sheet.behind.len();

    sheet.clear_locks();
    assert_eq!(sheet.behind.len(), behind);
}

#[test]
fn renumbering_starts_each_kind_from_one_again() {
    let mut sheet = Sheet::default();
    sheet.place("R", Point::new(0, 0));
    sheet.place("R", Point::new(10, 0));
    sheet.place("C", Point::new(20, 0));

    // Taking the first one away leaves a gap, which is what the original
    // leaves too.
    sheet.select(sheet.document().parts()[0].id, false);
    sheet.delete_selection();
    let before: Vec<&str> = sheet
        .document()
        .parts()
        .iter()
        .map(|part| part.label.as_str())
        .collect();
    assert_eq!(before, ["R2", "C1"]);

    assert_eq!(sheet.renumber(), Ok(()));
    let after: Vec<&str> = sheet
        .document()
        .parts()
        .iter()
        .map(|part| part.label.as_str())
        .collect();
    assert_eq!(after, ["R1", "C1"]);
}

#[test]
fn renumbering_an_empty_sheet_is_not_a_change() {
    let mut sheet = Sheet::default();
    assert_eq!(sheet.renumber(), Ok(()));
    assert!(!sheet.can_undo());
    assert!(!sheet.document().is_modified());
}

#[test]
fn renumbering_follows_the_drawing_order() {
    let mut sheet = Sheet::default();
    sheet.place("R", Point::new(0, 0));
    sheet.place("R", Point::new(10, 0));
    let first = sheet.document().parts()[0].id;

    sheet.select(first, false);
    sheet.arrange(Arrange::ToFront);
    assert_eq!(sheet.renumber(), Ok(()));

    let labels: Vec<&str> = sheet
        .document()
        .parts()
        .iter()
        .map(|part| part.label.as_str())
        .collect();
    assert_eq!(labels, ["R1", "R2"]);
    // The one that was first is now last, and so is now R2.
    assert_eq!(sheet.document().parts()[1].id, first);
}

#[test]
fn the_three_notes_are_the_ones_the_resource_puts_down() {
    assert_eq!(NoteKind::ALL.len(), 3);
    assert_eq!(NoteKind::Text.command(), "mnText");
    assert_eq!(NoteKind::from_command("mnInput"), Some(NoteKind::Input));
    assert_eq!(NoteKind::from_command("mnWire"), None);
    assert_eq!(NoteKind::Output.default_text(), "OUT");
}

#[test]
fn writing_puts_something_down_and_selects_it() {
    let mut sheet = Sheet::default();
    let id = sheet.write(NoteKind::Text, Point::new(3, 4));

    assert_eq!(sheet.document().notes().len(), 1);
    assert_eq!(sheet.document().notes()[0].text, "Text");
    assert!(sheet.document().is_selected(id));
    assert!(!sheet.document().is_empty());
}

#[test]
fn a_note_moves_and_is_deleted_like_everything_else() {
    let mut sheet = Sheet::default();
    sheet.write(NoteKind::Input, Point::new(0, 0));
    sheet.select_all();

    sheet.move_selection(4, 5);
    assert_eq!(sheet.document().notes()[0].at, Point::new(4, 5));

    sheet.delete_selection();
    assert!(sheet.document().is_empty());
}

#[test]
fn selecting_replaces_unless_it_is_told_to_add() {
    let mut sheet = sheet_with(&["R", "C"]);
    let first = sheet.document().parts()[0].id;
    let second = sheet.document().parts()[1].id;

    sheet.select(first, false);
    assert!(sheet.document().is_selected(first));
    assert!(!sheet.document().is_selected(second));

    sheet.select(second, true);
    assert!(sheet.document().is_selected(first));
    assert!(sheet.document().is_selected(second));

    sheet.select(second, false);
    assert!(!sheet.document().is_selected(first));
}

#[test]
fn select_all_takes_the_wires_as_well() {
    let mut sheet = sheet_with(&["R"]);
    sheet.draw_wire(Point::new(0, 0), Point::new(10, 0), WireKind::Wire);
    sheet.clear_selection();

    sheet.select_all();
    assert_eq!(sheet.document().selected_parts().len(), 1);
    assert!(sheet.document().has_selection());
}

#[test]
fn deleting_takes_only_what_is_selected() {
    let mut sheet = sheet_with(&["R", "C", "L"]);
    let second = sheet.document().parts()[1].id;
    sheet.select(second, false);
    sheet.delete_selection();

    let kinds: Vec<&str> = sheet
        .document()
        .parts()
        .iter()
        .map(|part| part.kind.as_str())
        .collect();
    assert_eq!(kinds, ["R", "L"]);
    assert!(!sheet.document().has_selection());
}

#[test]
fn deleting_nothing_changes_nothing() {
    let mut sheet = sheet_with(&["R"]);
    let before = sheet.document().clone();

    sheet.delete_selection();
    assert_eq!(sheet.document(), &before);
}

#[test]
fn cutting_fills_the_clipboard_and_empties_the_sheet() {
    let mut sheet = sheet_with(&["R"]);
    sheet.select_all();
    sheet.cut_selection();

    assert!(sheet.document().is_empty());
    assert!(sheet.clipboard_has_content());
}

#[test]
fn pasting_puts_a_copy_beside_the_original_and_selects_it() {
    let mut sheet = sheet_with(&["R"]);
    sheet.select_all();
    sheet.copy_selection();
    sheet.paste(Point::new(5, 5));

    assert_eq!(sheet.document().parts().len(), 2);
    assert_eq!(sheet.document().selected_parts().len(), 1);
    assert_eq!(sheet.document().parts()[1].at, Point::new(5, 5));
    assert_eq!(sheet.document().parts()[1].label, "R2");
}

#[test]
fn pasting_an_empty_clipboard_does_nothing() {
    let mut sheet = sheet_with(&["R"]);
    let before = sheet.document().clone();

    sheet.paste(Point::new(5, 5));
    assert_eq!(sheet.document(), &before);
}

#[test]
fn rotating_turns_a_quarter_at_a_time_and_comes_back_round() {
    let mut sheet = sheet_with(&["R"]);
    sheet.select_all();

    for expected in [
        Rotation::Quarter,
        Rotation::Half,
        Rotation::ThreeQuarters,
        Rotation::None,
    ] {
        sheet.rotate_selection(true);
        assert_eq!(sheet.document().parts()[0].rotation, expected);
    }

    sheet.rotate_selection(false);
    assert_eq!(
        sheet.document().parts()[0].rotation,
        Rotation::ThreeQuarters
    );
}

#[test]
fn the_four_turns_are_the_degrees_a_drawing_needs() {
    let degrees: Vec<u16> = Rotation::ALL.iter().map(|turn| turn.degrees()).collect();
    assert_eq!(degrees, [0, 90, 180, 270]);
}

#[test]
fn mirroring_flips_and_flips_back() {
    let mut sheet = sheet_with(&["R"]);
    sheet.select_all();

    sheet.mirror_selection();
    assert!(sheet.document().parts()[0].mirrored);

    sheet.mirror_selection();
    assert!(!sheet.document().parts()[0].mirrored);
}

#[test]
fn moving_takes_the_selection_and_leaves_the_rest() {
    let mut sheet = sheet_with(&["R", "C"]);
    let first = sheet.document().parts()[0].id;
    sheet.select(first, false);
    sheet.move_selection(3, -2);

    assert_eq!(sheet.document().parts()[0].at, Point::new(3, -2));
    assert_eq!(sheet.document().parts()[1].at, Point::new(10, 10));
}

#[test]
fn moving_nowhere_is_not_a_change() {
    let mut sheet = sheet_with(&["R"]);
    sheet.select_all();
    let before = sheet.document().clone();

    sheet.move_selection(0, 0);
    assert_eq!(sheet.document(), &before);
}

#[test]
fn bringing_to_front_draws_it_last() {
    let mut sheet = sheet_with(&["R", "C", "L"]);
    let first = sheet.document().parts()[0].id;
    sheet.select(first, false);
    sheet.arrange(Arrange::ToFront);

    let kinds: Vec<&str> = sheet
        .document()
        .parts()
        .iter()
        .map(|part| part.kind.as_str())
        .collect();
    assert_eq!(kinds, ["C", "L", "R"]);
}

#[test]
fn sending_to_back_draws_it_first() {
    let mut sheet = sheet_with(&["R", "C", "L"]);
    let last = sheet.document().parts()[2].id;
    sheet.select(last, false);
    sheet.arrange(Arrange::ToBack);

    let kinds: Vec<&str> = sheet
        .document()
        .parts()
        .iter()
        .map(|part| part.kind.as_str())
        .collect();
    assert_eq!(kinds, ["L", "R", "C"]);
}

#[test]
fn a_click_lands_on_what_is_on_top() {
    let mut sheet = Sheet::default();
    sheet.place("R", Point::new(2, 2));
    let on_top = sheet.place("C", Point::new(2, 2));

    assert_eq!(sheet.at(Point::new(2, 2)), Some(on_top));
    assert_eq!(sheet.at(Point::new(9, 9)), None);
}

#[test]
fn undo_goes_back_and_redo_goes_forward_again() {
    let mut sheet = Sheet::default();
    sheet.place("R", Point::new(0, 0));
    assert!(sheet.can_undo());

    sheet.undo();
    assert!(sheet.document().is_empty());
    assert!(sheet.can_redo());

    sheet.redo();
    assert_eq!(sheet.document().parts().len(), 1);
    assert!(!sheet.can_redo());
}

#[test]
fn changing_something_after_going_back_gives_up_what_was_ahead() {
    let mut sheet = Sheet::default();
    sheet.place("R", Point::new(0, 0));
    sheet.place("C", Point::new(10, 0));
    sheet.undo();
    assert!(sheet.can_redo());

    sheet.place("L", Point::new(20, 0));
    assert!(!sheet.can_redo());

    let kinds: Vec<&str> = sheet
        .document()
        .parts()
        .iter()
        .map(|part| part.kind.as_str())
        .collect();
    assert_eq!(kinds, ["R", "L"]);
}

#[test]
fn undo_on_a_new_sheet_does_nothing() {
    let mut sheet = Sheet::default();
    sheet.undo();
    sheet.redo();
    assert!(sheet.document().is_empty());
}

#[test]
fn the_history_does_not_grow_without_limit() {
    let mut sheet = Sheet::default();
    for step in 0..(HISTORY_DEPTH + 20) {
        sheet.place("R", Point::new(i32::try_from(step).unwrap_or(0), 0));
    }

    assert_eq!(sheet.behind.len(), HISTORY_DEPTH);
    assert!(sheet.can_undo());
}

#[test]
fn saving_says_the_sheet_is_no_longer_modified() {
    let mut sheet = sheet_with(&["R"]);
    assert!(sheet.document().is_modified());

    sheet.mark_saved();
    assert!(!sheet.document().is_modified());

    sheet.place("C", Point::new(9, 9));
    assert!(sheet.document().is_modified());
}

#[test]
fn starting_again_leaves_nothing_behind() {
    let mut sheet = sheet_with(&["R", "C"]);
    sheet.select_all();
    sheet.copy_selection();

    sheet.clear();
    assert_eq!(sheet.document(), &Document::default());
    assert!(!sheet.can_undo());
    assert!(!sheet.clipboard_has_content());
}

#[test]
fn a_position_cannot_be_moved_off_the_end_of_the_range() {
    let edge = Point::new(i32::MAX, i32::MIN);
    assert_eq!(edge.moved(1, -1), Point::new(i32::MAX, i32::MIN));
}
