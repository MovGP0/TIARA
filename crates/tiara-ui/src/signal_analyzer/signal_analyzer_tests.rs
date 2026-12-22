use super::{
    AcquisitionRoute, AmplitudeRange, AmplitudeUnit, AnalyzerKind, BackendCommand, CHANNEL_OPTIONS,
    CLOSE_WARNING, CURSOR_COMMAND_ID, CURVE_COMMAND_ID, ChannelTraceState, CloseDisposition,
    ControlPanel, CoordinateData, Coupling, CursorId, CursorMoveDirection, CurveDirection,
    DisplayRangeError, FrequencyPair, FrequencyRepresentation, FrequencyScale, InputCommitResult,
    LevelAction, MeasurementOutcome, MeasurementState, Message, READ_DATA_FAILED, ReferenceUnit,
    ResizePolicy, ResizeRequest, START_MEASUREMENT_COMMAND_ID, SurfacePointerAction, ToggleState,
    TraceDefinition, TriggerEditorData, TriggerEditorKind, TriggerSlopeState, Window,
};
use tiara_core::numeric_format::DecimalStepDirection;

fn assert_close(actual: f64, expected: f64) {
    assert!((actual - expected).abs() < f64::EPSILON);
}

#[test]
fn iced_input_messages_route_through_the_window_dispatcher() {
    let mut window = Window::default();

    window.update(Message::TextChanged(0, "input".to_owned()));
    window.update(Message::OptionSelected(0, CHANNEL_OPTIONS[0]));
    window.update(Message::SelectCoupling(Coupling::Dc));
    window.update(Message::SelectCoupling(Coupling::Ac));
    window.update(Message::SelectAmplitudeRange(AmplitudeRange::Automatic));
    window.update(Message::SelectAmplitudeRange(AmplitudeRange::Manual));
    window.update(Message::AdjustAmplitudeRange(
        DecimalStepDirection::Decrease,
    ));
    window.update(Message::AdjustAmplitudeRange(
        DecimalStepDirection::Increase,
    ));

    assert_eq!(window.values[0], "input");
}

#[test]
fn iced_frequency_messages_route_through_the_window_dispatcher() {
    let mut window = Window::default();

    for direction in [
        DecimalStepDirection::Decrease,
        DecimalStepDirection::Increase,
    ] {
        window.update(Message::AdjustFirstFrequency(direction));
        window.update(Message::AdjustSecondFrequency(direction));
        window.update(Message::AdjustResolution(direction));
    }
    window.update(Message::FrequencyFirstTextChanged("10".to_owned()));
    window.update(Message::FrequencySecondTextChanged("100".to_owned()));
    window.update(Message::ResolutionTextChanged("128".to_owned()));
    window.update(Message::CommitFirstFrequency);
    window.update(Message::CommitSecondFrequency);
    window.update(Message::CommitResolution);

    assert_eq!(window.resolution, 128);
}

#[test]
fn iced_display_range_messages_route_through_the_window_dispatcher() {
    let mut window = Window::default();

    window.update(Message::SelectMeasurementMode(0));
    window.update(Message::SelectTraceType(0));
    for direction in [
        DecimalStepDirection::Decrease,
        DecimalStepDirection::Increase,
    ] {
        window.update(Message::AdjustDisplayLow(direction));
        window.update(Message::AdjustDisplayHigh(direction));
    }
    window.update(Message::DisplayLowTextChanged("-1".to_owned()));
    window.update(Message::DisplayHighTextChanged("1".to_owned()));
    window.update(Message::CommitDisplayLow);
    window.update(Message::CommitDisplayHigh);
    window.update(Message::SelectProcess(None));

    assert_eq!(window.process_selection, None);
}

#[test]
fn iced_trigger_and_reference_messages_route_through_the_window_dispatcher() {
    let mut window = Window::default();

    window.update(Message::SelectTriggerEditor(TriggerEditorKind::Mode));
    window.update(Message::SelectTriggerEditor(TriggerEditorKind::Source));
    window.update(Message::SelectTriggerSource(0));
    for action in [
        LevelAction::Decrease,
        LevelAction::Commit,
        LevelAction::Increase,
    ] {
        window.update(Message::AdjustTriggerLevel(action));
    }
    window.update(Message::TriggerLevelTextChanged("1".to_owned()));
    window.update(Message::CommitTriggerLevel);

    window.update(Message::CycleReferenceUnit);
    window.update(Message::ReferenceConverted(1.0));
    window.update(Message::SelectMeasurementWindow(0));
    for action in [
        LevelAction::Decrease,
        LevelAction::Commit,
        LevelAction::Increase,
    ] {
        window.update(Message::AdjustReferenceLevel(action));
    }
    window.update(Message::ReferenceLevelTextChanged("1".to_owned()));
    window.update(Message::CommitReferenceLevel);

    assert_eq!(window.trigger_level_text, "1");
    assert_eq!(window.reference_level_text, "1");
}

