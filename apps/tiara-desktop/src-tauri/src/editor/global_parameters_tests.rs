use super::*;
use crate::editor::Edit;
use tiara_circuit::global_parameters::{CONFIGURATION_BEGIN, CONFIGURATION_END, GlobalParameters};

fn draft(name: &str, value: &str) -> Vec<ParameterDraftRow> {
    vec![ParameterDraftRow {
        id: "row-0".into(),
        name: name.into(),
        value: value.into(),
        visible: true,
    }]
}

#[test]
fn empty_grid_seeds_one_row_and_cancel_changes_nothing() {
    let mut editor = Editor::default();
    let before = editor.sheet.document().clone();
    let info = editor.open_global_parameters();
    assert_eq!(info.rows.len(), 1);
    assert!(info.rows[0].name.is_empty());
    assert!(info.rows[0].visible);
    assert!(info.can_apply);
    let reply = editor
        .change_global_parameters(&info.session, GlobalParameterAction::Cancel)
        .unwrap();
    assert!(reply.closed);
    assert!(reply.document.is_none());
    assert!(editor.sheet.document().same_contents(&before));
    assert!(!editor.sheet.can_undo());
    assert!(
        editor
            .change_global_parameters(
                &info.session,
                GlobalParameterAction::Accept {
                    rows: draft("A", "2")
                }
            )
            .is_err()
    );
}

#[test]
fn check_evaluates_forward_references_without_changing_document_or_history() {
    let mut editor = Editor::default();
    let info = editor.open_global_parameters();
    let mut rows = draft("Bias", "Supply/2");
    rows.push(ParameterDraftRow {
        id: "new-1".into(),
        name: "Supply".into(),
        value: "12".into(),
        visible: false,
    });
    let reply = editor
        .change_global_parameters(&info.session, GlobalParameterAction::Check { rows })
        .unwrap();
    assert!(!reply.closed);
    assert_eq!(reply.results[0].name, "Bias");
    assert_eq!(reply.results[0].value, "6");
    assert_eq!(reply.results[1].value, "12");
    assert!(editor.sheet.document().global_parameters().is_empty());
    assert!(!editor.sheet.can_undo());
    assert!(editor.global_parameters.is_some());
}

#[test]
fn validation_and_expression_failures_keep_the_session_and_sheet() {
    let mut editor = Editor::default();
    let info = editor.open_global_parameters();
    for rows in [draft("TEMP", "2"), draft("A", ""), draft("9bad", "2")] {
        assert!(
            editor
                .change_global_parameters(&info.session, GlobalParameterAction::Accept { rows })
                .is_err()
        );
    }
    assert!(
        editor
            .change_global_parameters(
                &info.session,
                GlobalParameterAction::Check {
                    rows: draft("A", "unknown+1")
                }
            )
            .is_err()
    );
    assert!(
        editor
            .change_global_parameters(
                &info.session,
                GlobalParameterAction::Check {
                    rows: draft("A", "A+1")
                }
            )
            .is_err()
    );
    assert!(editor.global_parameters.is_some());
    assert!(editor.sheet.document().global_parameters().is_empty());
    assert!(!editor.sheet.can_undo());
}

#[test]
fn accept_persists_definitions_and_consumes_the_session_once() {
    let mut editor = Editor::default();
    let info = editor.open_global_parameters();
    let reply = editor
        .change_global_parameters(
            &info.session,
            GlobalParameterAction::Accept {
                rows: draft("Supply", "12"),
            },
        )
        .unwrap();
    assert!(reply.closed && reply.changed);
    assert!(reply.document.is_some());
    assert!(editor.sheet.document().notes().is_empty());
    assert_eq!(
        editor.sheet.document().global_parameters().rows[0].value,
        "12"
    );
    assert!(
        editor
            .change_global_parameters(
                &info.session,
                GlobalParameterAction::Accept {
                    rows: draft("Supply", "24")
                }
            )
            .is_err()
    );
    editor.sheet.undo();
    assert!(editor.sheet.document().global_parameters().is_empty());
    assert!(!editor.sheet.is_modified());
    editor.sheet.redo();
    assert_eq!(
        editor.sheet.document().global_parameters().rows[0].value,
        "12"
    );
}

