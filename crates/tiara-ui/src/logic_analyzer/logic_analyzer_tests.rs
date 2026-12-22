use super::*;
use tiara_core::logic_analyzer::{
    AnalyzerChannel, ChannelGroup, DIGITAL_CURVE_TYPE, DigitalTrace, TriggerPattern,
};

#[test]
fn update_routes_each_basic_analyzer_message() {
    let mut window = Window::default();
    window.update(Message::TextChanged(0, "value".to_owned()));
    window.update(Message::TextChanged(usize::MAX, "ignored".to_owned()));
    window.update(Message::OptionSelected(0, "option"));
    window.update(Message::OptionSelected(usize::MAX, "ignored"));
    window.update(Message::Toggle(0, true));
    window.update(Message::Toggle(usize::MAX, true));
    window.update(Message::Action(UiAction::LoadData));
    window.update(Message::NoOp);
    assert_eq!(window.take_action(), Some(UiAction::LoadData));
}

#[derive(Default)]
struct View {
    channel_refreshes: usize,
    display_refreshes: usize,
    vertical_redraws: usize,
    horizontal_scrolls: Vec<HorizontalDirection>,
}

impl AnalyzerViewAdapter for View {
    fn refresh_channels(&mut self, _model: &AnalyzerModel) {
        self.channel_refreshes += 1;
    }

    fn refresh_display(&mut self, _model: &AnalyzerModel) {
        self.display_refreshes += 1;
    }

    fn redraw_vertical_axis(&mut self, _window: AxisWindow) {
        self.vertical_redraws += 1;
    }

    fn scroll_horizontal(&mut self, direction: HorizontalDirection) {
        self.horizontal_scrolls.push(direction);
    }
}

struct Exchange(Option<DigitalCurve>);

impl CurveExchange for Exchange {
    fn load_shared_curve(&mut self) -> Option<DigitalCurve> {
        self.0.take()
    }
}

#[derive(Default)]
struct Publisher(Vec<DigitalCurve>);

impl DigitalResultPublisher for Publisher {
    fn publish_digital_transient(&mut self, curve: DigitalCurve) {
        self.0.push(curve);
    }
}

struct Engine;

impl AnalyzerEngine for Engine {
    fn trigger_choices(&self, editor: TriggerChoiceEditor) -> (Vec<String>, usize) {
        (vec![format!("{editor:?}")], 0)
    }

    fn trigger_value(&self, editor: TriggerValueEditor) -> f64 {
        match editor {
            TriggerValueEditor::Delay => 1.5,
            TriggerValueEditor::Position => 2.5,
        }
    }

    fn measurement_choices(&self, editor: MeasurementChoiceEditor) -> (Vec<String>, usize) {
        (vec![format!("{editor:?}")], 0)
    }

    fn integer_value(&self, editor: MeasurementValueEditor) -> i64 {
        match editor {
            MeasurementValueEditor::Length => 32,
            MeasurementValueEditor::Timeout => 100,
            MeasurementValueEditor::Period => 0,
        }
    }

    fn validate_command(&mut self) -> Result<(), AcquisitionError> {
        Ok(())
    }

    fn validate_circuit(&mut self) -> Result<(), AcquisitionError> {
        Ok(())
    }

    fn run(&mut self, _model: &AnalyzerModel) -> Result<DigitalCurve, AcquisitionError> {
        Ok(curve())
    }

    fn stop(&mut self) {}
}

fn curve() -> DigitalCurve {
    DigitalCurve {
        curve_type: DIGITAL_CURVE_TYPE,
        traces: vec![DigitalTrace {
            active: true,
            name: "D0".to_owned(),
            color: 7,
            lower_bound: -1.0,
            upper_bound: 3.0,
        }],
    }
}

fn window() -> Window {
    let mut model = AnalyzerModel::new(
        1,
        vec![AnalyzerChannel {
            enabled: true,
            name: "D0".to_owned(),
            color: 7,
            active_index: 0,
        }],
        vec![ChannelGroup {
            label: "bus".to_owned(),
            first_channel: 0,
            last_channel: 0,
            enabled: true,
            patterns: vec![
                TriggerPattern::default_for_width(1),
                TriggerPattern::default_for_width(1),
            ],
        }],
        HorizontalBounds {
            left: 0.0,
            right: 1.0,
        },
    );
    model.select_group(Some(0));
    model.select_pattern_group(Some(0));
    model.select_pattern(Some(0));
    Window::with_model(model)
}

