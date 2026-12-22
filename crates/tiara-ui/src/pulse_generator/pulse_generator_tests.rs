use tiara_core::pulse_generator::PulsePoint;

use super::*;

#[test]
fn form_create_clones_the_sequence_and_initializes_repeat_and_file_state() {
    let mut sequence = PulseSequence::default();
    sequence.append_default();
    sequence.set_repeat_from(1);

    let window = Window::new(sequence.clone());

    assert_eq!(window.original, sequence);
    assert_eq!(window.working, sequence);
    assert_eq!(window.moment_inputs.len(), 2);
    assert!(window.repeat.enabled);
    assert!(window.repeat.initialized);
    assert_eq!(window.repeat_from_input, "1");
    assert_eq!(window.file_path, Some(PathBuf::from("noname.psg")));
    assert_eq!(window.editor_rows().len(), BASELINE_ROW_COUNT);
}

#[test]
fn form_show_is_a_no_op() {
    let mut window = Window::default();
    let working = window.working.clone();
    let file_path = window.file_path.clone();

    drop(window.update(Message::Shown));

    assert_eq!(window.working, working);
    assert_eq!(window.file_path, file_path);
    assert!(window.status.is_none());
}

#[test]
fn repeat_error_forwards_editor_text_and_vetoes_one_close() {
    let mut window = Window::default();

    drop(window.update(Message::RepeatFromInvalid(
        "Repeat index is invalid".to_owned(),
    )));

    assert_eq!(window.status.as_deref(), Some("Repeat index is invalid"));
    assert!(!window.close_query());
    assert!(window.close_query());
}

#[test]
fn add_and_remove_rebuild_rows_and_preserve_the_first_point() {
    let mut window = Window::default();

    window.add_new();
    assert_eq!(window.working.points().len(), 2);
    assert_eq!(
        window.row_labels(),
        ["Default", "Level", "Moment 1", "Level 1"]
    );
    assert!(window.remove_last());
    assert!(!window.remove_last());
    assert_eq!(window.working.points(), &[PulsePoint::default()]);
    assert_eq!(window.editor_rows().len(), BASELINE_ROW_COUNT);
}

#[test]
fn clear_keeps_file_and_repeat_state_but_resets_points() {
    let mut working = PulseSequence::default();
    working.set_repeat_from(1);
    let mut window = Window {
        working,
        file_path: Some(PathBuf::from("pulse.psg")),
        repeat: RepeatState {
            enabled: true,
            ..RepeatState::default()
        },
        repeat_from_input: "1".to_owned(),
        ..Window::default()
    };
    window.add_new();

    window.clear_sequence();

    assert_eq!(window.working.points(), &[PulsePoint::default()]);
    assert_eq!(window.working.repeat_from(), 1);
    assert_eq!(window.file_path, Some(PathBuf::from("pulse.psg")));
    assert!(window.repeat.enabled);
}

#[test]
fn repeat_toggle_is_a_no_op_during_initialization() {
    let mut window = Window {
        repeat: RepeatState {
            initialized: false,
            ..RepeatState::default()
        },
        repeat_from_input: "1".to_owned(),
        ..Window::default()
    };

    window.toggle_repeat(true);

    assert!(!window.repeat.enabled);
    assert_eq!(window.working.repeat_from(), 0);
}

#[test]
fn invalid_accept_blocks_one_close_attempt() {
    let mut window = Window::default();
    window.add_new();
    window.moment_inputs[1] = "not a number".to_owned();

    assert!(!window.accept(true, false));
    assert_eq!(window.status.as_deref(), Some(SETTINGS_ERROR));
    assert!(!window.close_query());
    assert!(window.close_query());
}

#[test]
fn normal_accept_copies_valid_working_state_and_repeat_index() {
    let mut window = Window {
        repeat: RepeatState {
            enabled: true,
            ..RepeatState::default()
        },
        repeat_from_input: "1".to_owned(),
        ..Window::default()
    };
    window.add_new();
    window.moment_inputs[1] = "2.5".to_owned();

    assert!(window.accept(true, false));

    assert_eq!(window.original, window.working);
    assert_eq!(window.original.repeat_from(), 1);
    assert!((window.original.points()[1].moment - 2.5).abs() < f64::EPSILON);
}

#[test]
fn accept_validates_repeat_range_even_when_repeat_is_off() {
    let mut window = Window {
        repeat_from_input: "2".to_owned(),
        ..Window::default()
    };

    assert!(!window.accept(true, false));
    assert_eq!(window.original, PulseSequence::default());
}

#[test]
fn alternate_accept_does_not_copy_the_working_sequence() {
    let mut window = Window::default();
    window.add_new();

    assert!(!window.accept(false, false));
    assert_eq!(window.original.points().len(), 1);
    assert!(window.accept(false, true));
    assert_eq!(window.original.points().len(), 1);
}

#[test]
fn canceled_load_keeps_the_window_state() {
    let mut window = Window::default();
    window.add_new();
    let before = window.working.clone();

    drop(window.load_selected(None));

    assert_eq!(window.working, before);
    assert_eq!(window.file_path, Some(PathBuf::from("noname.psg")));
}

