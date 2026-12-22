use super::*;

#[test]
fn reserved_stop_mode_is_a_noop() {
    let mut state = SimulationTimeState {
        mode: SimulationTimeMode::ReservedThree,
        ..SimulationTimeState::default()
    };

    assert_eq!(state.apply_start_stop(false, "invalid"), Ok(Vec::new()));
    assert_eq!(state.buttons.start_stop, ButtonState::Up);
}

#[test]
fn single_transient_start_clamps_interval_and_publishes_flags() {
    let mut state = SimulationTimeState {
        mode: SimulationTimeMode::SingleTransient,
        ..SimulationTimeState::default()
    };

    assert_eq!(
        state.apply_start_stop(true, "0"),
        Ok(vec![SimulationTimeCommand::SetInteractive(true)])
    );
    assert!((state.interval_seconds - MINIMUM_SIMULATION_INTERVAL_SECONDS).abs() < f64::EPSILON);
    assert_eq!(state.flags.transient_run_kind, TransientRunKind::Single);
    assert_eq!(state.flags.run_request, RunRequestState::Requested);
    assert_eq!(state.flags.simulation_state, 2);
    assert_eq!(state.flags.interactive, InteractiveState::Enabled);
    assert_eq!(
        state.buttons.continuous_transient_availability,
        ControlAvailability::Disabled
    );
    assert_eq!(state.feedback.command, "Message( t =  0)");
}

#[test]
fn unsupported_start_mode_reports_time_zero_without_starting_interactive_mode() {
    let mut state = SimulationTimeState {
        mode: SimulationTimeMode::Other(7),
        ..SimulationTimeState::default()
    };

    assert_eq!(state.apply_start_stop(true, "0.25"), Ok(Vec::new()));
    assert_eq!(state.flags.interactive, InteractiveState::Disabled);
    assert_eq!(state.feedback.text, " t =  0");
}

#[test]
fn feedback_selects_the_error_command_prefix() {
    let mut state = SimulationTimeState::default();

    state.publish_feedback("failure", FeedbackSeverity::Error);

    assert_eq!(state.feedback.command, "ErrorMessage(failure)");
}

#[test]
fn application_mode_commands_preserve_dispatch_and_refresh_rules() {
    assert_eq!(
        build_ac_dc_mode_command(false),
        ApplicationModeCommand {
            command: "[SetTINAMode(0)]".to_owned(),
            mode: ApplicationSimulationMode::AcDc,
            refresh_application: false,
            timing: CommandDispatchTiming::Immediate,
        }
    );
    assert_eq!(
        build_ac_dc_mode_command(true).timing,
        CommandDispatchTiming::Deferred
    );
    assert!(build_transient_mode_command().refresh_application);
}

#[test]
fn command_formatters_preserve_protocol_wrappers() {
    assert_eq!(
        format_simulation_unit_command(1.0e-6),
        "[SetSimulationUnit( 1.0000e-6)]"
    );
    assert_eq!(format_macro_event_command("42"), "[MacroEvent(1000,42)]");
}

#[test]
fn clear_run_marker_resets_only_the_shared_run_state() {
    let mut state = SimulationTimeState::default();
    state.flags.run_request = RunRequestState::Requested;
    state.flags.simulation_state = 2;
    state.flags.interactive = InteractiveState::Enabled;

    state.clear_run_marker();

    assert_eq!(state.flags.run_request, RunRequestState::Idle);
    assert_eq!(state.flags.simulation_state, 0);
    assert_eq!(state.flags.interactive, InteractiveState::Enabled);
}