#[test]
fn curve_load_and_publish_apply_type_and_numbering_contracts() {
    let mut window = window();
    let mut exchange = Exchange(Some(curve()));
    let mut view = View::default();
    assert!(window.load_shared_curve(&mut exchange, &mut view));
    assert_eq!((view.channel_refreshes, view.display_refreshes), (1, 1));

    let mut publisher = Publisher::default();
    assert!(window.publish_current_curve(&mut publisher));
    assert_eq!(publisher.0[0].traces[0].name, "1.D0");
}

#[test]
fn form_create_selects_runtime_backend_and_stops_on_an_unknown_code() {
    let virtual_steps = Window::form_create(0);
    assert_eq!(
        &virtual_steps[..4],
        &[
            LogicAnalyzerCreateStep::LoadIcon(ICON_RESOURCE),
            LogicAnalyzerCreateStep::InitializeInheritedWindow,
            LogicAnalyzerCreateStep::InitializeInstrumentBase { mode: 5 },
            LogicAnalyzerCreateStep::ConstructVirtualBackend,
        ]
    );
    assert!(virtual_steps.contains(&LogicAnalyzerCreateStep::SetCursorControlsEnabled(false)));
    assert_eq!(
        virtual_steps.last(),
        Some(&LogicAnalyzerCreateStep::SetHelpContext(2001))
    );

    let hardware_steps = Window::form_create(1);
    assert_eq!(
        &hardware_steps[3..5],
        &[
            LogicAnalyzerCreateStep::ConstructHardwareBackend,
            LogicAnalyzerCreateStep::InitializeHardwareBackend,
        ]
    );
    assert!(hardware_steps.contains(&LogicAnalyzerCreateStep::SetCursorControlsEnabled(true)));

    assert_eq!(
        Window::form_create(2),
        vec![
            LogicAnalyzerCreateStep::LoadIcon(ICON_RESOURCE),
            LogicAnalyzerCreateStep::InitializeInheritedWindow,
            LogicAnalyzerCreateStep::InitializeInstrumentBase { mode: 5 },
        ]
    );
}

#[test]
fn close_frees_an_idle_analyzer_and_defers_a_running_analyzer() {
    assert_eq!(Window::request_close(false), CloseDisposition::Free);
    assert_eq!(
        Window::request_close(true),
        CloseDisposition::VetoAndStop {
            action: UiAction::Stop,
            retry_after_stop: true,
        }
    );
}

#[test]
fn close_query_vetoes_only_a_blocked_application_exit() {
    assert_eq!(
        Window::form_close_query(CloseQueryRequest {
            application_exit_active: false,
            instrument_close_blocked: true,
        }),
        CloseQueryResult {
            can_close: true,
            warning: None,
        }
    );
    assert_eq!(
        Window::form_close_query(CloseQueryRequest {
            application_exit_active: true,
            instrument_close_blocked: false,
        }),
        CloseQueryResult {
            can_close: true,
            warning: None,
        }
    );
    assert_eq!(
        Window::form_close_query(CloseQueryRequest {
            application_exit_active: true,
            instrument_close_blocked: true,
        }),
        CloseQueryResult {
            can_close: false,
            warning: Some(CLOSE_WARNING),
        }
    );
}

#[test]
fn hide_clears_only_the_instrument_visibility_flag() {
    assert_eq!(Window::form_hidden(), UiAction::SetInstrumentVisible(false));
}

#[test]
fn can_resize_delegates_to_the_shared_instrument_constraints() {
    assert_eq!(
        Window::form_can_resize(),
        UiAction::ApplySharedResizeConstraints
    );
}

#[test]
fn display_double_click_delegates_to_the_shared_surface_coordinator() {
    assert_eq!(
        Window::screen_double_clicked(),
        UiAction::DisplaySurface(DisplaySurfaceEvent::DoubleClick)
    );
}