#[test]
fn update_routes_editor_messages_and_rejects_invalid_indexes() {
    let mut window = Window::default();
    drop(window.update(Message::AddNew));

    drop(window.update(Message::MomentChanged(0, "7".to_owned())));
    drop(window.update(Message::MomentChanged(9, "8".to_owned())));
    drop(window.update(Message::MomentChanged(1, "2.5".to_owned())));
    drop(window.update(Message::LevelChanged(9, PulseLevel::High)));
    drop(window.update(Message::LevelChanged(1, PulseLevel::High)));
    drop(window.update(Message::RepeatFromChanged("1".to_owned())));
    drop(window.update(Message::RepeatToggled(true)));

    assert_eq!(window.moment_inputs, ["0", "2.5"]);
    assert_eq!(window.working.points()[1].level, PulseLevel::High);
    assert_eq!(window.working.repeat_from(), 1);

    drop(window.update(Message::RepeatFromChanged("invalid".to_owned())));
    drop(window.update(Message::RepeatToggled(true)));
    assert_eq!(window.status.as_deref(), Some(SETTINGS_ERROR));

    drop(window.update(Message::RepeatToggled(false)));
    assert!(!window.repeat.enabled);
    assert_eq!(window.working.repeat_from(), 0);
}

#[test]
fn update_routes_sequence_commands() {
    let mut window = Window::default();

    drop(window.update(Message::RemoveLast));
    assert_eq!(window.working.points().len(), 1);

    drop(window.update(Message::AddNew));
    assert_eq!(window.working.points().len(), 2);

    drop(window.update(Message::Clear));
    assert_eq!(window.working.points(), &[PulsePoint::default()]);
}

#[test]
fn update_routes_dialog_commands() {
    let mut window = Window::default();

    drop(window.update(Message::AcceptAlternate(false)));
    assert!(!window.dialog.accepted);
    drop(window.update(Message::AcceptAlternate(true)));
    assert!(window.dialog.accepted);

    let mut invalid_window = Window {
        repeat_from_input: "invalid".to_owned(),
        ..Window::default()
    };
    drop(invalid_window.update(Message::Accept));
    assert!(!invalid_window.dialog.accepted);

    drop(invalid_window.update(Message::CloseRequested));
    assert_eq!(invalid_window.dialog.last_close_allowed, Some(false));
    drop(invalid_window.update(Message::CloseRequested));
    assert_eq!(invalid_window.dialog.last_close_allowed, Some(true));
}

#[test]
fn update_routes_save_results_and_canceled_file_selections() {
    let mut window = Window::default();

    drop(window.update(Message::SaveAsSelected(None)));
    drop(window.update(Message::LoadSelected(None)));
    assert_eq!(window.file_path, Some(PathBuf::from("noname.psg")));

    drop(window.update(Message::SaveCompleted(Ok(()))));
    assert_eq!(window.status.as_deref(), Some("Pulse-generator file saved"));

    drop(window.update(Message::SaveCompleted(Err("save failed".to_owned()))));
    assert_eq!(window.status.as_deref(), Some("save failed"));
}

#[test]
fn update_prepares_selected_save_and_load_paths() {
    let mut save_window = Window::default();
    drop(save_window.update(Message::SaveAsSelected(Some(PathBuf::from("PULSE.PSG")))));
    assert_eq!(save_window.file_path, Some(PathBuf::from("pulse.psg")));

    let mut load_window = Window::default();
    load_window.add_new();
    drop(load_window.update(Message::LoadSelected(Some(PathBuf::from("PULSE.PSG")))));
    assert_eq!(load_window.file_path, Some(PathBuf::from("pulse.psg")));
    assert!(load_window.working.points().is_empty());
    assert!(load_window.moment_inputs.is_empty());
}

#[test]
fn update_applies_completed_load_results() {
    let mut sequence = PulseSequence::default();
    sequence.append_default();
    let mut window = Window::default();

    drop(window.update(Message::LoadCompleted(LoadOutcome {
        sequence: sequence.clone(),
        error: Some("partial input".to_owned()),
    })));

    assert_eq!(window.working, sequence);
    assert_eq!(window.moment_inputs.len(), 2);
    assert_eq!(window.status.as_deref(), Some("partial input"));
}

#[test]
fn update_starts_valid_save_and_load_dialog_tasks() {
    let mut window = Window::default();

    drop(window.update(Message::SaveAs));
    drop(window.update(Message::Load));

    assert!(window.status.is_none());
}

#[test]
fn update_blocks_save_dialog_for_invalid_grid_text() {
    let mut window = Window::default();
    window.add_new();
    window.moment_inputs[1] = "invalid".to_owned();

    drop(window.update(Message::SaveAs));

    assert_eq!(window.status.as_deref(), Some(SETTINGS_ERROR));
    assert!(window.dialog.error_flag);
}

#[test]
fn view_builds_for_file_and_status_states() {
    let mut window = Window::default();
    window.add_new();
    window.status = Some("Ready".to_owned());

    drop(window.view());

    window.file_path = None;
    window.status = None;
    drop(window.view());
}
