use super::*;
use tiara_circuit::{schematic_file::spice_command_text, spice_netlist};

const POSITION: Point = Point { x: 7, y: 12 };

fn open(editor: &mut Editor, at: Point) -> SpiceCommandInfo {
    let owner = editor.interactive_owner();
    editor.open_spice_commands(&owner, at).unwrap()
}

fn row(command: &str, value: &str) -> CommandRow {
    CommandRow {
        command: command.into(),
        value: value.into(),
    }
}

type Checked<T> = Result<T, Box<dyn std::error::Error>>;

fn native_divider() -> Checked<Workspace> {
    let mut workspace = Workspace::default();
    let path = std::path::Path::new(env!("TIARA_TEST_FIXTURES")).join("analog/divider.tsc");
    workspace.active_mut().open(&path)?;
    Ok(workspace)
}

fn assert_attachment(editor: &Editor, text: &str) -> Checked<Id> {
    let document = editor.sheet.document();
    assert!(document.spice_commands().is_empty());
    assert_eq!(spice_command_text(document)?, Some(text));
    let note = document
        .notes()
        .iter()
        .find(|note| note.text == text)
        .ok_or("Missing command annotation")?;
    assert_eq!(note.at, POSITION);
    assert_eq!(note.literal_display_text(), text);
    Ok(note.id)
}

fn add_annotation(workspace: &mut Workspace) -> Checked<()> {
    let info = open(workspace.active_mut(), POSITION);
    assert!(info.temporary);
    assert_eq!(serde_json::to_value(&info)?["nativeAnnotation"], "add");
    let rows = vec![row(".TRAN", "1n 1u"), CommandRow::default()];
    assert!(
        workspace
            .change_spice_commands(
                &info.session,
                SpiceCommandAction::Accept { rows: rows.clone() }
            )
            .is_err()
    );
    assert!(!workspace.active().is_modified());
    assert!(!workspace.active().sheet.can_undo());
    let added = workspace
        .change_spice_commands(&info.session, SpiceCommandAction::Place { rows })?
        .ok_or("Missing annotation edit")?;
    assert!(added.modified && added.can_undo);
    assert_attachment(workspace.active(), ".TRAN 1n 1u")?;
    Ok(())
}

fn execute_temporary_transient(workspace: &mut Workspace) -> Checked<()> {
    let original = workspace.active().sheet.document().clone();
    let node =
        spice_netlist::node_at(&original, Point::new(22, 12)).ok_or("Missing divider output")?;
    let info = open(workspace.active_mut(), POSITION);
    let job = workspace.accept_spice_execution(&info.session, &[row(".TRAN", "1u 4u")])?;
    let report = serde_json::to_value(workspace.finish_spice_execution(job.execute(2)))?;
    assert_eq!(report["issues"], serde_json::json!([]));
    assert_eq!(report["published"], true);
    let editor = workspace.active();
    assert!(editor.is_modified());
    assert!(editor.sheet.document().same_contents(&original));
    let result = editor
        .analysis_status()
        .result
        .ok_or("No transient result")?;
    let output = result
        .table
        .columns
        .iter()
        .position(|name| name == &format!("V({node})"))
        .ok_or("Missing divider voltage")?;
    assert_eq!(result.table.rows.len(), 5);
    for (sample, time) in result.table.rows.iter().zip([0., 1e-6, 2e-6, 3e-6, 4e-6]) {
        assert!((sample[0] - time).abs() < 1e-12);
        assert!((sample[output] - 10. * 8. / (2. + 8.)).abs() < 1e-9);
    }
    Ok(())
}

#[test]
fn native_add_executes_before_save_and_undo_invalidates_the_editor() -> Checked<()> {
    let mut workspace = native_divider()?;
    let before = workspace.active().sheet.document().clone();
    add_annotation(&mut workspace)?;
    execute_temporary_transient(&mut workspace)?;
    let stale = open(workspace.active_mut(), POSITION);
    workspace.active_mut().sheet.undo();
    let rows = vec![row(".TRAN", "10n 1u")];
    assert!(
        workspace
            .accept_spice_execution(&stale.session, &rows)
            .is_err()
    );
    assert!(
        workspace
            .change_spice_commands(&stale.session, SpiceCommandAction::Place { rows })
            .unwrap_err()
            .contains("circuit or scope changed")
    );
    let editor = workspace.active();
    assert!(!editor.is_modified());
    assert!(!editor.sheet.can_undo() && editor.sheet.can_redo());
    assert!(editor.sheet.document().same_contents(&before));
    Ok(())
}