#[test]
fn display_mouse_down_delegates_to_the_shared_surface_coordinator() {
    assert_eq!(
        Window::screen_mouse_pressed(),
        UiAction::DisplaySurface(DisplaySurfaceEvent::MouseDown)
    );
}

#[test]
fn display_mouse_move_delegates_to_the_shared_surface_coordinator() {
    assert_eq!(
        Window::screen_mouse_moved(),
        UiAction::DisplaySurface(DisplaySurfaceEvent::MouseMove)
    );
}

#[test]
fn display_mouse_up_preserves_cursor_order_and_synchronization_policy() {
    assert_eq!(
        Window::screen_mouse_released(),
        UiAction::DisplaySurface(DisplaySurfaceEvent::MouseUp {
            constrained_mode: 4,
            order_constraint: CursorOrderConstraint::CursorBAfterAByOnePeriod,
            synchronize_cursors: true,
        })
    );
}

#[test]
fn destroy_releases_an_existing_backend_before_inherited_cleanup() {
    assert_eq!(
        Window::form_destroy(true),
        vec![
            LogicAnalyzerDestroyStep::ShutdownBackend,
            LogicAnalyzerDestroyStep::ReleaseBackend,
            LogicAnalyzerDestroyStep::DestroyInheritedWindow,
        ]
    );
    assert_eq!(
        Window::form_destroy(false),
        vec![LogicAnalyzerDestroyStep::DestroyInheritedWindow]
    );
}

#[test]
fn form_show_rebuilds_trace_links_and_runs_the_refresh_pipeline() {
    let state = Window::form_show(LogicAnalyzerShowConfiguration {
        trace_count: 3,
        reference_duration: 12.0,
        sample_count: 4,
        clock_period: 0.25,
        measurement_length: 32,
        timeout: 100,
    });

    assert_eq!(
        state.trace_links,
        vec![
            LogicAnalyzerTraceLink {
                index: 0,
                previous_index: None,
            },
            LogicAnalyzerTraceLink {
                index: 1,
                previous_index: Some(0),
            },
            LogicAnalyzerTraceLink {
                index: 2,
                previous_index: Some(1),
            },
        ]
    );
    assert_eq!(state.selected_trace, Some(0));
    assert!((state.sample_interval - 3.0).abs() <= f64::EPSILON);
    assert!((state.clock_period - 0.25).abs() <= f64::EPSILON);
    assert_eq!(state.measurement_length, 32);
    assert_eq!(state.timeout, 100);
    assert_eq!((state.group_selection, state.transient_state), (0, 0));
    assert_eq!(
        state.refresh_steps,
        vec![
            LogicAnalyzerShowRefreshStep::RefreshTriggerBounds,
            LogicAnalyzerShowRefreshStep::SynchronizeDisplayBounds,
            LogicAnalyzerShowRefreshStep::RebuildTraceData,
            LogicAnalyzerShowRefreshStep::ReindexActiveChannels,
            LogicAnalyzerShowRefreshStep::ValidateChannelLayout,
            LogicAnalyzerShowRefreshStep::ShowInheritedWindow,
        ]
    );
}

#[test]
fn form_show_leaves_trace_selection_empty_and_preserves_zero_division() {
    let state = Window::form_show(LogicAnalyzerShowConfiguration {
        trace_count: 0,
        reference_duration: 1.0,
        sample_count: 0,
        clock_period: 0.0,
        measurement_length: 0,
        timeout: 0,
    });

    assert!(state.trace_links.is_empty());
    assert_eq!(state.selected_trace, None);
    assert!(state.sample_interval.is_infinite());
}

#[test]
fn paint_adapter_builds_the_declarative_logic_analyzer_surface() {
    drop(Window::display_surface());
}

#[test]
fn acquisition_and_stop_preserve_the_recovered_lifecycle() {
    let mut window = window();
    let mut engine = Engine;
    let mut view = View::default();
    assert_eq!(
        window.run_acquisition(&mut engine, &mut view),
        AcquisitionOutcome::Completed
    );
    assert_eq!(window.model().status(), 0);
    assert!(window.start_click());
    window.stop_click(&mut engine);
    assert_eq!(
        window.model().lifecycle(),
        AcquisitionLifecycle::StopRequested
    );
    assert_eq!(window.model().status(), 2);
}