#[test]
fn iced_window_event_messages_route_through_the_window_dispatcher() {
    let mut window = Window::default();

    window.update(Message::Show);
    window.update(Message::Hide);
    window.update(Message::Resize(
        ResizeRequest {
            width: 800,
            height: 600,
        },
        1_080,
    ));
    window.update(Message::SurfaceDoubleClick);
    window.update(Message::SurfaceMouseDown);
    window.update(Message::SurfaceMouseMove);
    window.update(Message::SurfaceMouseUp);

    assert_eq!(window.shown, ToggleState::Off);
    assert_eq!(
        window.surface_pointer_action,
        Some(SurfacePointerAction::Up)
    );
}

#[test]
fn every_analyzer_kind_and_control_panel_builds_a_view() {
    for mode in [4, 15, 8] {
        let mut window = Window::create_form(mode);
        assert!(!window.analyzer_kind().title().is_empty());

        window.show_display_control_panel();
        let _ = window.view();
        window.show_trigger_control_panel();
        let _ = window.view();
        window.show_reference_window_panel();
        let _ = window.view();
    }
}

#[test]
fn create_handler_initializes_each_analyzer_kind_and_default_trace() {
    let signal = Window::create_form(4);
    let spectrum = Window::create_form(15);
    let network = Window::create_form(8);

    assert_eq!(signal.analyzer_kind, AnalyzerKind::Signal);
    assert_eq!(signal.trace_type_index, Some(2));
    assert_eq!(spectrum.analyzer_kind, AnalyzerKind::Spectrum);
    assert_eq!(spectrum.trace_type_index, Some(1));
    assert_eq!(network.analyzer_kind, AnalyzerKind::Network);
    assert_eq!(network.trace_type_index, Some(9));
    assert!(signal.backend_commands.is_empty());
}

#[test]
fn close_handler_saves_settings_and_releases_the_window() {
    let mut window = Window::default();

    window.update(Message::Close);

    assert_eq!(window.settings_save_generation, 1);
    assert_eq!(window.close_disposition, CloseDisposition::Free);
    assert_eq!(
        window.take_backend_commands(),
        vec![BackendCommand::SaveSettings]
    );
}

#[test]
fn channel_change_loads_channel_state_and_activates_it() {
    let mut window = Window::default();
    window.set_channel_configuration(3, Coupling::Ac, [0.1, 1.0, 10.0], 1, false);

    window.select_channel(3);

    assert_eq!(window.selected_channel_index, Some(3));
    assert!(window.channels[3].enabled);
    assert_eq!(window.channels[3].traces, ChannelTraceState::Attached);
    assert_eq!(window.coupling, Some(Coupling::Ac));
    assert_close(window.amplitude_display_value, 1.0);
    assert_eq!(
        window.take_backend_commands(),
        vec![
            BackendCommand::SelectChannel { channel_index: 3 },
            BackendCommand::ChannelEnabled {
                channel_index: 3,
                enabled: true,
            },
            BackendCommand::Coupling(Coupling::Ac),
        ]
    );
}

#[test]
fn amplitude_arrow_handlers_keep_the_range_index_in_bounds() {
    let mut window = Window::default();
    window.set_channel_configuration(0, Coupling::Dc, [0.1, 1.0, 10.0], 1, true);
    window.select_channel(0);
    let _ = window.take_backend_commands();

    window.decrease_amplitude_range();
    window.decrease_amplitude_range();
    assert_eq!(window.channels[0].amplitude_range_index, 0);
    assert_close(window.amplitude_display_value, 0.1);

    window.increase_amplitude_range();
    window.increase_amplitude_range();
    window.increase_amplitude_range();
    assert_eq!(window.channels[0].amplitude_range_index, 2);
    assert_close(window.amplitude_display_value, 10.0);
}

#[test]
fn frequency_arrow_handlers_update_start_stop_and_center_span_pairs() {
    let mut window = Window::default();
    window.set_frequency_values(
        FrequencyPair::new(10.0, 100.0),
        FrequencyPair::new(55.0, 90.0),
    );

    window.increase_first_frequency();
    assert_eq!(
        window.start_stop_frequencies,
        FrequencyPair::new(20.0, 100.0)
    );
    assert_eq!(
        window.center_span_frequencies,
        FrequencyPair::new(60.0, 80.0)
    );

    window.frequency_representation = FrequencyRepresentation::CenterSpan;
    window.decrease_second_frequency();
    assert_close(window.center_span_frequencies.second, 70.0);
    assert_eq!(
        window.start_stop_frequencies,
        FrequencyPair::new(25.0, 95.0)
    );
}

#[test]
fn resolution_arrow_handlers_apply_a_minimum_of_one() {
    let mut window = Window::default();

    window.decrease_resolution();
    window.decrease_resolution();
    assert_eq!(window.resolution, 1);
    window.increase_resolution();
    assert_eq!(window.resolution, 2);
}

#[test]
fn paint_and_measurement_mode_handlers_request_targeted_refreshes() {
    let mut window = Window::default();

    window.paint_surface();
    window.select_measurement_mode(0);
    window.select_measurement_mode(1);

    assert_eq!(window.surface_paint_generation, 1);
    assert_eq!(window.measurement_mode_index, Some(0));
    assert_eq!(window.measurement_rebuild_generation, 1);
    assert_eq!(window.plot_refresh_generation, 1);
}