#[test]
fn native_attachment_updates_in_place_and_survives_save_as() -> Checked<()> {
    let folder = tempfile::tempdir()?;
    let saved = folder.path().join("added.tsc");
    let mut workspace = native_divider()?;
    add_annotation(&mut workspace)?;
    assert!(!workspace.active_mut().save(&saved)?.modified);
    let rows = vec![row(".TRAN", "50n 2u")];
    for action in [
        SpiceCommandAction::Place { rows: rows.clone() },
        SpiceCommandAction::Accept { rows },
    ] {
        let editor = workspace.active_mut();
        editor.open(&saved)?;
        let id = assert_attachment(editor, ".TRAN 1n 1u")?;
        let info = open(editor, Point::new(50, 60));
        assert!(info.temporary);
        assert_eq!(serde_json::to_value(&info)?["nativeAnnotation"], "update");
        assert_eq!(info.rows, vec![row(".TRAN", "1n 1u")]);
        let updated = workspace
            .change_spice_commands(&info.session, action)?
            .ok_or("Missing native edit")?;
        assert!(updated.modified && updated.can_undo);
        execute_temporary_transient(&mut workspace)?;
        let editor = workspace.active_mut();
        assert_eq!(assert_attachment(editor, ".TRAN 50n 2u")?, id);
        editor.sheet.undo();
        assert!(!editor.is_modified());
        assert_eq!(assert_attachment(editor, ".TRAN 1n 1u")?, id);
        editor.sheet.redo();
        assert!(editor.is_modified());
        let changed = folder.path().join("updated.tsc");
        assert!(!editor.save(&changed)?.modified);
        editor.open(&changed)?;
        assert_attachment(editor, ".TRAN 50n 2u")?;
        assert_eq!(open(editor, POSITION).rows, vec![row(".TRAN", "50n 2u")]);
    }
    Ok(())
}

#[test]
fn menu_entry_accepts_complete_rows_in_one_undo_step() {
    let mut editor = Editor::default();
    let info = open(&mut editor, POSITION);
    assert_eq!(info.rows, vec![CommandRow::default()]);

    let rows = vec![row(".AC", "  DEC 10 1 1k"), row(".dc", "")];
    let reply = editor
        .change_spice_commands(&info.session, SpiceCommandAction::Accept { rows })
        .unwrap();
    assert!(reply.is_some());
    assert_eq!(
        editor.sheet.document().spice_commands(),
        [".AC   DEC 10 1 1k"]
    );
    assert!(editor.sheet.document().notes().is_empty());
    editor.sheet.undo();
    assert!(editor.sheet.document().spice_commands().is_empty());
    assert!(!editor.sheet.can_undo());
}

#[test]
fn place_updates_the_captured_note_and_preserves_its_position() {
    let mut editor = Editor::default();
    let first = open(&mut editor, POSITION);
    editor
        .change_spice_commands(
            &first.session,
            SpiceCommandAction::Place {
                rows: vec![row(".tran", "1u 20u")],
            },
        )
        .unwrap();
    let attachment = editor.sheet.document().last_spice_command_text().unwrap();
    let second = open(&mut editor, Point { x: 50, y: 60 });
    assert_eq!(second.rows, vec![row(".tran", "1u 20u")]);
    editor
        .change_spice_commands(
            &second.session,
            SpiceCommandAction::Place {
                rows: vec![row(".dc", "V1 0 5 1")],
            },
        )
        .unwrap();

    let notes = editor.sheet.document().notes();
    assert_eq!(notes.len(), 1);
    assert_eq!(notes[0].id, attachment);
    assert_eq!(notes[0].at, POSITION);
    assert_eq!(notes[0].text, ".dc V1 0 5 1");
    assert_eq!(editor.sheet.document().spice_commands(), [".dc V1 0 5 1"]);
}

#[test]
fn changed_document_refuses_draft_and_cancel_keeps_the_sheet() {
    let mut editor = Editor::default();
    assert!(editor.open_spice_commands("old-owner", POSITION).is_err());
    let info = open(&mut editor, POSITION);
    editor.sheet.write_text("Different edit".into(), POSITION);
    assert!(
        editor
            .change_spice_commands(
                &info.session,
                SpiceCommandAction::Accept {
                    rows: vec![row(".ac", "DEC 10 1 1k")],
                }
            )
            .unwrap_err()
            .contains("circuit or scope changed")
    );
    assert!(
        editor
            .change_spice_commands(&info.session, SpiceCommandAction::Cancel)
            .unwrap()
            .is_none()
    );
    assert_eq!(editor.sheet.document().notes()[0].text, "Different edit");
    assert!(editor.sheet.document().spice_commands().is_empty());
    assert!(
        editor
            .change_spice_commands(&info.session, SpiceCommandAction::Cancel)
            .is_err()
    );

    editor.native_file = true;
    let session = open(&mut editor, POSITION);
    assert!(session.temporary);
    let rows = vec![row(".tran", "1m 10m")];
    for action in [
        SpiceCommandAction::Accept { rows: rows.clone() },
        SpiceCommandAction::Place { rows: rows.clone() },
    ] {
        assert_eq!(
            editor
                .change_spice_commands(&session.session, action)
                .unwrap_err(),
            NativeSpiceCommandsUnsupported.to_string()
        );
    }
    assert!(editor.sheet.document().spice_commands().is_empty());
    assert_eq!(editor.sheet.document().notes().len(), 1);
    assert!(
        editor
            .change_spice_commands(&session.session, SpiceCommandAction::Check { rows })
            .unwrap()
            .is_none()
    );
}