#[test]
fn scroll_and_coordinate_controls_are_guarded() {
    let mut window = window();
    let mut view = View::default();
    window.set_vertical_axis(AxisWindow {
        start: 0,
        visible_count: 1,
        active_axis_count: 2,
    });
    assert!(!window.scroll_up(&mut view));
    assert!(window.scroll_down(&mut view));
    assert!(!window.scroll_left(&mut view));
    window.show_right_bound();
    assert_eq!(window.coordinate_text(), "1");
}

#[test]
fn coordinate_steps_select_the_shared_direction_operations() {
    assert_eq!(
        Window::coordinate_step_down(),
        UiAction::StepCoordinate(CoordinateStepDirection::Decrease)
    );
    assert_eq!(
        Window::coordinate_step_up(),
        UiAction::StepCoordinate(CoordinateStepDirection::Increase)
    );
}

#[test]
fn coordinate_enter_submits_a_committed_typed_edit() {
    assert_eq!(Window::coordinate_key_pressed('x'), None);
    assert_eq!(
        Window::coordinate_key_pressed('\r'),
        Some(UiAction::ApplyTypedCoordinateEdit { commit: true })
    );
}

#[test]
fn coordinate_exit_forces_the_same_commit_as_enter() {
    assert_eq!(
        Window::coordinate_exited(),
        Window::coordinate_key_pressed('\r')
    );
}

#[test]
fn coordinate_error_restores_left_by_default_and_explicit_right() {
    let mut window = window();

    window.coordinate_text = "bad".to_owned();
    Window::coordinate_error(&mut window);
    assert_eq!(window.coordinate_text(), "0");

    window.show_right_bound();
    window.coordinate_text = "bad".to_owned();
    window.coordinate_error();
    assert_eq!(window.coordinate_text(), "1");
}

#[test]
fn coordinate_step_end_only_arms_the_commit_flag() {
    let mut window = window();

    assert!(!window.coordinate_commit_pending);
    Window::coordinate_step_ended(&mut window);
    assert!(window.coordinate_commit_pending);
    assert_eq!(window.coordinate_text(), "");
}

#[test]
fn pattern_group_change_selects_the_first_pattern_and_rejects_missing_groups() {
    let mut window = window();

    assert!(!window.pattern_group_changed(None));
    assert!(!window.pattern_group_changed(Some(1)));
    assert!(Window::pattern_group_changed(&mut window, Some(0)));
    assert_eq!(window.pattern_text(), "1.[ X]");
}

#[test]
fn pattern_selection_copies_valid_text_and_clears_only_for_no_selection() {
    let mut window = window();

    assert!(window.pattern_selection_changed(Some(PatternEditSelection {
        index: 1,
        text: "2.[ 1]".to_owned(),
    })));
    assert_eq!(window.pattern_text(), "2.[ 1]");

    assert!(!window.pattern_selection_changed(None));
    assert_eq!(window.pattern_text(), "");
    assert!(window.insert_pattern());
}

#[test]
fn pattern_key_press_replaces_only_analyzer_symbols_and_updates_the_model() {
    let mut window = window();
    assert!(window.pattern_group_changed(Some(0)));

    assert!(Window::pattern_key_pressed(&mut window, '0'));
    assert_eq!(window.pattern_text(), "1.[ 0]");
    assert_eq!(window.model().groups()[0].patterns[0].markers, vec!['0']);

    assert!(!window.pattern_key_pressed('Z'));
    window.pattern_cursor = 4;
    assert!(window.pattern_key_pressed('x'));
    assert_eq!(window.pattern_text(), "1.[ X]");
    assert!(!window.pattern_key_pressed('\r'));
    assert_eq!(window.pattern_text(), "1.[ X]");
}

#[test]
fn group_label_enter_commits_and_runs_analyzer_refresh_in_order() {
    let mut window = window();
    window.update(Message::TextChanged(0, "Inputs".to_owned()));

    assert_eq!(window.group_label_key_pressed('x'), None);
    assert_eq!(
        Window::group_label_key_pressed(&window, '\r'),
        Some(UiAction::CommitGroupLabel {
            label: "Inputs".to_owned(),
            follow_up: [
                GroupLabelCommitStep::CopyPatternGroups,
                GroupLabelCommitStep::SelectFirstPatternGroup,
                GroupLabelCommitStep::RefreshPatternView,
                GroupLabelCommitStep::ReindexEnabledChannels,
                GroupLabelCommitStep::ApplyEnabledChannels,
            ],
        })
    );
}