#[test]
fn trace_type_change_applies_primary_and_secondary_ranges() {
    let mut window = Window::default();
    window.set_trace_definitions([
        TraceDefinition::new("Magnitude", 2, -20.0, 20.0),
        TraceDefinition::new("Bode", 5, -40.0, 40.0).with_alternate(-180.0, 180.0),
    ]);

    window.select_trace_type(1);

    assert_eq!(window.trace_type_index, Some(1));
    assert_eq!(window.display_coordinates.base.caption, "Bode");
    assert_close(window.display_coordinates.base.low, -40.0);
    assert_close(window.display_coordinates.base.high, 40.0);
    assert_eq!(
        window
            .display_coordinates
            .alternate
            .as_ref()
            .map(|value| (value.low, value.high)),
        Some((-180.0, 180.0))
    );
}

#[test]
fn display_arrow_handlers_reject_crossed_bounds_and_clamp_smith_ranges() {
    let mut window = Window::default();
    window.set_trace_definitions([TraceDefinition::new("Smith", 9, -1.0, 1.0)]);
    window.select_trace_type(0);
    let _ = window.take_backend_commands();

    window.increase_display_high();
    assert_close(window.display_coordinates.displayed.high, 1.0);
    window.display_coordinates.displayed.low = 0.9;
    window.display_coordinates.base.low = 0.9;
    window.decrease_display_high();

    assert_eq!(
        window.last_range_error,
        Some(DisplayRangeError::HighMustBeAboveLow)
    );
    assert_close(window.display_coordinates.displayed.high, 1.0);

    window.adjust_display_bound(false, DecimalStepDirection::Decrease);
    assert!(window.display_coordinates.displayed.low < 0.9);
    assert_eq!(window.last_range_error, None);
}

#[test]
fn frequency_edit_handlers_commit_enter_and_exit_and_restore_parser_errors() {
    let mut window = Window::default();
    window.set_frequency_values(
        FrequencyPair::new(10.0, 100.0),
        FrequencyPair::new(55.0, 90.0),
    );

    window.frequency_first_text = String::from("20");
    assert_eq!(
        window.commit_first_frequency_on_key('x'),
        InputCommitResult::Ignored
    );
    assert_eq!(
        window.commit_first_frequency_on_key('\r'),
        InputCommitResult::Committed
    );
    assert_close(window.start_stop_frequencies.first, 20.0);

    window.frequency_second_text = String::from("not a number");
    assert_eq!(
        window.commit_second_frequency_on_exit(),
        InputCommitResult::Invalid
    );
    assert_eq!(window.frequency_second_text, "100");
    window.frequency_second_text = String::from("120");
    assert_eq!(
        window.commit_second_frequency_on_exit(),
        InputCommitResult::Committed
    );
    assert_close(window.start_stop_frequencies.second, 120.0);
}

#[test]
fn resolution_edit_handlers_normalize_values_and_restore_invalid_text() {
    let mut window = Window {
        resolution_text: String::from("invalid"),
        ..Window::default()
    };
    assert_eq!(
        window.commit_resolution_on_key('\r'),
        InputCommitResult::Invalid
    );
    assert_eq!(window.resolution_text, "2");

    window.resolution_text = String::from("0");
    assert_eq!(
        window.commit_resolution_on_exit(),
        InputCommitResult::Committed
    );
    assert_eq!(window.resolution, 1);
    assert_eq!(window.resolution_text, "1");
}

#[test]
fn display_edit_handlers_commit_valid_bounds_and_restore_invalid_values() {
    let mut window = Window::default();
    window.set_trace_definitions([TraceDefinition::new("Gain", 2, -20.0, 20.0)]);
    window.select_trace_type(0);
    let _ = window.take_backend_commands();

    window.display_low_text = String::from("-10");
    assert_eq!(
        window.commit_display_low_on_exit(),
        InputCommitResult::Committed
    );
    assert_close(window.display_coordinates.displayed.low, -10.0);

    window.display_high_text = String::from("-15");
    assert_eq!(
        window.commit_display_high_on_key('\r'),
        InputCommitResult::Invalid
    );
    assert_eq!(window.display_high_text, "20");
    assert_eq!(
        window.last_range_error,
        Some(DisplayRangeError::HighMustBeAboveLow)
    );

    window.display_low_text = String::from("invalid");
    assert_eq!(
        window.commit_display_low_on_key('\r'),
        InputCommitResult::Invalid
    );
    assert_eq!(window.display_low_text, "-10");
}

#[test]
fn destroy_handler_releases_owned_window_collections() {
    let mut window = Window::create_form(4);
    window.set_curves([String::from("Curve")]);
    window.set_curve_export_context(5, Some(String::from("Current")));

    window.update(Message::Destroy);

    assert!(window.destroyed);
    assert!(window.channels.is_empty());
    assert!(window.trace_definitions.is_empty());
    assert!(window.curve_labels.is_empty());
    assert_eq!(window.current_curve, None);
}