#[test]
fn global_menu_reopening_does_not_attach_to_selected_parameter_text() {
    let mut editor = Editor::default();
    let info = editor.open_global_parameters();
    let mut rows = draft("Supply", "12");
    rows[0].visible = false;
    editor
        .change_global_parameters(
            &info.session,
            GlobalParameterAction::Place {
                rows,
                at: Point::new(4, 9),
            },
        )
        .unwrap();
    let note = &editor.sheet.document().notes()[0];
    assert!(note.is_parameter_text());
    assert_eq!(note.at, Point::new(4, 9));
    let id = note.id;
    editor.sheet.select(id, false);
    let info = editor.open_global_parameters();
    assert!(info.rows[0].visible);
    let reply = editor
        .change_global_parameters(
            &info.session,
            GlobalParameterAction::Accept {
                rows: draft("Supply", "24"),
            },
        )
        .unwrap();
    assert!(reply.changed);
    assert_eq!(
        editor.sheet.document().notes()[0].text,
        format!("{CONFIGURATION_BEGIN}\nSupply\n{CONFIGURATION_END}")
    );
    editor.sheet.undo();
    assert!(
        editor.sheet.document().notes()[0]
            .text
            .contains(CONFIGURATION_BEGIN)
    );
    assert_eq!(
        editor.sheet.document().global_parameters().rows[0].value,
        "12"
    );
}

#[test]
fn global_menu_accept_preserves_selected_configuration_overrides_and_other_notes() {
    use tiara_circuit::schematic_document::{Document, NoteKind, Sheet};
    let mut sheet = Sheet::default();
    let parameters = [
        GlobalParameterRow::new("Supply", "12", true),
        GlobalParameterRow::new("Bias", "6", false),
    ];
    for at in [Point::new(4, 9), Point::new(8, 9)] {
        sheet
            .edit_global_parameters(
                &parameters,
                Vec::new(),
                ParameterTextAction::Place { at },
                &[],
            )
            .unwrap();
    }
    sheet.write(NoteKind::Text, Point::new(12, 9));
    let selected_configuration =
        format!("old assignment\n{CONFIGURATION_BEGIN}\nSupply=48\nBias\n{CONFIGURATION_END}");
    let other_configuration =
        format!("old assignment\n{CONFIGURATION_BEGIN}\nBias=3\n{CONFIGURATION_END}");
    let mut stored = serde_json::to_value(sheet.document()).unwrap();
    stored["notes"][0]["text"] = selected_configuration.clone().into();
    stored["notes"][1]["text"] = other_configuration.into();
    stored["notes"][2]["text"] = selected_configuration.clone().into();
    let restored: Document = serde_json::from_value(stored).unwrap();
    let selected = restored.notes()[0].id;
    let mut editor = Editor {
        sheet: Sheet::holding(restored),
        ..Editor::default()
    };
    editor.sheet.select(selected, false);
    let before = editor.sheet.document().clone();
    let info = editor.open_global_parameters();
    let mut rows = draft("Supply", "24");
    rows.extend([
        ParameterDraftRow {
            id: "row-1".into(),
            name: "Bias".into(),
            value: "9".into(),
            visible: true,
        },
        ParameterDraftRow {
            id: "new-1".into(),
            name: "Load".into(),
            value: "100".into(),
            visible: true,
        },
    ]);
    editor
        .change_global_parameters(&info.session, GlobalParameterAction::Accept { rows })
        .unwrap();
    assert_eq!(
        editor.sheet.document().notes()[0].text,
        format!("Load=100\n{CONFIGURATION_BEGIN}\nSupply=48\nBias\n{CONFIGURATION_END}")
    );
    assert_eq!(
        editor.sheet.document().notes()[1].text,
        format!("Supply=24\nLoad=100\n{CONFIGURATION_BEGIN}\nBias=3\n{CONFIGURATION_END}")
    );
    assert_eq!(
        editor.sheet.document().notes()[2].text,
        selected_configuration
    );
    assert!(editor.sheet.document().is_selected(selected));
    assert_eq!(
        editor.sheet.document().global_parameters().rows[0].value,
        "24"
    );
    let after = editor.sheet.document().clone();
    editor.sheet.undo();
    assert!(editor.sheet.document().same_contents(&before));
    assert!(!editor.sheet.is_modified());
    editor.sheet.redo();
    assert!(editor.sheet.document().same_contents(&after));
}

