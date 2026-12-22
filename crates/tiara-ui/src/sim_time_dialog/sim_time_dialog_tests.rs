use super::*;
use tiara_core::simulation_time::{RunRequestState, TransientRunKind};

#[test]
fn unchanged_mode_click_records_macro_without_application_commands() {
    let mut window = Window::default();

    window.simulation.buttons.ac_dc = ButtonState::Down;
    assert_eq!(
        window.apply_ac_dc_mode_transition(),
        ModeTransitionOutcome::Unchanged
    );
    assert!(window.drain_commands().is_empty());

    window.click_ac_dc();
    assert_eq!(window.macro_events(), [MacroEvent::AcDc]);
}

#[test]
fn single_mode_transition_snapshots_stops_and_emits_transient_mode() {
    let mut window = Window::default();

    assert_eq!(
        window.click_single_transient(),
        ModeTransitionOutcome::Changed
    );
    assert_eq!(window.simulation.mode, SimulationTimeMode::SingleTransient);
    assert_eq!(window.focused_control(), FocusedControl::Interval);
    assert_eq!(window.simulation.buttons.start_stop, ButtonState::Up);
    assert_eq!(
        window.drain_commands(),
        [
            SimulationTimeCommand::SetInteractive(false),
            SimulationTimeCommand::RefreshSimulationState,
            SimulationTimeCommand::SetApplicationMode(ApplicationSimulationMode::Transient),
        ]
    );
}

#[test]
fn continuous_start_disables_single_mode_and_publishes_run_flags() {
    let mut window = Window::default();
    window.click_continuous_transient();
    window.drain_commands();
    window.interval_text = "0".to_owned();

    window.click_start_stop().expect("valid interval");

    assert_eq!(window.macro_events().last(), Some(&MacroEvent::StartStop));
    assert_eq!(
        window.simulation.flags.run_request,
        RunRequestState::Requested
    );
    assert_eq!(
        window.simulation.flags.transient_run_kind,
        TransientRunKind::Continuous
    );
    assert_eq!(
        window.simulation.buttons.single_transient_availability,
        ControlAvailability::Disabled
    );
    assert_eq!(
        window.drain_commands(),
        [SimulationTimeCommand::SetInteractive(true)]
    );
    assert_eq!(window.simulation.feedback.command, "Message( t =  0)");
}

#[test]
fn invalid_start_interval_propagates_after_the_macro_event() {
    let mut window = Window::default();
    window.click_single_transient();
    window.drain_commands();
    window.interval_text = "invalid".to_owned();

    assert!(window.click_start_stop().is_err());
    assert_eq!(window.macro_events().last(), Some(&MacroEvent::StartStop));
    assert!(window.drain_commands().is_empty());
}

#[test]
fn ac_dc_transition_publishes_state_one_and_mode_zero() {
    let mut window = Window::default();
    window.click_single_transient();
    window.drain_commands();

    assert_eq!(window.click_ac_dc(), ModeTransitionOutcome::Changed);
    assert_eq!(window.simulation.mode, SimulationTimeMode::AcDc);
    assert_eq!(window.simulation.flags.simulation_state, 1);
    assert_eq!(
        window.drain_commands().last(),
        Some(&SimulationTimeCommand::SetApplicationMode(
            ApplicationSimulationMode::AcDc
        ))
    );
}

#[test]
fn form_creation_normalizes_interval_and_captures_layout() {
    let mut window = Window::default();
    window.simulation.interval_seconds = 0.0;

    window.initialize_form(LayoutBaseline {
        window_height: 75,
        feedback_height: 19,
    });

    assert_eq!(window.help_context, 0x78);
    assert!((window.simulation.interval_seconds - 1.0e-6).abs() < f64::EPSILON);
    assert!((window.simulation.interval_scale - 1.0).abs() < f64::EPSILON);
    assert_eq!(window.scroll_position, 0);
    assert_eq!(window.layout_baseline.window_height, 75);
}