#[test]
fn process_selection_clears_none_and_enables_only_nonzero_modes() {
    let mut window = Window::default();

    window.select_process(Some(0));
    assert!(!window.process_label_enabled);
    assert_eq!(window.process_label, "Hide distortion");
    window.select_process(Some(1));
    assert!(window.process_label_enabled);
    assert_eq!(window.process_label, "THD");
    assert_eq!(window.process_refresh_generation, 2);

    window.select_process(None);
    assert_eq!(window.process_selection, None);
    assert!(!window.process_label_enabled);
    assert!(window.process_label.is_empty());
}

#[test]
fn cursor_mouse_handlers_start_repeat_and_stop_only_the_matching_direction() {
    let mut window = Window::default();

    window.press_cursor_move_left();
    window.release_cursor_move_right();
    assert!(window.cursor_move_pressed);
    window.release_cursor_move_left();
    assert!(!window.cursor_move_pressed);

    window.press_cursor_move_right();
    window.release_cursor_move_right();
    assert_eq!(window.cursor_move_generation, 2);
    assert_eq!(window.cursor_release_generation, 2);
    assert_eq!(
        window.take_backend_commands(),
        vec![
            BackendCommand::CursorMoveStart {
                direction: CursorMoveDirection::Left,
                repeat_ms: 300,
            },
            BackendCommand::CursorMoveStop,
            BackendCommand::CursorMoveStart {
                direction: CursorMoveDirection::Right,
                repeat_ms: 300,
            },
            BackendCommand::CursorMoveStop,
        ]
    );
}

#[test]
fn coupling_handlers_preserve_backend_modes_and_dc_state_clear() {
    let mut window = Window {
        selected_channel_flag_0x38: ToggleState::On,
        ..Window::default()
    };

    window.update(Message::SelectCoupling(Coupling::Ac));
    assert!(window.selected_channel_flag_0x38.is_on());
    window.update(Message::SelectCoupling(Coupling::Dc));

    assert_eq!(window.coupling, Some(Coupling::Dc));
    assert!(!window.selected_channel_flag_0x38.is_on());
    assert_eq!(Coupling::Dc.backend_mode(), 0);
    assert_eq!(Coupling::Ac.backend_mode(), 1);
    assert_eq!(
        window.take_backend_commands(),
        vec![
            BackendCommand::Coupling(Coupling::Ac),
            BackendCommand::Coupling(Coupling::Dc),
        ]
    );
}

#[test]
fn amplitude_handlers_preserve_automatic_and_manual_modes() {
    let mut window = Window::default();

    window.update(Message::SelectAmplitudeRange(AmplitudeRange::Automatic));
    window.update(Message::SelectAmplitudeRange(AmplitudeRange::Manual));

    assert_eq!(window.amplitude_range, Some(AmplitudeRange::Manual));
    assert_eq!(AmplitudeRange::Automatic.backend_mode(), 0);
    assert_eq!(AmplitudeRange::Manual.backend_mode(), 1);
    assert_eq!(
        window.take_backend_commands(),
        vec![
            BackendCommand::AmplitudeRange(AmplitudeRange::Automatic),
            BackendCommand::AmplitudeRange(AmplitudeRange::Manual),
        ]
    );
}

#[test]
fn trigger_slope_uses_the_toggled_button_state() {
    let mut window = Window::default();

    window.update(Message::ToggleTriggerSlope);
    window.update(Message::ToggleTriggerSlope);

    assert_eq!(window.trigger_slope, TriggerSlopeState::ButtonUp);
    assert_eq!(TriggerSlopeState::ButtonUp.backend_value(), 0);
    assert_eq!(TriggerSlopeState::ButtonDown.backend_value(), 1);
    assert_eq!(
        window.take_backend_commands(),
        vec![
            BackendCommand::TriggerSlope(TriggerSlopeState::ButtonDown),
            BackendCommand::TriggerSlope(TriggerSlopeState::ButtonUp),
        ]
    );
}

#[test]
fn panel_handlers_keep_exactly_one_control_panel_active() {
    let mut window = Window::default();

    window.update(Message::ShowControlPanel(ControlPanel::Trigger));
    assert_eq!(window.control_panel, ControlPanel::Trigger);

    window.update(Message::ShowControlPanel(ControlPanel::ReferenceWindow));
    assert_eq!(window.control_panel, ControlPanel::ReferenceWindow);

    window.update(Message::ShowControlPanel(ControlPanel::Display));
    assert_eq!(window.control_panel, ControlPanel::Display);
    assert!(window.take_backend_commands().is_empty());
}

#[test]
fn display_coordinate_handler_selects_available_data_and_rejects_missing_alternate() {
    let mut window = Window::default();
    window.set_display_coordinate_data(CoordinateData::new("Voltage", 12.0, -3.0), None);
    window.display_coordinates.alternate_selected = true;

    window.apply_display_coordinate_button();

    assert!(!window.display_coordinates.alternate_selected);
    assert_eq!(window.display_coordinates.displayed.caption, "Voltage");

    window.set_display_coordinate_data(
        CoordinateData::new("Voltage", 12.0, -3.0),
        Some(CoordinateData::new("Gain", 20.0, -40.0)),
    );
    window.update(Message::ToggleDisplayCoordinates);

    assert!(window.display_coordinates.alternate_selected);
    assert_eq!(window.display_coordinates.displayed.caption, "Gain");
    assert!((window.display_coordinates.displayed.high - 20.0).abs() < f64::EPSILON);
    assert!((window.display_coordinates.displayed.low + 40.0).abs() < f64::EPSILON);
}