#[test]
fn group_label_exit_uses_the_enter_commit_path() {
    let mut window = window();
    window.update(Message::TextChanged(0, "Bus".to_owned()));

    assert_eq!(
        window.group_label_exited(),
        window.group_label_key_pressed('\r')
    );
}

#[test]
fn channel_label_enter_commits_only_for_the_active_channel() {
    let request = |key, edited_channel_index, active_channel_index| ChannelLabelKeyRequest {
        key,
        edited_channel_index,
        active_channel_index,
        text: "Clock".to_owned(),
    };

    assert_eq!(Window::channel_edit_key_pressed(request('x', 2, 2)), None);
    assert_eq!(
        Window::channel_edit_key_pressed(request('\r', 2, 1)),
        Some(UiAction::HandleChannelLabelKey {
            consumed: true,
            committed_label: None,
        })
    );
    assert_eq!(
        Window::channel_edit_key_pressed(request('\r', 2, 2)),
        Some(UiAction::HandleChannelLabelKey {
            consumed: true,
            committed_label: Some("Clock".to_owned()),
        })
    );
}

#[test]
fn channel_change_ignores_none_and_delegates_a_valid_index() {
    assert_eq!(Window::channel_box_changed(None), None);
    assert_eq!(
        Window::channel_box_changed(Some(3)),
        Some(UiAction::SynchronizeChannelSelection(3))
    );
}

#[test]
fn channel_group_change_ignores_none_and_synchronizes_a_selection() {
    let mut window = window();
    window.model.select_group(None);

    assert_eq!(window.group_label_box_changed(None), None);
    assert_eq!(
        window.group_label_box_changed(Some(0)),
        Some(UiAction::SelectChannelGroup {
            index: 0,
            synchronize: [
                ChannelGroupSelectionStep::LoadChannelRange,
                ChannelGroupSelectionStep::SelectEndpointChannel,
                ChannelGroupSelectionStep::RefreshSelectedChannel,
                ChannelGroupSelectionStep::LoadEnabledState,
                ChannelGroupSelectionStep::LoadGroupLabel,
            ],
        })
    );
    assert!(window.select_group_to_endpoint());
    assert_eq!(window.values[2], "0");
}

#[test]
fn pattern_key_down_preserves_the_formatted_prefix_and_closing_delimiter() {
    use iced::keyboard::key::Named;

    assert_eq!(
        Window::pattern_key_down(Key::Named(Named::ArrowLeft), Modifiers::SHIFT),
        UiAction::ConstrainPatternEditor {
            key: Key::Named(Named::ArrowLeft),
            modifiers: Modifiers::SHIFT,
            editable_region: PatternEditableRegion {
                protected_prefix: 3,
                protected_suffix: 1,
            },
        }
    );
}

#[test]
fn pattern_group_drop_down_refreshes_only_a_selected_model_group() {
    let window = window();

    assert_eq!(window.pattern_group_drop_down(None), None);
    assert_eq!(window.pattern_group_drop_down(Some(1)), None);
    assert_eq!(
        window.pattern_group_drop_down(Some(0)),
        Some(UiAction::RefreshPatternGroupFromBackend(0))
    );
}

#[test]
fn cursor_a_left_press_selects_the_left_bound_and_starts_move() {
    assert_eq!(
        Window::move_a_cursor_left_started(),
        UiAction::BeginCursorMove {
            cursor: CursorMarker::A,
            direction: CursorMoveDirection::Left,
            start_bound: CursorMoveStartBound::VisibleLeft,
        }
    );
}

#[test]
fn cursor_b_left_press_selects_the_visible_left_bound_and_starts_move() {
    assert_eq!(
        Window::move_b_cursor_left_started(),
        UiAction::BeginCursorMove {
            cursor: CursorMarker::B,
            direction: CursorMoveDirection::Left,
            start_bound: CursorMoveStartBound::VisibleLeft,
        }
    );
}

