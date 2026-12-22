use super::*;

#[test]
fn create_and_show_clear_selection_set_help_and_reset_panel() {
    let window = Window::new("0011".to_owned());

    assert_eq!(window.current_transport(), None);
    assert_eq!(window.help_context, HELP_CONTEXT);
    assert_eq!(window.run_gate(), RunGate::Paused);
    assert_eq!(window.step_request(), StepRequest::None);
    assert_eq!(window.stop_request, StopRequest::None);
    assert_eq!(window.displayed_time(), "0");
    assert_eq!(window.cached_digital_node_values(), "0011");
}

#[test]
fn time_writer_updates_both_numeric_and_display_state() {
    let mut window = Window::default();

    window.write_analysis_time(1.25);

    assert!((window.current_time - 1.25).abs() <= f64::EPSILON);
    assert_eq!(window.displayed_time(), "1.25");
    assert_eq!(window.time_label, "Time");
}

#[test]
fn digital_value_comparison_always_refreshes_the_cache() {
    let mut window = Window::new("old".to_owned());

    assert!(!window.detect_digital_node_change("old".to_owned()));
    assert!(window.detect_digital_node_change("new".to_owned()));
    assert_eq!(window.cached_digital_node_values(), "new");

    window.digital_node_values = "latest".to_owned();
    window.refresh_digital_node_cache();
    assert_eq!(window.cached_digital_node_values(), "latest");
}

#[test]
fn play_and_pause_change_only_the_cooperative_transport_state() {
    let mut window = Window::new("state".to_owned());
    window.write_analysis_time(3.0);

    window.play();
    assert_eq!(window.run_gate(), RunGate::Running);
    assert_eq!(window.current_transport(), Some(TransportSelection::Play));
    assert_eq!(window.displayed_time(), "3");

    window.pause();
    assert_eq!(window.run_gate(), RunGate::Paused);
    assert_eq!(window.current_transport(), Some(TransportSelection::Pause));
    assert_eq!(window.displayed_time(), "3");
}

#[test]
fn step_forward_releases_selection_and_repauses_on_next_change() {
    let mut window = Window::new("old".to_owned());
    window.pause();

    window.step_forward();

    assert_eq!(window.run_gate(), RunGate::Running);
    assert_eq!(window.step_request(), StepRequest::NextDigitalChange);
    assert_eq!(window.current_transport(), None);

    window.observe_digital_values(1.0, "old".to_owned());
    assert_eq!(window.run_gate(), RunGate::Running);
    assert_eq!(window.step_request(), StepRequest::NextDigitalChange);

    window.observe_digital_values(2.0, "new".to_owned());
    assert_eq!(window.run_gate(), RunGate::Paused);
    assert_eq!(window.step_request(), StepRequest::None);
    assert_eq!(window.displayed_time(), "2");
}

#[test]
fn analysis_loop_yields_to_iced_while_paused() {
    let mut window = Window::new("old".to_owned());

    assert_eq!(
        window.consume_analysis_loop_state(1.0, "new".to_owned()),
        AnalysisLoopDirective::AwaitUiResume
    );
    assert_eq!(window.displayed_time(), "0");
    assert_eq!(window.cached_digital_node_values(), "old");
}

#[test]
fn analysis_loop_consumes_step_only_after_a_digital_change() {
    let mut window = Window::new("old".to_owned());
    window.step_forward();

    assert_eq!(
        window.consume_analysis_loop_state(1.0, "old".to_owned()),
        AnalysisLoopDirective::Continue
    );
    assert_eq!(
        window.consume_analysis_loop_state(2.0, "new".to_owned()),
        AnalysisLoopDirective::PausedAfterDigitalChange
    );
    assert_eq!(window.run_gate(), RunGate::Paused);
    assert_eq!(window.step_request(), StepRequest::None);
    assert_eq!(window.displayed_time(), "2");
}

#[test]
fn stop_transitions_editor_resets_panel_and_then_becomes_noop() {
    let mut window = Window::new("current".to_owned());
    window.play();
    window.write_analysis_time(4.0);

    assert!(window.stop());

    assert_eq!(window.run_gate(), RunGate::Paused);
    assert_eq!(window.step_request(), StepRequest::None);
    assert_eq!(window.stop_request, StopRequest::None);
    assert_eq!(window.displayed_time(), "0");
    assert_eq!(window.current_transport(), Some(TransportSelection::Stop));
    assert_eq!(
        window.editor_commands(),
        &[
            EditorInteractionCommand::LeaveInteraction,
            EditorInteractionCommand::ActivateDigitalStepByStep,
        ]
    );

    assert!(!window.stop());
    assert_eq!(window.editor_commands().len(), 2);
}

