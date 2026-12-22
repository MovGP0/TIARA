use super::*;
use crate::global_parameters::{CONFIGURATION_BEGIN, CONFIGURATION_END, parameter_display_lines};
use crate::schematic_document::Document;

fn rows() -> Vec<GlobalParameterRow> {
    vec![
        GlobalParameterRow::new("Supply", "12", true),
        GlobalParameterRow::new("Bias", "Supply/2", false),
    ]
}

fn object(name: &str, factor: i16) -> RuntimeParameterObject {
    RuntimeParameterObject {
        name: name.into(),
        factor,
    }
}

fn place(sheet: &mut Sheet) -> Id {
    sheet
        .edit_global_parameters(
            &rows(),
            Vec::new(),
            ParameterTextAction::Place {
                at: Point::new(4, 8),
            },
            &[],
        )
        .unwrap()
        .placed
        .unwrap()
}

fn accept(attached: Option<Id>) -> ParameterTextAction {
    ParameterTextAction::Accept {
        attached,
        minimum_aggregate_mode: false,
    }
}

#[test]
fn placement_is_an_actual_typed_note_with_atomic_history_and_no_runtime_transfer() {
    let mut sheet = Sheet::default();
    let selected = sheet.place("R", Point::new(0, 0));
    sheet.select(selected, false);
    sheet.set_global_parameters(GlobalParameters {
        rows: Vec::new(),
        objects: vec![object("Original", 2)],
    });
    sheet.mark_saved();
    let before = sheet.document().clone();
    let change = sheet
        .edit_global_parameters(
            &rows(),
            vec![object("Working", 7)],
            ParameterTextAction::Place {
                at: Point::new(4, 8),
            },
            &[],
        )
        .unwrap();
    assert!(change.changed);
    assert!(change.runtime.is_none());
    let note = sheet.document().notes().first().unwrap();
    assert_eq!(Some(note.id), change.placed);
    assert_eq!(note.at, Point::new(4, 8));
    assert!(note.is_parameter_text());
    assert_eq!(
        note.text,
        format!("Supply=12\n{CONFIGURATION_BEGIN}\nBias\n{CONFIGURATION_END}")
    );
    assert!(sheet.document().is_selected(selected));
    assert_eq!(
        sheet.document().global_parameters().objects,
        vec![object("Original", 2)]
    );
    let after = sheet.document().clone();
    sheet.undo();
    assert!(sheet.document().same_contents(&before));
    assert!(!sheet.is_modified());
    sheet.redo();
    assert!(sheet.document().same_contents(&after));
    assert!(sheet.is_modified());
}

#[test]
fn accept_replaces_attached_lines_and_preserves_other_configurations_and_ordinary_text() {
    let mut sheet = Sheet::default();
    let attached = place(&mut sheet);
    let other = place(&mut sheet);
    let ordinary = sheet.write(NoteKind::Text, Point::new(1, 1));
    let custom = format!("old text\n{CONFIGURATION_BEGIN}\nSupply=24\nBias\n{CONFIGURATION_END}");
    sheet
        .document
        .notes
        .iter_mut()
        .find(|note| note.id == other)
        .unwrap()
        .text
        .clone_from(&custom);
    sheet
        .document
        .notes
        .iter_mut()
        .find(|note| note.id == ordinary)
        .unwrap()
        .text
        .clone_from(&custom);
    sheet.mark_saved();
    let before = sheet.document().clone();
    let new_rows = vec![
        GlobalParameterRow::new("Supply", "18", false),
        GlobalParameterRow::new("Bias", "9", true),
        GlobalParameterRow::new("Load", "100", true),
    ];
    let objects = vec![object("First", 2), object("Second", 3)];
    let change = sheet
        .edit_global_parameters(&new_rows, objects.clone(), accept(Some(attached)), &[])
        .unwrap();
    let runtime = change.runtime.unwrap();
    assert_eq!(runtime.objects, objects);
    assert_eq!(runtime.current, Some(object("First", 2)));
    assert!((runtime.derived_aggregate - 6.0).abs() < f64::EPSILON);
    assert_eq!(sheet.document().global_parameters().objects, objects);
    let text = |id| {
        &sheet
            .document()
            .notes()
            .iter()
            .find(|note| note.id == id)
            .unwrap()
            .text
    };
    assert_eq!(
        text(attached),
        &format!("Bias=9\nLoad=100\n{CONFIGURATION_BEGIN}\nSupply\n{CONFIGURATION_END}")
    );
    assert_eq!(
        text(other),
        &format!("Load=100\n{CONFIGURATION_BEGIN}\nSupply=24\nBias\n{CONFIGURATION_END}")
    );
    assert_eq!(text(ordinary), &custom);
    sheet.undo();
    assert!(sheet.document().same_contents(&before));
    assert!(!sheet.is_modified());
    sheet.redo();
    assert_eq!(sheet.document().global_parameters().rows, new_rows);
}