#[test]
fn stale_circuit_scope_and_replaced_session_refuse_changes() {
    let mut editor = Editor::default();
    let old = editor.open_global_parameters();
    let current = editor.open_global_parameters();
    assert!(
        editor
            .change_global_parameters(&old.session, GlobalParameterAction::Cancel)
            .is_err()
    );
    assert_eq!(
        editor.global_parameters.as_ref().unwrap().token,
        current.session
    );
    let id = editor.sheet.place("R", Point::new(0, 0));
    assert!(
        editor
            .change_global_parameters(
                &current.session,
                GlobalParameterAction::Accept {
                    rows: draft("A", "2")
                }
            )
            .is_err()
    );
    let info = editor.open_global_parameters();
    editor.sheet.select(id, false);
    editor.enter_macro_scope().unwrap();
    assert!(
        editor
            .change_global_parameters(
                &info.session,
                GlobalParameterAction::Check {
                    rows: draft("A", "2")
                }
            )
            .is_err()
    );
    assert!(editor.sheet.document().global_parameters().is_empty());
    editor
        .change_global_parameters(&info.session, GlobalParameterAction::Cancel)
        .unwrap();
}

#[test]
fn locked_names_and_duplicate_row_identities_are_rejected_at_the_backend() {
    let mut editor = Editor::default();
    let objects = vec![RuntimeParameterObject {
        name: "Supply".into(),
        factor: 3,
    }];
    editor.sheet.set_global_parameters(GlobalParameters {
        rows: vec![GlobalParameterRow::new("supply", "12", true)],
        objects: objects.clone(),
    });
    let info = editor.open_global_parameters();
    assert_eq!(info.locked_names, ["Supply"]);
    assert!(
        editor
            .change_global_parameters(
                &info.session,
                GlobalParameterAction::Accept {
                    rows: draft("Other", "2")
                }
            )
            .unwrap_err()
            .contains("name cannot")
    );
    let mut rows = draft("supply", "12");
    rows.push(ParameterDraftRow {
        id: "row-0".into(),
        name: "Other".into(),
        value: "2".into(),
        visible: true,
    });
    assert!(
        editor
            .change_global_parameters(&info.session, GlobalParameterAction::Accept { rows })
            .unwrap_err()
            .contains("identities")
    );
    editor
        .change_global_parameters(
            &info.session,
            GlobalParameterAction::Accept {
                rows: draft("supply", "24"),
            },
        )
        .unwrap();
    assert_eq!(editor.sheet.document().global_parameters().objects, objects);
}

#[test]
fn native_check_is_available_but_apply_does_not_change_native_content() {
    let mut editor = Editor {
        native_file: true,
        ..Editor::default()
    };
    let before = editor.sheet.document().clone();
    let info = editor.open_global_parameters();
    assert!(!info.can_apply);
    assert!(
        editor
            .change_global_parameters(
                &info.session,
                GlobalParameterAction::Check {
                    rows: draft("A", "2")
                }
            )
            .is_ok()
    );
    assert!(
        editor
            .change_global_parameters(
                &info.session,
                GlobalParameterAction::Accept {
                    rows: draft("A", "2")
                }
            )
            .unwrap_err()
            .contains("global parameter edits")
    );
    assert!(editor.sheet.document().same_contents(&before));
    assert!(!editor.sheet.can_undo());
}