#[test]
fn check_and_execute_reject_duplicate_rows_but_accept_and_place_keep_the_source() {
    let mut editor = Editor::default();
    let rows = vec![
        row(".AC", "LIN 4 1 4"),
        CommandRow::default(),
        row(".ac", "DEC 7 1 4k"),
    ];
    let token = open(&mut editor, POSITION).session;
    let check = SpiceCommandAction::Check { rows: rows.clone() };
    let error = editor.change_spice_commands(&token, check).unwrap_err();
    assert_eq!(
        error,
        "Row 3: duplicate .ac directive (first used on row 1)"
    );
    assert_eq!(
        editor.accept_spice_execution(&token, &rows).err(),
        Some(error)
    );
    assert!(!editor.sheet.can_undo());
    assert!(editor.sheet.document().spice_commands().is_empty());

    editor
        .change_spice_commands(&token, SpiceCommandAction::Accept { rows: rows.clone() })
        .unwrap();
    let expected = [".AC LIN 4 1 4", ".ac DEC 7 1 4k"];
    assert_eq!(editor.sheet.document().spice_commands(), expected);
    let token = open(&mut editor, POSITION).session;
    editor
        .change_spice_commands(&token, SpiceCommandAction::Place { rows })
        .unwrap();
    assert_eq!(editor.sheet.document().notes()[0].text, expected.join("\n"));
}

#[test]
fn syntax_check_keeps_the_draft_and_saved_checkpoint_open() {
    let mut editor = Editor::default();
    let info = open(&mut editor, POSITION);
    let check = |rows| SpiceCommandAction::Check { rows };
    let error = editor.change_spice_commands(
        &info.session,
        check(vec![CommandRow::default(), row(".tran", "1u 20e+")]),
    );
    assert!(error.unwrap_err().contains("Row 2: .tran final time"));
    let error =
        editor.change_spice_commands(&info.session, check(vec![row(".options", "TEMP=27")]));
    assert!(
        error
            .unwrap_err()
            .contains("checking for \".options\" is unavailable")
    );
    let rows = vec![
        row(".TRAN", "50ns 20u UIC ; example"),
        row(".AC", "dec 3 1 4k"),
        row(".dc", "LIN Vb 1 4 200m Iref 0 2u 1u"),
        row(".NOISE", "V(Sense,Return) Vb"),
    ];
    let mut invalid = rows.clone();
    invalid[1].value = "OCT 3 1 4k".into();
    invalid[2].value = "Vb 1 4 200m Iref 0 2u 0".into();
    invalid[3].value = "V(Sense,) Vb".into();
    for (index, message) in [
        "Row 2: .ac OCT",
        "Row 3: .dc nested sweep increment",
        "Row 4: .noise reference node",
    ]
    .into_iter()
    .enumerate()
    {
        let error = editor
            .change_spice_commands(&info.session, check(invalid.clone()))
            .unwrap_err();
        assert!(error.starts_with(message), "{error}");
        invalid[index + 1] = rows[index + 1].clone();
    }
    assert!(
        editor
            .change_spice_commands(&info.session, check(rows.clone()))
            .unwrap()
            .is_none()
    );
    assert!(
        editor
            .change_spice_commands(&info.session, check(vec![row(".dc", "DEC VS1 0.1 10 5")]))
            .unwrap()
            .is_none()
    );
    assert!(editor.sheet.document().spice_commands().is_empty());
    assert!(!editor.sheet.can_undo());
    assert!(!editor.snapshot().modified);
    assert!(
        editor
            .change_spice_commands(&info.session, SpiceCommandAction::Accept { rows })
            .unwrap()
            .is_some()
    );
    assert_eq!(
        editor.sheet.document().spice_commands(),
        [
            ".TRAN 50ns 20u UIC ; example",
            ".AC dec 3 1 4k",
            ".dc LIN Vb 1 4 200m Iref 0 2u 1u",
            ".NOISE V(Sense,Return) Vb",
        ]
    );
}

#[test]
fn syntax_check_handles_explicit_dc_lists_and_special_targets() {
    let mut editor = Editor::default();
    let info = open(&mut editor, POSITION);
    let check = |value| SpiceCommandAction::Check {
        rows: vec![CommandRow::default(), row(".dc", value)],
    };
    for (value, message) in [
        (
            "VS1 LIST 0 4 1",
            "Row 2: .dc main sweep list changes direction at value 3",
        ),
        (
            "RES LoadModel R 1 4 1",
            "Row 2: .dc main sweep requires '(' before the model parameter",
        ),
    ] {
        let error = editor
            .change_spice_commands(&info.session, check(value))
            .unwrap_err();
        assert_eq!(error, message);
    }
    for value in [
        "VS1 0 4 1 TEMP LIST 10 20 30",
        "VS1 0 4 1 PARAM Gain LIST 1 4 2",
        "RES LoadModel(R) 1 4 1",
    ] {
        assert!(
            editor
                .change_spice_commands(&info.session, check(value))
                .unwrap()
                .is_none()
        );
    }
    assert!(editor.sheet.document().spice_commands().is_empty());
    assert!(!editor.sheet.can_undo());
    assert!(!editor.snapshot().modified);
}