#[test]
fn cursor_a_left_release_ends_move_without_an_order_constraint() {
    assert_eq!(
        Window::move_a_cursor_left_ended(),
        UiAction::EndCursorMove {
            cursor: CursorMarker::A,
            direction: CursorMoveDirection::Left,
            order_constraint: None,
        }
    );
}

#[test]
fn cursor_b_left_release_ends_move_without_an_order_constraint() {
    assert_eq!(
        Window::move_b_cursor_left_ended(),
        UiAction::EndCursorMove {
            cursor: CursorMarker::B,
            direction: CursorMoveDirection::Left,
            order_constraint: None,
        }
    );
}

#[test]
fn cursor_a_right_press_selects_the_right_bound_and_starts_move() {
    assert_eq!(
        Window::move_a_cursor_right_started(),
        UiAction::BeginCursorMove {
            cursor: CursorMarker::A,
            direction: CursorMoveDirection::Right,
            start_bound: CursorMoveStartBound::VisibleRight,
        }
    );
}

#[test]
fn cursor_b_right_press_selects_the_right_bound_and_starts_move() {
    assert_eq!(
        Window::move_b_cursor_right_started(),
        UiAction::BeginCursorMove {
            cursor: CursorMarker::B,
            direction: CursorMoveDirection::Right,
            start_bound: CursorMoveStartBound::VisibleRight,
        }
    );
}

#[test]
fn cursor_b_right_release_ends_move_without_an_order_constraint() {
    assert_eq!(
        Window::move_b_cursor_right_ended(),
        UiAction::EndCursorMove {
            cursor: CursorMarker::B,
            direction: CursorMoveDirection::Right,
            order_constraint: None,
        }
    );
}

#[test]
fn cursor_a_right_release_keeps_cursor_b_one_period_after_cursor_a() {
    assert_eq!(
        Window::move_a_cursor_right_ended(),
        UiAction::EndCursorMove {
            cursor: CursorMarker::A,
            direction: CursorMoveDirection::Right,
            order_constraint: Some(CursorOrderConstraint::CursorBAfterAByOnePeriod),
        }
    );
}

#[test]
fn resize_uses_the_shared_instrument_window_layout_policy() {
    assert_eq!(
        Window::form_resized(),
        UiAction::ResizeLayout(LogicAnalyzerResizePolicy {
            run_base_layout: true,
            scroll_scale_factor: 4,
            default_display_inset: 24,
            preserve_panel_height_in_compact_mode: true,
            panel_height_scale_tenths: 24,
            reference_height_scale_tenths: 3,
        })
    );
}

#[test]
fn editor_switches_are_paired_and_engine_backed() {
    let mut window = window();
    let engine = Engine;
    assert!(window.trigger_mode_click(&engine));
    assert!(!window.trigger_mode_click(&engine));
    assert!(window.trigger_source_click(&engine));
    assert!(window.trigger_delay_click(&engine));
    assert!((window.trigger_numeric_value() - 1.5).abs() <= f64::EPSILON);
    assert!(window.trigger_position_click(&engine));
    assert!((window.trigger_numeric_value() - 2.5).abs() <= f64::EPSILON);
    assert!(window.threshold_click(&engine));
    assert!(window.clock_source_click(&engine));
    window.select_length_editor(&engine);
    assert_eq!(window.integer_value, 32);
    window.select_timeout_editor(&engine);
    assert_eq!(window.integer_value, 100);
}

#[test]
fn clock_period_steps_route_to_each_active_measurement_editor() {
    let mut window = window();
    let engine = Engine;

    assert_eq!(
        window.clock_period_step_down(),
        UiAction::StepMeasurementValue {
            target: MeasurementValueEditor::Period,
            direction: MeasurementStepDirection::Decrease,
        }
    );
    window.select_length_editor(&engine);
    assert_eq!(
        window.clock_period_step_up(),
        UiAction::StepMeasurementValue {
            target: MeasurementValueEditor::Length,
            direction: MeasurementStepDirection::Increase,
        }
    );
    window.select_timeout_editor(&engine);
    assert_eq!(
        window.clock_period_step_down(),
        UiAction::StepMeasurementValue {
            target: MeasurementValueEditor::Timeout,
            direction: MeasurementStepDirection::Decrease,
        }
    );
}