#[test]
fn curve_handlers_preserve_direction_values_and_wrap_local_selection() {
    let mut window = Window::default();
    window.set_curves(["Curve 1", "Curve 2", "Curve 3"].map(str::to_owned));

    window.update(Message::SelectPreviousCurve);
    assert_eq!(window.selected_curve_index, Some(1));
    window.update(Message::SelectNextCurve);
    assert_eq!(window.selected_curve_index, Some(0));
    window.update(Message::SelectNextCurve);
    assert_eq!(window.selected_curve_index, Some(2));

    assert_eq!(CurveDirection::Previous.command_direction(), 1);
    assert_eq!(CurveDirection::Next.command_direction(), 0);
    assert_eq!(
        window.take_backend_commands(),
        vec![
            BackendCommand::CurveNavigation {
                command: CURVE_COMMAND_ID,
                direction: CurveDirection::Previous,
            },
            BackendCommand::CurveNavigation {
                command: CURVE_COMMAND_ID,
                direction: CurveDirection::Next,
            },
            BackendCommand::CurveNavigation {
                command: CURVE_COMMAND_ID,
                direction: CurveDirection::Next,
            },
        ]
    );
}

#[test]
fn cursor_handlers_synchronize_shared_state_for_each_selection() {
    let mut window = Window::default();

    window.update(Message::SelectCursor(CursorId::A));
    window.update(Message::ToggleSelectedCursor);
    assert!(window.cursor_enabled[CursorId::A.index()]);

    window.update(Message::SelectCursor(CursorId::B));
    assert!(!window.cursor_button_state.is_on());
    window.update(Message::ToggleSelectedCursor);
    assert!(window.cursor_enabled[CursorId::B.index()]);

    window.update(Message::SelectCursor(CursorId::A));
    assert!(window.cursor_button_state.is_on());
    assert_eq!(
        window.take_backend_commands(),
        vec![
            BackendCommand::CursorToggle {
                command: CURSOR_COMMAND_ID,
                cursor: Some(CursorId::A),
                enabled: true,
            },
            BackendCommand::CursorToggle {
                command: CURSOR_COMMAND_ID,
                cursor: Some(CursorId::B),
                enabled: true,
            },
        ]
    );
}

#[test]
fn cursor_toggle_without_a_selection_has_no_local_cursor_effect() {
    let mut window = Window::default();

    window.update(Message::ToggleSelectedCursor);

    assert_eq!(window.cursor_enabled, [false; 2]);
    assert_eq!(
        window.take_backend_commands(),
        vec![BackendCommand::CursorToggle {
            command: CURSOR_COMMAND_ID,
            cursor: None,
            enabled: true,
        }]
    );
}

#[test]
fn frequency_mode_switches_between_saved_value_pairs_and_repeated_state_is_noop() {
    let mut window = Window::default();
    window.set_frequency_values(
        FrequencyPair::new(10.0, 100.0),
        FrequencyPair::new(55.0, 90.0),
    );

    window.apply_frequency_mode_button(false);
    assert_eq!(
        window.frequency_representation,
        FrequencyRepresentation::StartStop
    );

    window.update(Message::ToggleFrequencyRepresentation);
    assert_eq!(
        window.frequency_representation,
        FrequencyRepresentation::CenterSpan
    );
    let displayed = window.displayed_frequencies();
    assert!((displayed.first - 55.0).abs() < f64::EPSILON);
    assert!((displayed.second - 90.0).abs() < f64::EPSILON);

    window.update(Message::ToggleFrequencyRepresentation);
    assert_eq!(
        window.frequency_representation,
        FrequencyRepresentation::StartStop
    );
}

#[test]
fn frequency_scale_always_applies_backend_state_and_refreshes_only_when_changed() {
    let mut window = Window::default();

    window.apply_frequency_scale_button(false);
    assert_eq!(window.plot_refresh_generation, 0);
    window.apply_frequency_scale_button(true);
    assert_eq!(window.plot_refresh_generation, 1);
    window.apply_frequency_scale_button(true);
    assert_eq!(window.plot_refresh_generation, 1);

    assert_eq!(window.frequency_scale, FrequencyScale::Logarithmic);
    assert_eq!(
        window.take_backend_commands(),
        vec![
            BackendCommand::FrequencyScale(FrequencyScale::Linear),
            BackendCommand::FrequencyScale(FrequencyScale::Logarithmic),
            BackendCommand::FrequencyScale(FrequencyScale::Logarithmic),
        ]
    );
}