#[test]
fn unchanged_accept_derives_runtime_without_adding_history() {
    let mut sheet = Sheet::default();
    let id = place(&mut sheet);
    let objects = vec![object("First", 4), object("Second", 2)];
    sheet
        .edit_global_parameters(&rows(), objects.clone(), accept(Some(id)), &[])
        .unwrap();
    let before = sheet.document().clone();
    let history = sheet.behind.len();
    let result = sheet
        .edit_global_parameters(
            &rows(),
            objects,
            ParameterTextAction::Accept {
                attached: Some(id),
                minimum_aggregate_mode: true,
            },
            &[],
        )
        .unwrap();
    assert!(!result.changed);
    assert!(sheet.document().same_contents(&before));
    assert_eq!(sheet.behind.len(), history);
    assert!((result.runtime.unwrap().derived_aggregate - 2.0).abs() < f64::EPSILON);
}

#[test]
fn invalid_rows_and_attachments_leave_all_document_state_unchanged() {
    let mut sheet = Sheet::default();
    let ordinary = sheet.write(NoteKind::Text, Point::new(0, 0));
    let before = sheet.document().clone();
    let history = sheet.behind.len();
    for bad_rows in [
        vec![GlobalParameterRow::new("TEMP", "1", true)],
        vec![GlobalParameterRow::new("", "1", true)],
        vec![GlobalParameterRow::new("Name", "", true)],
        vec![GlobalParameterRow::new("9bad", "1", true)],
        vec![
            GlobalParameterRow::new("A", "1", true),
            GlobalParameterRow::new("a", "2", true),
        ],
    ] {
        assert!(matches!(
            sheet.edit_global_parameters(&bad_rows, Vec::new(), accept(None), &[]),
            Err(ParameterTextError::Validation(_))
        ));
    }
    assert!(matches!(
        sheet.edit_global_parameters(&rows(), Vec::new(), accept(None), &["Supply".into()]),
        Err(ParameterTextError::Validation(_))
    ));
    for id in [ordinary, Id(u32::MAX)] {
        assert_eq!(
            sheet.edit_global_parameters(&rows(), Vec::new(), accept(Some(id)), &[]),
            Err(ParameterTextError::InvalidAttachment)
        );
    }
    assert!(sheet.document().same_contents(&before));
    assert_eq!(sheet.document.next_id, before.next_id);
    assert_eq!(sheet.behind.len(), history);
}

#[test]
fn identity_overflow_does_not_publish_refreshed_text_or_definitions() {
    let mut sheet = Sheet::default();
    place(&mut sheet);
    sheet.document.next_id = u32::MAX;
    let before = sheet.document().clone();
    let history = sheet.behind.len();
    assert_eq!(
        sheet.edit_global_parameters(&[], Vec::new(), accept(Some(Id(u32::MAX))), &[]),
        Err(ParameterTextError::InvalidAttachment)
    );
    assert_eq!(
        sheet.edit_global_parameters(
            &[GlobalParameterRow::new("New", "1", true)],
            Vec::new(),
            ParameterTextAction::Place {
                at: Point::new(1, 2)
            },
            &[]
        ),
        Err(ParameterTextError::IdentityOverflow)
    );
    assert!(sheet.document().same_contents(&before));
    assert_eq!(sheet.document.next_id, u32::MAX);
    assert_eq!(sheet.behind.len(), history);
}