#[test]
fn cancel_requests_close_without_reset_and_close_releases_form() {
    let mut window = Window::new("state".to_owned());
    window.play();
    window.write_analysis_time(7.0);

    window.cancel_and_close();

    assert_eq!(window.close_request(), CloseRequest::Requested);
    assert_eq!(
        window.editor_commands(),
        &[EditorInteractionCommand::LeaveInteraction]
    );
    assert_eq!(window.run_gate(), RunGate::Running);
    assert_eq!(window.displayed_time(), "7");
    assert_eq!(window.close_disposition(), CloseDisposition::Release);
}

#[test]
fn digital_step_activation_synchronizes_editor_mode_toolbar_and_tool() {
    let mut editor = SchematicEditorInteractionState::default();

    editor.activate_digital_step_by_step();

    assert_eq!(editor.interaction_mode(), 2);
    assert_eq!(editor.synchronized_toolbar_mode(), Some(2));
    assert!(editor.primary_tool_down());
    assert_eq!(editor.interaction_change_generation(), 1);
    assert!(editor.editor_state_18e8());
}

#[test]
fn leave_clears_both_controls_and_reports_activity_byte_readiness() {
    let mut editor = SchematicEditorInteractionState::default();
    editor.activate_digital_step_by_step();
    editor.set_mixed_mode_panel_selection(Some(true));
    editor.set_activity(true, false);

    assert!(!editor.leave_current_interaction());
    assert!(!editor.primary_tool_down());
    assert_eq!(editor.mixed_mode_panel_selection(), Some(false));
    assert_eq!(editor.interaction_change_generation(), 2);
    assert_eq!(editor.mixed_mode_change_generation(), 1);

    editor.set_activity(false, false);
    assert!(editor.leave_current_interaction());
    assert_eq!(editor.interaction_change_generation(), 3);
    assert_eq!(editor.mixed_mode_change_generation(), 2);
}

#[test]
fn absent_mixed_mode_panel_skips_secondary_synchronization() {
    let mut editor = SchematicEditorInteractionState::default();

    assert!(editor.leave_current_interaction());

    assert_eq!(editor.mixed_mode_panel_selection(), None);
    assert_eq!(editor.mixed_mode_change_generation(), 0);
    assert_eq!(editor.interaction_change_generation(), 1);
}

#[test]
fn stop_commands_leave_then_reactivate_digital_step_interaction() {
    let mut window = Window::new("state".to_owned());
    let mut editor = SchematicEditorInteractionState::default();
    editor.set_mixed_mode_panel_selection(Some(true));
    assert!(window.stop());

    let results: Vec<_> = window
        .editor_commands()
        .iter()
        .copied()
        .map(|command| command.apply(&mut editor))
        .collect();

    assert_eq!(results, [Some(true), None]);
    assert_eq!(editor.interaction_mode(), 2);
    assert_eq!(editor.synchronized_toolbar_mode(), Some(2));
    assert!(editor.primary_tool_down());
    assert!(editor.editor_state_18e8());
    assert_eq!(editor.mixed_mode_panel_selection(), Some(false));
    assert_eq!(editor.interaction_change_generation(), 2);
    assert_eq!(editor.mixed_mode_change_generation(), 1);
}

#[test]
fn update_routes_every_message_and_view_builds_every_transport_state() {
    let mut window = Window::new("0".to_owned());

    drop(window.view());
    drop(window.update(Message::Play));
    drop(window.view());
    drop(window.update(Message::Pause));
    drop(window.view());
    drop(window.update(Message::Stop));
    drop(window.view());
    drop(window.update(Message::StepForward));
    drop(window.view());
    drop(window.update(Message::DigitalValuesObserved {
        time: 1.5,
        values: "1".to_owned(),
    }));
    drop(window.update(Message::Cancel));

    assert_eq!(window.close_request(), CloseRequest::Requested);
    assert_eq!(window.displayed_time(), "1.5");
}