#[test]
fn native_global_parameter_editor_preserves_the_loaded_divider_assignments() -> Result<(), String> {
    let path = std::path::Path::new(env!("TIARA_TEST_FIXTURES")).join("notes/parameters.tsc");
    let mut editor = Editor::default();
    editor.open(&path)?;
    let initial = editor.open_global_parameters();
    assert!(initial.can_apply);
    assert!(initial.can_place);
    assert_eq!(initial.rows.len(), 12);
    assert_eq!(initial.rows[9].name, "Output");
    assert_eq!(initial.rows[9].value, "Supply*Parallel/(Series+Parallel)");
    let checked = editor.change_global_parameters(
        &initial.session,
        GlobalParameterAction::Check {
            rows: initial.rows.clone(),
        },
    )?;
    assert!(!checked.closed && !checked.changed);
    assert_eq!(checked.results.len(), 12);
    let output: f64 = checked.results[9]
        .value
        .parse()
        .map_err(|error: std::num::ParseFloatError| error.to_string())?;
    // The 4k load in parallel with 4k gives 2k, in series with 3k.
    let expected = 12. * 2. / (3. + 2.);
    assert!((output - expected).abs() < 1e-8);
    let mut rows = initial.rows;
    rows[9].value = "Supply/2".into();
    let reply = editor
        .change_global_parameters(&initial.session, GlobalParameterAction::Accept { rows })?;
    assert!(reply.closed && reply.changed);
    assert!(editor.snapshot().modified);
    assert!(!editor.edit(Edit::Undo {})?.modified);
    assert_eq!(
        editor.sheet.document().global_parameters().rows[9].value,
        "Supply*Parallel/(Series+Parallel)"
    );
    assert!(editor.edit(Edit::Redo {})?.modified);

    let destination = super::super::editor_tests::test_file("native-global-parameters.tsc")
        .map_err(|error| error.to_string())?;
    let saved = editor.save(&destination);
    let mut reopened = Editor::default();
    let reopened_result = reopened.open(&destination);
    std::fs::remove_file(destination).map_err(|error| error.to_string())?;
    assert!(!saved?.modified);
    assert!(!reopened_result?.modified);
    let reopened = reopened.open_global_parameters();
    assert_eq!(reopened.rows.len(), 12);
    assert_eq!(reopened.rows[9].value, "Supply/2");
    assert_eq!(reopened.rows[10].name, "ErrorV");
    Ok(())
}

#[test]
fn unrelated_results_and_unchanged_accept_do_not_gain_history() {
    let mut editor = Editor::default();
    editor
        .edit(Edit::Place {
            kind: "R".into(),
            at: Point::new(0, 0),
        })
        .unwrap();
    editor.sheet.set_global_parameters(GlobalParameters {
        rows: vec![GlobalParameterRow::new("A", "2", true)],
        objects: Vec::new(),
    });
    editor.sheet.mark_saved();
    editor.last_request = Some(crate::editor::AnalysisRequest::OperatingPoint);
    editor
        .result_pages
        .publish(crate::editor::AnalysisRun {
            curve_groups: Vec::new(),
            output_groups: Vec::new(),
            processing: crate::editor::post_processor::Page::default(),
            sample_revision: None,
            speaker_audio: None,
            archive: None,
            fourier_series: None,
            phasor_diagram: None,
            noise: None,
            nodal: crate::editor::analysis::NodalSamples::default(),
            id: "parameter-test-result".into(),
            curve_width: 0,
            title: "Existing result".into(),
            engine: "Test",
            summary: "Existing result".into(),
            domain: "time",
            table: crate::editor::analysis::RunTable {
                columns: vec!["time".into(), "V(out)".into()],
                rows: vec![vec![0.0, 1.0], vec![1.0, 2.0]],
            },
            plots: None,
        })
        .unwrap();
    let status = serde_json::to_value(editor.analysis_status()).unwrap();
    let before = editor.sheet.document().clone();
    let info = editor.open_global_parameters();
    let reply = editor
        .change_global_parameters(
            &info.session,
            GlobalParameterAction::Accept {
                rows: draft("A", "2"),
            },
        )
        .unwrap();
    assert!(!reply.changed);
    assert!(editor.sheet.document().same_contents(&before));
    assert!(!editor.sheet.is_modified());
    assert_eq!(
        serde_json::to_value(editor.analysis_status()).unwrap(),
        status
    );
}