#[test]
fn interval_commit_clamps_and_publishes_both_runtime_effects() {
    let mut window = Window::default();
    let _ = window.update(Message::IntervalChanged("0".to_owned()));
    window.simulation.flags.simulation_state = 2;
    window.set_active_interval_updates_enabled(true);

    window.commit_interval_edit().expect("valid interval");

    assert!((window.simulation.interval_seconds - 1.0e-6).abs() < f64::EPSILON);
    assert_eq!(window.scroll_position, 0);
    assert_eq!(
        window.drain_commands(),
        [
            SimulationTimeCommand::ApplyIntervalToActiveSimulation,
            SimulationTimeCommand::SetSimulationUnit,
        ]
    );
}

#[test]
fn scrollbar_uses_one_through_nine_decade_steps() {
    let mut window = Window::default();

    window.scroll_interval(8);
    assert!((window.simulation.interval_seconds - 9.0e-6).abs() < f64::EPSILON);
    assert_eq!(
        window.macro_events().last(),
        Some(&MacroEvent::IntervalScroll(8))
    );

    window.scroll_interval(9);
    assert!((window.simulation.interval_seconds - 1.0e-5).abs() < f64::EPSILON);
    assert_eq!(window.scroll_position, 9);
}

#[test]
fn pointer_macro_uses_form_coordinates_only_while_recording() {
    let mut window = Window::default();

    window.mouse_down_single_transient(4, 5);
    assert!(window.pointer_macro_events().is_empty());

    window.set_pointer_macro_recording_enabled(true);
    window.mouse_down_single_transient(4, 5);
    assert_eq!(
        window.pointer_macro_events(),
        [PointerMacroEvent {
            action_code: 0x41a,
            help_context: 0x78,
            target: SimulationControl::SingleTransient,
            form_x: 43,
            form_y: 7,
        }]
    );
}

#[test]
fn close_query_allows_the_existing_request() {
    assert!(Window::default().can_close());
}

#[test]
fn close_hides_the_persistent_window() {
    assert_eq!(
        Window::default().close_disposition(),
        CloseDisposition::Hide
    );
}

#[test]
fn macro_commands_use_the_shared_core_protocol_formatter() {
    let mut window = Window::default();
    window.click_single_transient();

    assert_eq!(window.drain_macro_commands(), ["[MacroEvent(1000,1)]"]);
}

#[test]
fn macro_replay_routes_buttons_without_recording_a_new_macro() {
    let mut window = Window::default();

    assert_eq!(
        window.replay_macro_token("1").expect("valid interval"),
        MacroReplayOutcome::Applied
    );
    assert_eq!(window.simulation.mode, SimulationTimeMode::SingleTransient);
    assert!(window.macro_events().is_empty());
}

#[test]
fn macro_replay_position_uses_the_slider_path_and_ignores_bad_text() {
    let mut window = Window::default();

    assert_eq!(
        window.replay_macro_token("48").expect("valid interval"),
        MacroReplayOutcome::Applied
    );
    assert!((window.simulation.interval_seconds - 9.0e-6).abs() < f64::EPSILON);
    assert_eq!(window.scroll_position, 8);
    assert_eq!(
        window.replay_macro_token("4bad").expect("valid interval"),
        MacroReplayOutcome::Ignored
    );
}

#[test]
fn update_routes_every_message_and_view_builds_all_control_states() {
    let mut window = Window::default();

    drop(window.update(Message::IntervalChanged("invalid".to_owned())));
    drop(window.update(Message::IntervalCommitted));
    assert!(window.last_error.is_some());
    drop(window.view());

    window.simulation.buttons.single_transient_availability = ControlAvailability::Disabled;
    window.simulation.buttons.continuous_transient_availability = ControlAvailability::Disabled;
    drop(window.view());

    drop(window.update(Message::IntervalChanged("0.01".to_owned())));
    drop(window.update(Message::IntervalCommitted));
    drop(window.update(Message::IntervalScrolled(4)));
    drop(window.update(Message::AcDcPressed));
    drop(window.update(Message::SingleTransientPressed));
    drop(window.update(Message::ContinuousTransientPressed));
    drop(window.update(Message::StartStopPressed));

    assert!(window.last_error.is_none());
    assert!(window.macro_events().contains(&MacroEvent::StartStop));
}