#[test]
fn channel_handler_is_noop_without_selection_and_updates_selected_channel_traces() {
    let mut window = Window::default();

    window.apply_channel_on_button();
    assert!(window.take_backend_commands().is_empty());

    window.update(Message::OptionSelected(0, CHANNEL_OPTIONS[1]));
    window.update(Message::ToggleSelectedChannel);
    assert!(!window.channels[1].enabled);
    assert_eq!(window.channels[1].traces, ChannelTraceState::Detached);

    window.update(Message::ToggleSelectedChannel);
    assert!(window.channels[1].enabled);
    assert_eq!(window.channels[1].traces, ChannelTraceState::Attached);
    assert_eq!(
        window.take_backend_commands(),
        vec![
            BackendCommand::SelectChannel { channel_index: 1 },
            BackendCommand::ChannelEnabled {
                channel_index: 1,
                enabled: true,
            },
            BackendCommand::Coupling(Coupling::Dc),
            BackendCommand::ChannelEnabled {
                channel_index: 1,
                enabled: false,
            },
            BackendCommand::ChannelEnabled {
                channel_index: 1,
                enabled: true,
            },
        ]
    );
}

#[test]
fn amplitude_unit_cycles_modulo_two_and_accepts_backend_conversion() {
    let mut window = Window::default();
    window.update(Message::OptionSelected(0, CHANNEL_OPTIONS[0]));
    let _ = window.take_backend_commands();

    window.update(Message::CycleAmplitudeUnit);
    assert_eq!(window.amplitude_unit, AmplitudeUnit::Unit1);
    window.update(Message::AmplitudeConverted(2.5));
    assert!((window.amplitude_display_value - 2.5).abs() < f64::EPSILON);
    window.update(Message::CycleAmplitudeUnit);
    assert_eq!(window.amplitude_unit, AmplitudeUnit::Unit0);
    assert_eq!(AmplitudeUnit::Unit0.index(), 0);
    assert_eq!(AmplitudeUnit::Unit1.index(), 1);

    assert_eq!(
        window.take_backend_commands(),
        vec![
            BackendCommand::AmplitudeConversion {
                channel_index: Some(0),
                unit: AmplitudeUnit::Unit1,
            },
            BackendCommand::AmplitudeConversion {
                channel_index: Some(0),
                unit: AmplitudeUnit::Unit0,
            },
        ]
    );
}

#[test]
fn trigger_editor_changes_only_for_an_active_different_selector() {
    let mut window = Window::default();
    window.set_trigger_backend_data(
        TriggerEditorData::new(1.5, 2),
        TriggerEditorData::new(3.5, 4),
    );

    window.select_trigger_source_data(true);
    window.select_trigger_mode_data(false);
    assert!(window.take_backend_commands().is_empty());

    window.select_trigger_mode_data(true);
    assert_eq!(window.trigger_editor_kind, TriggerEditorKind::Mode);
    assert!((window.trigger_editor_data.primary - 1.5).abs() < f64::EPSILON);
    assert_eq!(window.trigger_editor_data.secondary, 2);
    window.select_trigger_mode_data(true);

    window.select_trigger_source_data(true);
    assert_eq!(window.trigger_editor_kind, TriggerEditorKind::Source);
    assert!((window.trigger_editor_data.primary - 3.5).abs() < f64::EPSILON);
    assert_eq!(window.trigger_editor_data.secondary, 4);
    assert_eq!(
        window.take_backend_commands(),
        vec![
            BackendCommand::TriggerEditor(TriggerEditorKind::Mode),
            BackendCommand::TriggerEditor(TriggerEditorKind::Source),
        ]
    );
}

#[test]
fn reference_unit_cycles_modulo_three_and_applies_source_power_transform() {
    let mut window = Window::default();
    window.set_reference_context(10.0, 4);

    window.update(Message::CycleReferenceUnit);
    assert_eq!(window.reference_unit, ReferenceUnit::Unit1);
    window.update(Message::ReferenceConverted(2.5));
    assert!((window.reference_display_value - 2.5).abs() < f64::EPSILON);

    window.update(Message::CycleReferenceUnit);
    assert_eq!(window.reference_unit, ReferenceUnit::Source);
    assert!((window.reference_display_value - 1.0).abs() < f64::EPSILON);
    assert!(window.reference_power_mode.is_on());

    window.update(Message::CycleReferenceUnit);
    assert_eq!(window.reference_unit, ReferenceUnit::Unit0);
    assert_eq!(window.reference_update_generation, 3);
    assert_eq!(ReferenceUnit::Unit0.index(), 0);
    assert_eq!(ReferenceUnit::Unit1.index(), 1);
    assert_eq!(ReferenceUnit::Source.index(), 2);
    assert_eq!(window.take_backend_commands().len(), 3);
}

#[test]
fn source_reference_keeps_the_untransformed_value_outside_power_modes() {
    let mut window = Window::default();
    window.set_reference_context(10.0, 3);

    window.cycle_reference_unit();
    window.cycle_reference_unit();

    assert_eq!(window.reference_unit, ReferenceUnit::Source);
    assert!((window.reference_display_value - 10.0).abs() < f64::EPSILON);
    assert!(!window.reference_power_mode.is_on());
}