#[test]
fn a_different_active_tab_cannot_receive_the_pending_changes() {
    let mut workspace = Workspace::default();
    let first = workspace.snapshot().document_id;
    let info = workspace.active_mut().open_global_parameters();
    workspace.new_document(false);
    assert!(
        workspace
            .change_global_parameters(
                &info.session,
                GlobalParameterAction::Accept {
                    rows: draft("A", "2")
                }
            )
            .is_err()
    );
    assert!(
        workspace
            .active_mut()
            .sheet
            .document()
            .global_parameters()
            .is_empty()
    );
    workspace.activate(&first).unwrap();
    let reply = workspace
        .change_global_parameters(
            &info.session,
            GlobalParameterAction::Accept {
                rows: draft("A", "2"),
            },
        )
        .unwrap();
    let document = reply.document.unwrap();
    assert_eq!(document.document_id, first);
    assert_eq!(document.documents.len(), 2);
    assert!(document.modified);
    assert_eq!(
        workspace
            .active_mut()
            .sheet
            .document()
            .global_parameters()
            .rows[0]
            .name,
        "A"
    );
}

#[test]
fn parameter_placement_inside_a_macro_keeps_the_parent_definitions_independent() {
    let mut editor = Editor::default();
    let host = editor.sheet.place("U", Point::new(0, 0));
    editor.sheet.set_global_parameters(GlobalParameters {
        rows: vec![GlobalParameterRow::new("Parent", "24", true)],
        objects: Vec::new(),
    });
    editor
        .sheet
        .set_macro_body(host, tiara_circuit::schematic_document::Document::default());
    editor.sheet.select(host, false);
    editor.enter_macro_scope().unwrap();
    let info = editor.open_global_parameters();
    editor
        .change_global_parameters(
            &info.session,
            GlobalParameterAction::Place {
                rows: draft("Child", "3"),
                at: Point::new(2, 4),
            },
        )
        .unwrap();
    editor.leave_macro_scope().unwrap();
    assert_eq!(
        editor.sheet.document().global_parameters().rows[0].name,
        "Parent"
    );
    let body = editor.sheet.document().macro_body(host).unwrap();
    assert_eq!(body.global_parameters().rows[0].name, "Child");
    assert_eq!(body.notes()[0].text, "Child=3");
    editor.sheet.undo();
    assert!(
        editor
            .sheet
            .document()
            .macro_body(host)
            .unwrap()
            .global_parameters()
            .is_empty()
    );
    assert!(
        editor
            .sheet
            .document()
            .macro_body(host)
            .unwrap()
            .notes()
            .is_empty()
    );
}

#[test]
fn replacing_the_current_document_discards_its_parameter_session() {
    let mut editor = Editor::default();
    let info = editor.open_global_parameters();
    editor.new_document();
    assert!(
        editor
            .change_global_parameters(
                &info.session,
                GlobalParameterAction::Accept {
                    rows: draft("A", "2")
                }
            )
            .is_err()
    );
    assert!(editor.sheet.document().global_parameters().is_empty());
    assert!(!editor.sheet.can_undo());
}

fn parameter_sheet() -> Result<Editor, String> {
    let path = std::path::Path::new(env!("TIARA_TEST_FIXTURES")).join("notes/parameters.tsc");
    let mut editor = Editor::default();
    editor.open(&path)?;
    Ok(editor)
}

fn place_native(editor: &mut Editor, x: i32, index: usize) -> Result<u32, String> {
    let info = editor.open_global_parameters();
    let mut rows = info.rows;
    for (number, row) in rows.iter_mut().enumerate() {
        row.visible = number == index;
    }
    let at = Point::new(x, -6);
    let reply = editor
        .change_global_parameters(&info.session, GlobalParameterAction::Place { rows, at })?;
    let snapshot = reply.document.ok_or("Missing schematic")?;
    let note = snapshot
        .notes
        .iter()
        .find(|note| note.at == at && note.is_parameter_text())
        .ok_or("Missing annotation")?;
    let style = note.native_text.as_ref().ok_or("Missing native style")?;
    assert_eq!(style.mode, 2);
    assert_eq!(style.font_family, "Tahoma");
    assert_eq!(style.font_size, 8);
    assert_eq!(style.font_color, 0x0080_8000);
    assert_eq!(style.line_attributes, [0, 0]);
    Ok(note.id.number())
}