#[test]
fn trace_type_change_only_applies_the_recovered_second_selection_codes() {
    assert_eq!(Window::trace_type_changed(None), None);
    assert_eq!(Window::trace_type_changed(Some(0)), None);
    assert_eq!(
        Window::trace_type_changed(Some(1)),
        Some(UiAction::ApplyTraceTypeSelection {
            trace_type_code: 10,
            display_mode_code: 2,
        })
    );
}

#[test]
fn clock_period_enter_submits_the_typed_edit_and_other_keys_do_not() {
    assert_eq!(Window::clock_period_key_pressed('x'), None);
    assert_eq!(
        Window::clock_period_key_pressed('\r'),
        Some(UiAction::ApplyClockPeriodEdit)
    );
}

#[test]
fn clock_period_exit_forces_the_same_typed_edit_as_enter() {
    assert_eq!(
        Window::clock_period_exited(),
        Window::clock_period_key_pressed('\r')
    );
    assert_eq!(
        Window::clock_period_exited(),
        Some(UiAction::ApplyClockPeriodEdit)
    );
}

#[test]
fn clock_period_error_requests_the_last_accepted_value_for_display() {
    assert_eq!(
        Window::clock_period_error(),
        UiAction::RestoreClockPeriodEditorValue
    );
}

#[test]
fn measurement_length_enter_submits_only_the_active_integer_editor() {
    let mut window = window();
    let engine = Engine;

    assert_eq!(window.measurement_length_key_pressed('\r'), None);
    window.select_length_editor(&engine);
    assert_eq!(window.measurement_length_key_pressed('x'), None);
    assert_eq!(
        window.measurement_length_key_pressed('\r'),
        Some(UiAction::ApplyIntegerMeasurementEdit(
            MeasurementValueEditor::Length
        ))
    );
    window.select_timeout_editor(&engine);
    assert_eq!(
        window.measurement_length_key_pressed('\r'),
        Some(UiAction::ApplyIntegerMeasurementEdit(
            MeasurementValueEditor::Timeout
        ))
    );
}

#[test]
fn measurement_length_exit_reuses_the_guarded_enter_path() {
    let mut window = window();
    let engine = Engine;

    assert_eq!(window.measurement_length_exited(), None);
    window.select_length_editor(&engine);
    assert_eq!(
        window.measurement_length_exited(),
        window.measurement_length_key_pressed('\r')
    );
    assert_eq!(
        window.measurement_length_exited(),
        Some(UiAction::ApplyIntegerMeasurementEdit(
            MeasurementValueEditor::Length
        ))
    );
}

#[test]
fn measurement_length_error_restores_only_the_active_integer_editor() {
    let mut window = window();
    let engine = Engine;

    assert_eq!(window.measurement_length_error(), None);
    window.select_length_editor(&engine);
    assert_eq!(
        window.measurement_length_error(),
        Some(UiAction::RestoreIntegerMeasurementEditorValue(
            MeasurementValueEditor::Length
        ))
    );
    window.select_timeout_editor(&engine);
    assert_eq!(
        window.measurement_length_error(),
        Some(UiAction::RestoreIntegerMeasurementEditorValue(
            MeasurementValueEditor::Timeout
        ))
    );
}

#[test]
fn clock_threshold_change_preserves_direct_guarded_and_scaled_paths() {
    assert!(Window::clock_and_threshold_changed(None, ClockThresholdUpdateMode::Direct).is_empty());
    assert_eq!(
        Window::clock_and_threshold_changed(Some(1), ClockThresholdUpdateMode::Direct),
        vec![ClockThresholdChangeStep::SetSelection(1)]
    );
    assert!(
        Window::clock_and_threshold_changed(
            Some(0),
            ClockThresholdUpdateMode::Synchronized {
                current_selection: 0,
                clock_period: 0.25,
            },
        )
        .is_empty()
    );
    assert_eq!(
        Window::clock_and_threshold_changed(
            Some(1),
            ClockThresholdUpdateMode::Synchronized {
                current_selection: 0,
                clock_period: 0.25,
            },
        ),
        vec![
            ClockThresholdChangeStep::SetSelection(1),
            ClockThresholdChangeStep::RefreshInputBindings {
                group_code: 2,
                state: false,
                invalidate: true,
            },
            ClockThresholdChangeStep::RescaleDisplay {
                factor: 4.0,
                reference: 1.0,
            },
            ClockThresholdChangeStep::InvalidateDisplay,
        ]
    );
    assert!(matches!(
        Window::clock_and_threshold_changed(
            Some(0),
            ClockThresholdUpdateMode::Synchronized {
                current_selection: 1,
                clock_period: 0.25,
            },
        )[2],
        ClockThresholdChangeStep::RescaleDisplay {
            factor: 0.25,
            reference: 0.25,
        }
    ));
}