#[test]
fn local_measurement_start_activates_progress_and_backend_acquisition() {
    let mut window = Window::default();

    window.update(Message::StartMeasurement);

    assert_eq!(window.measurement_state, MeasurementState::Active);
    assert!(window.progress_visible.is_on());
    assert!(!window.measurement_controls_enabled.is_on());
    assert!(window.source_acquisition_active.is_on());
    assert!(!window.stop_requested.is_on());
    assert_eq!(
        window.take_backend_commands(),
        vec![BackendCommand::StartMeasurement {
            command: START_MEASUREMENT_COMMAND_ID,
            route: AcquisitionRoute::Local,
        }]
    );
}

#[test]
fn non_local_measurement_routes_do_not_activate_local_progress_state() {
    for route in [AcquisitionRoute::NotReady, AcquisitionRoute::Remote] {
        let mut window = Window::default();
        window.set_acquisition_route(route);

        window.start_measurement();

        assert_eq!(window.measurement_state, MeasurementState::Idle);
        assert!(!window.progress_visible.is_on());
        assert!(window.measurement_controls_enabled.is_on());
        assert!(!window.source_acquisition_active.is_on());
        assert_eq!(
            window.take_backend_commands(),
            vec![BackendCommand::StartMeasurement {
                command: START_MEASUREMENT_COMMAND_ID,
                route,
            }]
        );
    }
}

#[test]
fn stop_request_is_always_recorded_but_only_active_measurement_calls_backend() {
    let mut window = Window::default();

    window.request_measurement_stop();

    assert!(window.stop_requested.is_on());
    assert_eq!(window.measurement_state, MeasurementState::Idle);
    assert!(window.take_backend_commands().is_empty());

    window.start_measurement();
    let _ = window.take_backend_commands();
    window.set_reference_context(0.0, 8);
    window.request_measurement_stop();

    assert_eq!(window.measurement_state, MeasurementState::StopRequested);
    assert!(!window.progress_visible.is_on());
    assert!(!window.source_acquisition_active.is_on());
    assert_eq!(
        window.take_backend_commands(),
        vec![BackendCommand::StopMeasurement]
    );
}

#[test]
fn mode_four_stop_preserves_source_when_backend_clear_condition_is_false() {
    let mut window = Window::default();
    window.start_measurement();
    let _ = window.take_backend_commands();
    window.set_reference_context(0.0, 4);
    window.set_source_stop_clear_allowed(false);

    window.request_measurement_stop();

    assert!(window.source_acquisition_active.is_on());
    assert_eq!(window.measurement_state, MeasurementState::StopRequested);
}

#[test]
fn measurement_finish_restores_controls_and_records_read_failure() {
    let mut window = Window::default();
    window.start_measurement();

    window.update(Message::MeasurementFinished(MeasurementOutcome::ReadFailed));

    assert_eq!(window.measurement_state, MeasurementState::Idle);
    assert!(!window.progress_visible.is_on());
    assert!(window.measurement_controls_enabled.is_on());
    assert!(!window.source_acquisition_active.is_on());
    assert_eq!(window.last_measurement_error, Some(READ_DATA_FAILED));

    window.finish_measurement(MeasurementOutcome::Completed);
    assert_eq!(window.last_measurement_error, None);
}

#[test]
fn data_load_only_dispatches_the_unresolved_virtual_operation() {
    let mut window = Window::default();

    window.update(Message::LoadData);

    assert_eq!(window.data_load_request_generation, 1);
    assert_eq!(
        window.take_backend_commands(),
        vec![BackendCommand::LoadData]
    );
}

#[test]
fn data_save_publishes_only_a_type_five_current_curve() {
    let mut window = Window::default();
    window.set_curve_export_context(4, Some("Curve 1".to_owned()));
    window.publish_current_curve();
    assert_eq!(window.current_curve.as_deref(), Some("Curve 1"));
    assert!(window.take_backend_commands().is_empty());

    window.set_curve_export_context(5, None);
    window.publish_current_curve();
    assert!(window.take_backend_commands().is_empty());

    window.set_curve_export_context(5, Some("Curve 2".to_owned()));
    window.update(Message::SaveData);

    assert_eq!(window.current_curve, None);
    assert_eq!(window.analysis_workspace_curve.as_deref(), Some("Curve 2"));
    assert_eq!(window.memory_curve_writer_count, 2);
    assert_eq!(
        window.take_backend_commands(),
        vec![BackendCommand::PublishCurve {
            curve_id: "Curve 2".to_owned(),
        }]
    );
}

#[test]
fn source_control_is_noop_when_unavailable_and_selects_supported_modes() {
    let mut window = Window::default();

    window.update(Message::OpenSourceControl);
    assert!(!window.source_window_visible.is_on());
    assert!(window.take_backend_commands().is_empty());

    window.set_source_window_available(true);
    window.set_reference_context(0.0, 4);
    window.open_source_control();
    assert!(window.source_window_visible.is_on());
    assert_eq!(window.source_window_selected_mode, Some(4));

    window.set_reference_context(0.0, 3);
    window.open_source_control();
    assert_eq!(window.source_window_selected_mode, None);
    assert_eq!(
        window.take_backend_commands(),
        vec![
            BackendCommand::ShowSourceControl { analyzer_mode: 4 },
            BackendCommand::ShowSourceControl { analyzer_mode: 3 },
        ]
    );
}