#[test]
fn empty_placement_refreshes_existing_notes_without_inserting_another() {
    let mut sheet = Sheet::default();
    place(&mut sheet);
    let result = sheet
        .edit_global_parameters(
            &[],
            Vec::new(),
            ParameterTextAction::Place {
                at: Point::new(1, 2),
            },
            &[],
        )
        .unwrap();
    assert!(result.changed);
    assert!(result.placed.is_none());
    assert_eq!(sheet.document().notes().len(), 1);
    assert_eq!(
        sheet.document().notes()[0].text,
        format!("{CONFIGURATION_BEGIN}\nBias\n{CONFIGURATION_END}")
    );
}

#[test]
fn old_notes_keep_their_serialized_shape_and_typed_notes_round_trip() {
    let old = r#"{"id":1,"kind":"Text","at":{"x":2,"y":3},"text":"hello"}"#;
    let note: Note = serde_json::from_str(old).unwrap();
    assert!(!note.is_parameter_text());
    assert_eq!(
        serde_json::to_value(note).unwrap(),
        serde_json::from_str::<serde_json::Value>(old).unwrap()
    );
    let mut sheet = Sheet::default();
    place(&mut sheet);
    let value = serde_json::to_value(sheet.document()).unwrap();
    assert_eq!(value["notes"][0]["purpose"], "GlobalParameters");
    let restored: Document = serde_json::from_value(value).unwrap();
    assert!(restored.same_contents(sheet.document()));
}

#[test]
fn display_lines_hide_only_complete_exact_configuration_blocks() {
    assert_eq!(
        parameter_display_lines(&format!(
            "Supply=12\r\n{CONFIGURATION_BEGIN}\r\nBias\r\n{CONFIGURATION_END}\r\nLoad=3\r\n"
        )),
        vec!["Supply=12", "Load=3"]
    );
    assert!(
        parameter_display_lines(&format!("{CONFIGURATION_BEGIN}\nBias\n{CONFIGURATION_END}"))
            .is_empty()
    );
    let incomplete = format!("Supply=12\n{CONFIGURATION_BEGIN}\nBias");
    assert_eq!(
        parameter_display_lines(&incomplete),
        vec!["Supply=12", CONFIGURATION_BEGIN, "Bias"]
    );
    assert!(parameter_display_lines("").is_empty());
}

#[test]
fn annotation_marker_survives_move_delete_and_undo() {
    let mut sheet = Sheet::default();
    let id = place(&mut sheet);
    sheet.select(id, false);
    sheet.move_selection(2, 3);
    assert_eq!(sheet.document().notes()[0].at, Point::new(6, 11));
    assert!(sheet.document().notes().iter().all(Note::is_parameter_text));
    sheet.delete_selection();
    assert!(sheet.document().notes().is_empty());
    sheet.undo();
    assert_eq!(sheet.document().notes().len(), 1);
    assert!(sheet.document().notes().iter().all(Note::is_parameter_text));
}

#[test]
fn selected_scope_merges_typed_text_and_keeps_unselected_text() {
    let mut sheet = Sheet::default();
    let part = sheet.place("R", Point::new(0, 0));
    let selected = place(&mut sheet);
    let outside = place(&mut sheet);
    sheet.select(part, false);
    sheet.select(selected, true);
    assert!(sheet.enter_macro());
    assert_eq!(sheet.document().notes().len(), 1);
    sheet
        .edit_global_parameters(
            &[GlobalParameterRow::new("Supply", "24", true)],
            Vec::new(),
            accept(Some(selected)),
            &[],
        )
        .unwrap();
    let projected = sheet.project_document();
    assert_eq!(projected.notes().len(), 2);
    assert_eq!(
        projected
            .notes()
            .iter()
            .find(|note| note.id == selected)
            .unwrap()
            .text,
        "Supply=24"
    );
    assert!(
        projected
            .notes()
            .iter()
            .find(|note| note.id == outside)
            .unwrap()
            .text
            .contains("Supply=12")
    );
    assert!(sheet.leave_macro());
    assert!(sheet.document().same_contents(&projected));
    assert!(sheet.document().notes().iter().all(Note::is_parameter_text));
}