#[test]
fn trigger_source_mode_forwards_selection_and_updates_owned_controls() {
    assert!(
        Window::trigger_source_mode_changed(
            None,
            TriggerSourceModeUpdateMode::SelectionAndControls,
        )
        .is_empty()
    );
    assert_eq!(
        Window::trigger_source_mode_changed(
            Some(0),
            TriggerSourceModeUpdateMode::SelectionAndControls,
        ),
        vec![
            TriggerSourceModeChangeStep::SetSelection(0),
            TriggerSourceModeChangeStep::SetDelayAndPositionEnabled(false),
        ]
    );
    assert_eq!(
        Window::trigger_source_mode_changed(
            Some(1),
            TriggerSourceModeUpdateMode::SelectionAndControls,
        ),
        vec![
            TriggerSourceModeChangeStep::SetSelection(1),
            TriggerSourceModeChangeStep::SetDelayAndPositionEnabled(true),
        ]
    );
    assert_eq!(
        Window::trigger_source_mode_changed(Some(1), TriggerSourceModeUpdateMode::SelectionOnly,),
        vec![TriggerSourceModeChangeStep::SetSelection(1)]
    );
}

#[test]
fn trigger_position_error_restores_from_the_runtime_selected_source() {
    assert_eq!(
        Window::trigger_position_error(false),
        UiAction::RestoreTriggerPosition(TriggerPositionValueSource::Primary)
    );
    assert_eq!(
        Window::trigger_position_error(true),
        UiAction::RestoreTriggerPosition(TriggerPositionValueSource::Alternate)
    );
}

#[test]
fn trigger_position_enter_submits_through_the_runtime_selected_source() {
    assert_eq!(Window::trigger_position_key_pressed('x', false), None);
    assert_eq!(
        Window::trigger_position_key_pressed('\r', false),
        Some(UiAction::ApplyTriggerPositionEdit(
            TriggerPositionValueSource::Primary
        ))
    );
    assert_eq!(
        Window::trigger_position_key_pressed('\r', true),
        Some(UiAction::ApplyTriggerPositionEdit(
            TriggerPositionValueSource::Alternate
        ))
    );
}

#[test]
fn trigger_position_exit_reuses_the_runtime_selected_enter_path() {
    assert_eq!(
        Window::trigger_position_exited(false),
        Window::trigger_position_key_pressed('\r', false)
    );
    assert_eq!(
        Window::trigger_position_exited(true),
        Window::trigger_position_key_pressed('\r', true)
    );
}

#[test]
fn trigger_position_steps_use_the_runtime_selected_adapter() {
    assert_eq!(
        Window::trigger_position_step_down(false),
        UiAction::StepTriggerPosition {
            source: TriggerPositionValueSource::Primary,
            direction: TriggerPositionStepDirection::Decrease,
        }
    );
    assert_eq!(
        Window::trigger_position_step_up(true),
        UiAction::StepTriggerPosition {
            source: TriggerPositionValueSource::Alternate,
            direction: TriggerPositionStepDirection::Increase,
        }
    );
}

#[test]
fn pattern_and_group_edits_apply_guards_and_refresh_rules() {
    let mut window = window();
    assert!(window.insert_pattern());
    assert_eq!(window.pattern_text(), "1.[ X]");
    assert!(window.delete_pattern());
    let mut view = View::default();
    assert!(window.delete_selected_group(&mut view));
    assert_eq!((view.channel_refreshes, view.display_refreshes), (1, 1));
    assert_eq!(window.take_action(), Some(UiAction::RefreshGroups));
}