#[test]
fn close_query_blocks_application_exit_until_the_instrument_allows_close() {
    let mut window = Window::default();

    assert!(!window.query_close(true, true));
    assert_eq!(window.close_warning, Some(CLOSE_WARNING));
    assert!(window.query_close(true, false));
    assert_eq!(window.close_warning, None);
    assert!(window.query_close(false, true));
}

#[test]
fn trigger_source_and_level_controls_preserve_the_recovered_backend_routes() {
    let mut window = Window {
        trigger_source_uses_alternate_backend: ToggleState::On,
        trigger_editor_data: TriggerEditorData::new(10.0, 0),
        trigger_level_text: String::from("12.5"),
        ..Window::default()
    };

    window.select_trigger_source(1);
    window.decrease_trigger_level();
    assert!((window.trigger_editor_data.primary - 9.0).abs() < f64::EPSILON);
    assert_eq!(
        window.commit_trigger_level_on_exit(),
        InputCommitResult::Committed
    );
    assert!((window.trigger_editor_data.primary - 9.0).abs() < f64::EPSILON);

    window.trigger_level_text = String::from("12.5");
    assert_eq!(
        window.commit_trigger_level_on_exit(),
        InputCommitResult::Committed
    );
    assert!((window.trigger_editor_data.primary - 12.5).abs() < f64::EPSILON);
    window.increase_trigger_level();
    assert!((window.trigger_editor_data.primary - 20.0).abs() < f64::EPSILON);
    assert_eq!(
        window.take_backend_commands(),
        vec![
            BackendCommand::TriggerSource {
                index: 1,
                alternate_backend: true,
            },
            BackendCommand::TriggerLevel(LevelAction::Decrease),
            BackendCommand::TriggerLevel(LevelAction::Commit),
            BackendCommand::TriggerLevel(LevelAction::Commit),
            BackendCommand::TriggerLevel(LevelAction::Increase),
        ]
    );
}

#[test]
fn first_show_selects_mode_specific_groups_and_measurement_window() {
    let mut window = Window::create_form(8);

    window.show_form();
    window.select_measurement_window(2);

    assert!(window.shown.is_on());
    assert!(!window.first_show_pending.is_on());
    assert!(!window.source_group_visible.is_on());
    assert!(window.reference_group_visible.is_on());
    assert!(!window.alternate_group_visible.is_on());
    assert_eq!(window.measurement_window_index, Some(2));
    assert_eq!(
        window.take_backend_commands(),
        vec![
            BackendCommand::RefreshShownLayout,
            BackendCommand::MeasurementWindow(2),
        ]
    );
}

#[test]
fn reference_level_handlers_ignore_source_mode_and_restore_invalid_text() {
    let mut window = Window {
        reference_display_value: 10.0,
        reference_level_text: String::from("invalid"),
        ..Window::default()
    };

    assert_eq!(
        window.commit_reference_level_on_exit(),
        InputCommitResult::Invalid
    );
    assert_eq!(window.reference_level_text, "10");
    window.decrease_reference_level();
    assert!((window.reference_display_value - 9.0).abs() < f64::EPSILON);

    window.reference_unit = ReferenceUnit::Source;
    window.increase_reference_level();
    assert!((window.reference_display_value - 9.0).abs() < f64::EPSILON);
    assert_eq!(
        window.take_backend_commands(),
        vec![BackendCommand::ReferenceLevel(LevelAction::Decrease)]
    );
}

#[test]
fn resize_policy_keeps_the_recovered_minimum_width_and_aspect_relation() {
    let mut window = Window {
        resize_policy: ResizePolicy {
            current_width: 800,
            reference_width: 900,
            layout_top: 600,
            plot_top: 100,
            preserve_aspect: true,
        },
        ..Window::default()
    };

    let decision = window.can_resize(
        ResizeRequest {
            width: 300,
            height: 1_200,
        },
        900,
    );

    assert!(decision.allowed);
    assert_eq!(decision.request.width, 600);
    assert_eq!(decision.request.height, 567);
    window.resize_form(decision.request);
    assert_eq!(window.resize_generation, 1);
    assert_eq!(
        window.take_backend_commands(),
        vec![BackendCommand::ResizeLayout(decision.request)]
    );
}

#[test]
fn surface_and_hide_wrappers_preserve_event_order() {
    let mut window = Window {
        shown: ToggleState::On,
        ..Window::default()
    };

    window.surface_double_click();
    window.surface_mouse_down();
    window.surface_mouse_move();
    window.surface_mouse_up();
    window.hide_form();

    assert!(!window.shown.is_on());
    assert_eq!(window.surface_pointer_generation, 4);
    assert_eq!(
        window.surface_pointer_action,
        Some(SurfacePointerAction::Up)
    );
    assert_eq!(
        window.take_backend_commands(),
        vec![
            BackendCommand::SurfacePointer(SurfacePointerAction::DoubleClick),
            BackendCommand::SurfacePointer(SurfacePointerAction::Down),
            BackendCommand::SurfacePointer(SurfacePointerAction::Move),
            BackendCommand::SurfacePointer(SurfacePointerAction::Up),
        ]
    );
}