#[test]
fn native_annotations_keep_independent_visibility_through_edits_undo_and_save() -> Result<(), String>
{
    use tiara_circuit::global_parameters::parameter_display_lines;
    let mut editor = parameter_sheet()?;
    let supply = place_native(&mut editor, -12, 0)?;
    let output = place_native(&mut editor, 40, 9)?;
    let info = editor.open_parameter_annotation(supply)?;
    assert_eq!(info.attached, Some(supply));
    assert!(info.can_apply && !info.can_place);
    assert!(info.rows[0].visible && !info.rows[9].visible);
    let mut rows = info.rows;
    rows[0].value = "15".into();
    rows[1].visible = true;
    editor.change_global_parameters(&info.session, GlobalParameterAction::Accept { rows })?;
    let info = editor.open_global_parameters();
    assert!(info.rows.iter().all(|row| row.visible));
    let mut rows = info.rows;
    rows[9].value = "Supply/2".into();
    editor.change_global_parameters(&info.session, GlobalParameterAction::Accept { rows })?;
    editor.edit(Edit::Undo {})?;
    let before = editor.open_parameter_annotation(output)?;
    assert_ne!(before.rows[9].value, "Supply/2");
    editor.edit(Edit::Redo {})?;
    let destination = super::super::editor_tests::test_file("native-parameter-annotations.tsc")
        .map_err(|why| why.to_string())?;
    editor.save(&destination)?;
    let mut reopened = Editor::default();
    let snapshot = reopened.open(&destination);
    std::fs::remove_file(destination).map_err(|why| why.to_string())?;
    let snapshot = snapshot?;
    let notes = snapshot
        .notes
        .iter()
        .filter(|note| note.is_parameter_text())
        .collect::<Vec<_>>();
    assert_eq!(notes.len(), 2);
    let first = notes.iter().find(|note| note.at.x == -12).unwrap();
    let second = notes.iter().find(|note| note.at.x == 40).unwrap();
    let lines = parameter_display_lines(&first.text);
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0], "Supply=15");
    assert!(lines[1].starts_with("Upper="));
    assert_eq!(parameter_display_lines(&second.text), ["Output=Supply/2"]);
    let info = reopened.open_parameter_annotation(second.id.number())?;
    assert_eq!(info.rows[0].value, "15");
    assert!(!info.rows[0].visible && info.rows[9].visible);
    let unchanged = reopened.change_global_parameters(
        &info.session,
        GlobalParameterAction::Accept { rows: info.rows },
    )?;
    assert!(!unchanged.changed && !reopened.snapshot().modified);
    Ok(())
}

#[test]
fn native_annotation_refuses_invalid_anchor_stale_target_and_nested_placement() -> Result<(), String>
{
    let mut editor = parameter_sheet()?;
    let info = editor.open_global_parameters();
    assert!(
        editor
            .change_global_parameters(
                &info.session,
                GlobalParameterAction::Place {
                    rows: info.rows,
                    at: Point::new(i32::MAX, 0)
                }
            )
            .is_err()
    );
    assert!(!editor.snapshot().modified);
    let id = place_native(&mut editor, 4, 3)?;
    let attached = editor.open_parameter_annotation(id)?;
    assert!(
        editor
            .change_global_parameters(
                &attached.session,
                GlobalParameterAction::Place {
                    rows: attached.rows,
                    at: Point::new(1, 1)
                }
            )
            .is_err()
    );
    editor.edit(Edit::Undo {})?;
    assert!(editor.open_parameter_annotation(id).is_err());
    assert!(!editor.snapshot().modified);
    Ok(())
}
