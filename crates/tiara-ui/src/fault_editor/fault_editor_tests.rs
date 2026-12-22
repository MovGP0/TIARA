use super::*;

fn window(mode: ApplicationMode) -> Result<Window, FaultEditorError> {
    Window::new(
        FaultMetadata {
            group_one_names: vec!["G1 A".to_owned(), "G1 B".to_owned()],
            group_two_names: vec!["G2 A".to_owned()],
        },
        FaultChoices {
            group_one: vec![0, 1],
            group_two: vec![2],
        },
        ["A", "B", "C", "D", "E"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        ["Fault".to_owned(), "Choice".to_owned()],
        "Unused".to_owned(),
        6,
        mode,
    )
}

#[test]
fn form_create_clones_both_groups_and_builds_the_initial_grid() -> Result<(), FaultEditorError> {
    let window = window(ApplicationMode::Normal)?;

    assert_eq!(window.caller_choices().group_one, [0, 1]);
    assert_eq!(window.caller_choices().group_two, [2]);
    assert_eq!(window.staged_choices(), window.caller_choices());
    assert_eq!(window.grid_rows.len(), 5);
    assert_eq!(window.remembered_path(), Path::new("noname.flt"));
    assert_eq!(window.selected_cell, (0, 1));
    Ok(())
}

#[test]
fn view_builds_normal_and_alternate_dialogs_with_active_and_placeholder_rows()
-> Result<(), FaultEditorError> {
    drop(window(ApplicationMode::Normal)?.view());
    drop(window(ApplicationMode::Alternate)?.view());
    Ok(())
}

#[test]
fn form_show_is_a_no_op() -> Result<(), FaultEditorError> {
    let mut window = window(ApplicationMode::Normal)?;
    let staged_choices = window.staged_choices().clone();
    let grid_rows = window.grid_rows.clone();

    drop(window.update(Message::Shown));

    assert_eq!(window.staged_choices(), &staged_choices);
    assert_eq!(window.grid_rows, grid_rows);
    assert_eq!(window.remembered_path(), Path::new("noname.flt"));
    assert!(window.last_error.is_none());
    Ok(())
}

#[test]
fn reset_message_rebuilds_active_and_placeholder_rows() -> Result<(), FaultEditorError> {
    let mut window = window(ApplicationMode::Normal)?;
    drop(window.update(Message::ChoiceSelected {
        row: 0,
        selector_code: 1,
    }));
    let caller_choices = window.caller_choices().clone();

    drop(window.update(Message::Reset));

    assert_eq!(window.selected_cell, (0, 1));
    assert_eq!(window.caller_choices(), &caller_choices);
    assert_eq!(window.staged_choices().group_one, [4, 4]);
    assert_eq!(window.staged_choices().group_two, [4]);
    assert_eq!(window.grid_rows.len(), 5);
    assert_eq!(window.grid_rows[0].name, "G1 A");
    assert_eq!(window.grid_rows[2].name, "G2 A");
    assert_eq!(window.grid_rows[3].name, "Unused");
    assert_eq!(window.grid_rows[4].name, "Unused");
    Ok(())
}

#[test]
fn accepted_normal_ok_copies_both_staged_groups() -> Result<(), FaultEditorError> {
    let mut window = window(ApplicationMode::Normal)?;
    drop(window.update(Message::ChoiceSelected {
        row: 0,
        selector_code: 4,
    }));
    drop(window.update(Message::ChoiceSelected {
        row: 2,
        selector_code: 3,
    }));

    drop(window.update(Message::Accept(EditorCommitResult::Accepted)));
    drop(window.update(Message::CloseQuery));

    assert_eq!(window.caller_choices().group_one, [4, 1]);
    assert_eq!(window.caller_choices().group_two, [3]);
    assert_eq!(window.last_close_allowed(), Some(true));
    Ok(())
}

#[test]
fn rejected_normal_ok_vetoes_only_the_next_close() -> Result<(), FaultEditorError> {
    let mut window = window(ApplicationMode::Normal)?;
    let caller_choices = window.caller_choices().clone();
    drop(window.update(Message::ChoiceSelected {
        row: 0,
        selector_code: 4,
    }));

    drop(window.update(Message::Accept(EditorCommitResult::Rejected)));
    drop(window.update(Message::CloseQuery));

    assert_eq!(window.caller_choices(), &caller_choices);
    assert_eq!(window.last_close_allowed(), Some(false));

    drop(window.update(Message::CloseQuery));
    assert_eq!(window.last_close_allowed(), Some(true));
    Ok(())
}

#[test]
fn alternate_mode_sets_modal_result_without_copying_choices() -> Result<(), FaultEditorError> {
    let mut window = window(ApplicationMode::Alternate)?;
    let caller_choices = window.caller_choices().clone();
    drop(window.update(Message::ChoiceSelected {
        row: 0,
        selector_code: 4,
    }));

    drop(window.update(Message::AlternateOperationFinished(
        AlternateOperationResult::Completed,
    )));

    assert_eq!(window.modal_result(), Some(1));
    assert_eq!(window.caller_choices(), &caller_choices);
    Ok(())
}

#[test]
fn incomplete_alternate_operation_is_a_no_op() -> Result<(), FaultEditorError> {
    let mut window = window(ApplicationMode::Alternate)?;

    drop(window.update(Message::AlternateOperationFinished(
        AlternateOperationResult::NotCompleted,
    )));

    assert_eq!(window.modal_result(), None);
    Ok(())
}
