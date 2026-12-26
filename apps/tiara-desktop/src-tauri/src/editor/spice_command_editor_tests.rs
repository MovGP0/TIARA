use super::*;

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
