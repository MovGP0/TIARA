use super::*;

#[test]
fn save_targets_cover_each_supported_index_and_reject_other_indexes() {
    assert_eq!(Window::save_target(0), Some(SAVE_TARGETS[0]));
    assert_eq!(Window::save_target(1), Some(SAVE_TARGETS[1]));
    assert_eq!(Window::save_target(2), Some(SAVE_TARGETS[2]));
    assert_eq!(Window::save_target(-1), None);
    assert_eq!(Window::save_target(3), None);
}

#[test]
fn load_targets_cover_each_supported_index_and_reject_other_indexes() {
    assert_eq!(Window::load_target(0), Some(LOAD_TARGETS[0]));
    assert_eq!(Window::load_target(1), Some(LOAD_TARGETS[1]));
    assert_eq!(Window::load_target(-1), None);
    assert_eq!(Window::load_target(2), None);
}

#[test]
fn virtual_creation_uses_recovered_burst_timing_defaults() {
    let mut window = Window::default();

    assert!(matches!(&window.generator, GeneratorBackend::Virtual(_)));
    assert_eq!(window.generator.mode(), GenerationMode::Burst);
    assert_eq!(window.selections[1], Some("Burst"));
    assert_eq!(window.values[3], "0.01");
    assert_eq!(window.values[5], "100");

    let _ = window.update(Message::CoordinateSelected(CoordinateBound::Right));
    assert_eq!(window.coordinate_text, "1");
}

#[test]
fn hardware_creation_uses_supplied_timing_and_mode_updates_the_model() {
    let mut window = Window::new(GeneratorRuntime::Hardware(HardwareConfiguration {
        trigger_sources: vec!["Internal".to_owned()],
        clock_sources: vec!["Internal".to_owned()],
        threshold_modes: vec!["TTL".to_owned()],
        period: 0.25,
        output_steps: 8,
    }));

    assert!(matches!(&window.generator, GeneratorBackend::Hardware(_)));
    assert_eq!(window.generator.mode(), GenerationMode::Burst);
    assert_eq!(window.values[3], "0.25");
    assert_eq!(window.values[5], "8");

    let _ = window.update(Message::OptionSelected(1, "Step"));
    assert_eq!(window.generator.mode(), GenerationMode::Step);

    let _ = window.update(Message::CoordinateSelected(CoordinateBound::Right));
    assert_eq!(window.coordinate_text, "2");
}

#[test]
fn close_frees_an_idle_generator_and_defers_an_active_generator() {
    assert_eq!(Window::request_close(false), CloseDisposition::Free);
    assert_eq!(
        Window::request_close(true),
        CloseDisposition::VetoAndStop {
            action: ControlAction::Stop,
            retry_after_stop: true,
        }
    );
}

#[test]
fn destroy_consumes_all_owned_window_state_without_a_backend_action() {
    Window::default().destroy();
}

#[test]
fn paint_adapter_builds_the_declarative_display_surface() {
    drop(Window::display_surface());
}

#[test]
fn channel_on_toggle_returns_a_typed_model_action() {
    let mut window = Window::default();

    let action = window.update(Message::Toggle(0, true));

    assert_eq!(action, Some(ControlAction::ApplyChannelEnabled(true)));
}

#[test]
fn scroll_messages_return_the_exact_display_direction() {
    let mut window = Window::default();

    let actions = [
        window.update(Message::ScrollUp),
        window.update(Message::ScrollDown),
        window.update(Message::ScrollRight),
        window.update(Message::ScrollLeft),
    ];

    assert_eq!(
        actions,
        [
            Some(ControlAction::Scroll(DisplayScroll::Up)),
            Some(ControlAction::Scroll(DisplayScroll::Down)),
            Some(ControlAction::Scroll(DisplayScroll::Right)),
            Some(ControlAction::Scroll(DisplayScroll::Left)),
        ]
    );
}

#[test]
fn coordinate_selection_displays_the_stored_bound_without_an_action() {
    let mut window = Window::default();
    window.set_display_bounds(1.25, 8.5);

    let left_action = window.update(Message::CoordinateSelected(CoordinateBound::Left));
    assert_eq!(left_action, None);
    assert_eq!(window.selected_coordinate(), Some(CoordinateBound::Left));
    assert_eq!(window.coordinate_text(), "1.25");

    let right_action = window.update(Message::CoordinateSelected(CoordinateBound::Right));
    assert_eq!(right_action, None);
    assert_eq!(window.selected_coordinate(), Some(CoordinateBound::Right));
    assert_eq!(window.coordinate_text(), "8.5");
}

#[test]
fn delete_group_clears_the_editor_and_reuses_empty_label_submission() {
    let mut window = Window::default();
    let _ = window.update(Message::TextChanged(0, "Group A".to_owned()));

    let action = window.update(Message::DeleteGroupPressed);

    assert_eq!(window.group_label(), "");
    assert_eq!(action, Some(ControlAction::SubmitGroupLabel(String::new())));
}

#[test]
fn group_label_enter_commits_and_runs_form_refresh_in_order() {
    let mut window = Window::default();
    let _ = window.update(Message::TextChanged(0, "Inputs".to_owned()));

    assert_eq!(window.group_label_key_pressed('x'), None);
    assert_eq!(
        window.update(Message::GroupLabelSubmitted),
        Some(ControlAction::CommitGroupLabel {
            label: "Inputs".to_owned(),
            follow_up: [
                GroupLabelCommitStep::ReindexEnabledChannels,
                GroupLabelCommitStep::ApplyEnabledChannels,
                GroupLabelCommitStep::CopyPatternGroups,
                GroupLabelCommitStep::SelectFirstPatternGroup,
                GroupLabelCommitStep::RefreshPatternView,
            ],
        })
    );
}

#[test]
fn group_label_exit_uses_the_enter_commit_path() {
    let mut window = Window::default();
    let _ = window.update(Message::TextChanged(0, String::from("Bus")));

    assert_eq!(
        window.update(Message::GroupLabelExited),
        window.update(Message::GroupLabelSubmitted)
    );
}

#[test]
fn channel_group_change_ignores_none_and_synchronizes_a_selection() {
    let mut window = Window::default();

    assert_eq!(window.update(Message::ChannelGroupSelected(None)), None);
    assert_eq!(window.selected_channel_group, None);
    assert_eq!(
        window.update(Message::ChannelGroupSelected(Some(3))),
        Some(ControlAction::SelectChannelGroup {
            index: 3,
            synchronize: [
                ChannelGroupSelectionStep::LoadEndpointRange,
                ChannelGroupSelectionStep::SelectEndpointChannel,
                ChannelGroupSelectionStep::RefreshEndpointSummary,
                ChannelGroupSelectionStep::LoadEnabledState,
                ChannelGroupSelectionStep::LoadGroupLabel,
            ],
        })
    );
    assert_eq!(window.selected_channel_group, Some(3));
}

#[test]
fn channel_change_ignores_none_and_delegates_a_valid_index() {
    let mut window = Window::default();

    assert_eq!(window.update(Message::ChannelSelected(None)), None);
    assert_eq!(
        window.update(Message::ChannelSelected(Some(6))),
        Some(ControlAction::SynchronizeChannelSelection(6))
    );
}

#[test]
fn cursor_a_left_press_resets_to_left_bound_and_starts_move() {
    let mut window = Window::default();

    assert_eq!(
        window.update(Message::CursorAMoveLeftStarted),
        Some(ControlAction::BeginCursorMove {
            cursor: CursorMarker::A,
            direction: CursorMoveDirection::Left,
            start_bound: CursorMoveStartBound::Visible(CoordinateBound::Left),
        })
    );
}

#[test]
fn cursor_a_left_release_ends_move_and_synchronizes_without_an_order_constraint() {
    let mut window = Window::default();

    assert_eq!(
        window.update(Message::CursorAMoveLeftEnded),
        Some(ControlAction::EndCursorMove {
            cursor: CursorMarker::A,
            direction: CursorMoveDirection::Left,
            order_constraint: None,
        })
    );
}

#[test]
fn cursor_a_right_press_resets_to_right_bound_and_starts_move() {
    let mut window = Window::default();

    assert_eq!(
        window.update(Message::CursorAMoveRightStarted),
        Some(ControlAction::BeginCursorMove {
            cursor: CursorMarker::A,
            direction: CursorMoveDirection::Right,
            start_bound: CursorMoveStartBound::Visible(CoordinateBound::Right),
        })
    );
}

#[test]
fn cursor_a_right_release_keeps_cursor_b_one_period_after_cursor_a() {
    let mut window = Window::default();

    assert_eq!(
        window.update(Message::CursorAMoveRightEnded),
        Some(ControlAction::EndCursorMove {
            cursor: CursorMarker::A,
            direction: CursorMoveDirection::Right,
            order_constraint: Some(CursorOrderConstraint::CursorBAfterAByOnePeriod),
        })
    );
}

#[test]
fn cursor_b_left_press_uses_cursor_a_plus_one_period_as_its_bound() {
    let mut window = Window::default();

    assert_eq!(
        window.update(Message::CursorBMoveLeftStarted),
        Some(ControlAction::BeginCursorMove {
            cursor: CursorMarker::B,
            direction: CursorMoveDirection::Left,
            start_bound: CursorMoveStartBound::CursorAPlusOnePeriod,
        })
    );
}

#[test]
fn cursor_b_left_release_ends_move_without_an_extra_order_constraint() {
    let mut window = Window::default();

    assert_eq!(
        window.update(Message::CursorBMoveLeftEnded),
        Some(ControlAction::EndCursorMove {
            cursor: CursorMarker::B,
            direction: CursorMoveDirection::Left,
            order_constraint: None,
        })
    );
}

#[test]
fn cursor_b_right_press_resets_to_right_bound_and_starts_move() {
    let mut window = Window::default();

    assert_eq!(
        window.update(Message::CursorBMoveRightStarted),
        Some(ControlAction::BeginCursorMove {
            cursor: CursorMarker::B,
            direction: CursorMoveDirection::Right,
            start_bound: CursorMoveStartBound::Visible(CoordinateBound::Right),
        })
    );
}

#[test]
fn cursor_b_right_release_ends_move_without_an_order_constraint() {
    let mut window = Window::default();

    assert_eq!(
        window.update(Message::CursorBMoveRightEnded),
        Some(ControlAction::EndCursorMove {
            cursor: CursorMarker::B,
            direction: CursorMoveDirection::Right,
            order_constraint: None,
        })
    );
}

#[test]
fn close_query_blocks_only_a_protected_instrument_during_application_exit() {
    let mut window = Window::default();

    assert_eq!(
        window.update(Message::CloseQueried(CloseQueryRequest {
            application_exit_active: true,
            instrument_close_blocked: true,
        })),
        Some(ControlAction::CloseQuery(CloseQueryResult {
            can_close: false,
            warning: Some(CLOSE_WARNING),
        }))
    );
    for (application_exit_active, instrument_close_blocked) in
        [(false, false), (false, true), (true, false)]
    {
        assert_eq!(
            window.update(Message::CloseQueried(CloseQueryRequest {
                application_exit_active,
                instrument_close_blocked,
            })),
            Some(ControlAction::CloseQuery(CloseQueryResult {
                can_close: true,
                warning: None,
            }))
        );
    }
}

#[test]
fn channel_label_key_consumes_enter_and_commits_only_the_active_channel() {
    let mut window = Window::default();
    let request = |key, edited_channel_index, active_channel_index| ChannelLabelKeyRequest {
        key,
        edited_channel_index,
        active_channel_index,
        text: String::from("Clock"),
    };

    assert_eq!(
        window.update(Message::ChannelLabelKeyPressed(request('x', 2, 2))),
        None
    );
    assert_eq!(
        window.update(Message::ChannelLabelKeyPressed(request('\r', 2, 1))),
        Some(ControlAction::HandleChannelLabelKey {
            consumed: true,
            committed_label: None,
        })
    );
    assert_eq!(
        window.update(Message::ChannelLabelKeyPressed(request('\r', 2, 2))),
        Some(ControlAction::HandleChannelLabelKey {
            consumed: true,
            committed_label: Some(String::from("Clock")),
        })
    );
}

#[test]
fn resize_requests_the_recovered_responsive_layout_policy() {
    let mut window = Window::default();

    assert_eq!(
        window.update(Message::Resized),
        Some(ControlAction::ResizeLayout(GeneratorResizePolicy {
            run_base_layout: true,
            scroll_scale_factor: 4,
            default_display_inset: 24,
            preserve_panel_height_in_compact_mode: true,
            panel_height_scale_tenths: 24,
            reference_height_scale_tenths: 3,
        }))
    );
}

#[test]
fn can_resize_delegates_to_the_shared_measurement_instrument_constraints() {
    let mut window = Window::default();

    assert_eq!(
        window.update(Message::CanResize),
        Some(ControlAction::ApplySharedResizeConstraints)
    );
}

#[test]
fn hide_clears_only_the_instrument_visibility_flag() {
    let mut window = Window::default();

    assert_eq!(
        window.update(Message::Hidden),
        Some(ControlAction::SetInstrumentVisible(false))
    );
}

#[test]
fn screen_double_click_delegates_to_the_shared_surface_coordinator() {
    let mut window = Window::default();

    assert_eq!(
        window.update(Message::ScreenDoubleClicked),
        Some(ControlAction::DisplaySurface(
            DisplaySurfaceEvent::DoubleClick
        ))
    );
}

#[test]
fn screen_mouse_down_delegates_to_the_shared_surface_coordinator() {
    let mut window = Window::default();

    assert_eq!(
        window.update(Message::ScreenMousePressed),
        Some(ControlAction::DisplaySurface(
            DisplaySurfaceEvent::MouseDown
        ))
    );
}

#[test]
fn screen_mouse_move_delegates_to_the_shared_surface_coordinator() {
    let mut window = Window::default();

    assert_eq!(
        window.update(Message::ScreenMouseMoved),
        Some(ControlAction::DisplaySurface(
            DisplaySurfaceEvent::MouseMove
        ))
    );
}

#[test]
fn screen_mouse_up_preserves_the_mode_four_cursor_order_policy() {
    let mut window = Window::default();

    assert_eq!(
        window.update(Message::ScreenMouseReleased),
        Some(ControlAction::DisplaySurface(
            DisplaySurfaceEvent::MouseUp {
                constrained_mode: 4,
                order_constraint: CursorOrderConstraint::CursorBAfterAByOnePeriod,
                synchronize_cursors: true,
            }
        ))
    );
}

#[test]
fn modal_open_accept_and_cancel_return_typed_parent_actions() {
    let mut window = Window::default();

    assert_eq!(
        window.update(Message::DataSavePressed),
        Some(ControlAction::Dialog(DialogAction::OpenSave))
    );
    assert_eq!(
        window.update(Message::SaveAccepted),
        Some(ControlAction::Dialog(DialogAction::RequestPicker(
            dialogs::PickerKind::SaveDefinition
        )))
    );
    assert_eq!(
        window.update(Message::SaveCancelled),
        Some(ControlAction::Dialog(DialogAction::CloseSave))
    );

    assert_eq!(
        window.update(Message::DataLoadPressed),
        Some(ControlAction::Dialog(DialogAction::OpenLoad))
    );
    assert_eq!(
        window.update(Message::LoadCancelled),
        Some(ControlAction::Dialog(DialogAction::CloseLoadAndRefresh))
    );
}

#[test]
fn picker_completion_closes_the_owned_modal_state() {
    let mut window = Window::default();
    let _ = window.update(Message::DataSavePressed);
    let _ = window.update(Message::SaveAccepted);

    let save_action = window.update(Message::SavePickerCompleted(Some(PathBuf::from(
        "C:/Data/Example.DSG",
    ))));

    assert!(matches!(
        save_action,
        Some(ControlAction::Dialog(DialogAction::SaveDefinition(_)))
    ));
    assert!(window.save_dialog.is_none());

    let _ = window.update(Message::DataLoadPressed);
    let _ = window.update(Message::LoadAccepted);
    assert_eq!(
        window.update(Message::LoadPickerCompleted(None)),
        Some(ControlAction::Dialog(DialogAction::CloseLoadAndRefresh))
    );
    assert!(window.load_dialog.is_none());
}

#[test]
fn modal_target_selection_reaches_sample_and_tina_actions() {
    let mut window = Window::default();
    let _ = window.update(Message::DataSavePressed);
    let _ = window.update(Message::SaveTargetSelected(1));
    assert_eq!(
        window.update(Message::SaveAccepted),
        Some(ControlAction::Dialog(DialogAction::RequestPicker(
            dialogs::PickerKind::SaveSamples
        )))
    );
    let _ = window.update(Message::SavePickerCompleted(None));

    let _ = window.update(Message::DataSavePressed);
    let _ = window.update(Message::SaveTargetSelected(2));
    assert_eq!(
        window.update(Message::SaveAccepted),
        Some(ControlAction::Dialog(DialogAction::TransferToTina))
    );
    assert!(window.save_dialog.is_none());

    let _ = window.update(Message::DataLoadPressed);
    let _ = window.update(Message::LoadTargetSelected(1));
    assert_eq!(
        window.update(Message::LoadAccepted),
        Some(ControlAction::Dialog(DialogAction::ReloadFromTina))
    );
    assert!(window.load_dialog.is_none());
}

#[test]
fn endpoint_wrappers_restore_the_stored_raw_indexes() {
    let mut window = Window {
        endpoints: ChannelEndpointModel { from: -1, to: 7 },
        ..Window::default()
    };

    assert_eq!(
        window.update(Message::FromEndpointSelected),
        Some(ControlAction::SelectChannelIndex(-1))
    );
    assert_eq!(
        window.update(Message::ToEndpointSelected),
        Some(ControlAction::SelectChannelIndex(7))
    );
}

#[test]
fn clock_selector_keeps_only_one_overlapping_editor_visible() {
    let mut window = Window::default();

    assert_eq!(
        window.update(Message::LengthEditorSelected),
        Some(ControlAction::ShowLengthEditor)
    );
    assert!(!window.period_editor_visible);
    assert!(window.length_editor_visible);

    assert_eq!(
        window.update(Message::PeriodEditorSelected),
        Some(ControlAction::ShowPeriodEditor)
    );
    assert!(window.period_editor_visible);
    assert!(!window.length_editor_visible);
}

#[test]
fn clock_steps_route_to_the_visible_period_or_length_editor() {
    let mut window = Window::default();

    assert_eq!(
        window.update(Message::ClockStepDown),
        Some(ControlAction::StepClockValue {
            target: ClockValueTarget::Period,
            direction: ClockStepDirection::Decrease,
        })
    );
    let _ = window.update(Message::LengthEditorSelected);
    assert_eq!(
        window.update(Message::ClockStepUp),
        Some(ControlAction::StepClockValue {
            target: ClockValueTarget::MeasurementLength,
            direction: ClockStepDirection::Increase,
        })
    );
}

#[test]
fn trace_type_change_only_applies_the_recovered_second_selection_codes() {
    let mut window = Window::default();

    assert_eq!(window.update(Message::TraceTypeSelected(0)), None);
    assert_eq!(Window::trace_type_changed(None), None);
    assert_eq!(
        window.update(Message::TraceTypeSelected(1)),
        Some(ControlAction::ApplyTraceTypeSelection {
            trace_type_code: 10,
            display_mode_code: 2,
        })
    );
}

#[test]
fn clock_period_enter_submits_typed_edit_and_other_keys_do_not() {
    let mut window = Window::default();

    assert_eq!(Window::clock_period_key_pressed('x'), None);
    assert_eq!(
        window.update(Message::ClockPeriodSubmitted),
        Some(ControlAction::ApplyPeriodEdit(PeriodEditOperation::Typed))
    );
}

#[test]
fn clock_period_exit_forces_the_same_typed_edit_as_enter() {
    let mut window = Window::default();

    assert_eq!(
        window.update(Message::ClockPeriodExited),
        Some(ControlAction::ApplyPeriodEdit(PeriodEditOperation::Typed))
    );
    assert_eq!(
        Window::clock_period_exited(),
        Window::clock_period_key_pressed('\r')
    );
}

#[test]
fn clock_period_error_requests_the_accepted_value_for_display() {
    let mut window = Window::default();

    assert_eq!(
        window.update(Message::ClockPeriodError),
        Some(ControlAction::RestorePeriodEditorValue)
    );
}

#[test]
fn measurement_length_error_restores_the_generator_output_step_count() {
    let mut window = Window::new(GeneratorRuntime::Hardware(HardwareConfiguration {
        trigger_sources: Vec::new(),
        clock_sources: Vec::new(),
        threshold_modes: Vec::new(),
        period: 0.25,
        output_steps: 8,
    }));

    let _ = window.update(Message::TextChanged(5, "invalid".to_owned()));
    assert_eq!(window.values[5], "invalid");
    assert_eq!(window.update(Message::MeasurementLengthError), None);
    assert_eq!(window.values[5], "8");
}

#[test]
fn measurement_length_exit_forces_the_same_typed_edit_as_enter() {
    let mut window = Window::default();

    assert_eq!(Window::measurement_length_key_pressed('x'), None);
    assert_eq!(
        window.update(Message::MeasurementLengthSubmitted),
        Some(ControlAction::ApplyMeasurementLengthEdit)
    );
    assert_eq!(
        window.update(Message::MeasurementLengthExited),
        Window::measurement_length_key_pressed('\r')
    );
}

#[test]
fn show_reloads_the_generator_before_restoring_window_state() {
    let mut window = Window::default();

    assert_eq!(
        window.update(Message::Shown),
        Some(ControlAction::ShowWindow([
            ShowStep::ReloadGenerator,
            ShowStep::RestoreWindowState,
        ]))
    );
}

#[test]
fn coordinate_down_selects_the_shared_decrease_operation() {
    let mut window = Window::default();

    assert_eq!(
        window.update(Message::CoordinateStepDown),
        Some(ControlAction::StepCoordinate(
            CoordinateStepDirection::Decrease
        ))
    );
}

#[test]
fn coordinate_up_selects_the_shared_increase_operation() {
    let mut window = Window::default();

    assert_eq!(
        window.update(Message::CoordinateStepUp),
        Some(ControlAction::StepCoordinate(
            CoordinateStepDirection::Increase
        ))
    );
}

#[test]
fn coordinate_enter_submits_a_committed_typed_edit() {
    let mut window = Window::default();

    assert_eq!(Window::coordinate_key_pressed('x'), None);
    assert_eq!(
        window.update(Message::CoordinateSubmitted),
        Some(ControlAction::ApplyTypedCoordinateEdit { commit: true })
    );
}

#[test]
fn coordinate_exit_forces_the_same_commit_as_enter() {
    let mut window = Window::default();

    assert_eq!(
        window.update(Message::CoordinateExited),
        Window::coordinate_key_pressed('\r')
    );
}

#[test]
fn coordinate_error_restores_left_by_default_and_explicit_right() {
    let mut window = Window::default();
    window.set_display_bounds(1.25, 8.5);

    let _ = window.update(Message::CoordinateTextChanged("bad".to_owned()));
    assert_eq!(window.update(Message::CoordinateError), None);
    assert_eq!(window.coordinate_text(), "1.25");

    let _ = window.update(Message::CoordinateSelected(CoordinateBound::Right));
    let _ = window.update(Message::CoordinateTextChanged("bad".to_owned()));
    assert_eq!(window.update(Message::CoordinateError), None);
    assert_eq!(window.coordinate_text(), "8.5");
}

#[test]
fn coordinate_step_end_only_arms_the_commit_flag() {
    let mut window = Window::default();

    assert!(!window.coordinate_commit_pending);
    assert_eq!(window.update(Message::CoordinateStepEnded), None);
    assert!(window.coordinate_commit_pending);
}

#[test]
fn pattern_group_change_stores_valid_selection_and_requests_refresh() {
    let mut window = Window::default();

    assert_eq!(window.pattern_group_changed(None), None);
    assert_eq!(window.pattern_group_changed(Some(4)), None);
    assert_eq!(
        window.update(Message::PatternGroupSelected(2)),
        Some(ControlAction::SelectPatternGroup {
            index: 2,
            refresh_pattern: true,
        })
    );
    assert_eq!(window.selected_pattern_group, Some("C"));
}

#[test]
fn pattern_key_press_replaces_one_symbol_and_normalizes_letters() {
    let mut window = Window::default();

    assert_eq!(window.pattern_key_pressed('x'), None);
    assert_eq!(window.values[4], "[X1-00000]");
    assert_eq!(window.pattern_cursor, 2);
    assert_eq!(window.update(Message::PatternKeyPressed('z')), None);
    assert_eq!(window.values[4], "[XZ-00000]");
    assert_eq!(window.pattern_cursor, 3);
}

#[test]
fn pattern_key_press_rejects_invalid_keys_and_protects_delimiters() {
    let mut window = Window::default();

    assert_eq!(window.pattern_key_pressed('2'), None);
    assert_eq!(window.values[4], DEFAULT_PATTERN);
    assert_eq!(window.pattern_cursor, 1);

    window.pattern_cursor = 0;
    assert_eq!(window.pattern_key_pressed('1'), None);
    assert_eq!(window.values[4], DEFAULT_PATTERN);
    assert_eq!(window.pattern_cursor, 0);
}

#[test]
fn pattern_key_press_keeps_selection_before_closing_delimiter() {
    let mut window = Window::default();
    window.pattern_cursor = window.values[4].chars().count() - 2;

    assert_eq!(window.pattern_key_pressed('1'), None);
    assert_eq!(window.values[4], "[01-00001]");
    assert_eq!(window.pattern_cursor, window.values[4].chars().count() - 2);
}

#[test]
fn pattern_enter_commits_current_text_and_paste_remains_unfiltered() {
    let mut window = Window::default();

    assert_eq!(
        window.update(Message::PatternTextChanged("pasted value".to_owned())),
        None
    );
    assert_eq!(
        window.update(Message::PatternSubmitted),
        Some(ControlAction::CommitPatternText("pasted value".to_owned()))
    );
}

#[test]
fn pattern_key_down_delegates_with_one_protected_character_at_each_end() {
    use iced::keyboard::key::Named;

    let mut window = Window::default();

    assert_eq!(
        window.update(Message::PatternKeyDown(
            Key::Named(Named::ArrowLeft),
            Modifiers::SHIFT,
        )),
        Some(ControlAction::ConstrainPatternEditor {
            key: Key::Named(Named::ArrowLeft),
            modifiers: Modifiers::SHIFT,
            editable_region: PatternEditableRegion {
                protected_prefix: 1,
                protected_suffix: 1,
            },
        })
    );
}

#[test]
fn repeating_edit_error_restores_the_last_accepted_count() {
    let mut window = Window {
        accepted_repeat_count: 7,
        ..Window::default()
    };

    assert_eq!(
        window.update(Message::RepeatTextChanged("invalid".to_owned())),
        None
    );
    assert_eq!(window.repeat_text, "invalid");
    assert_eq!(window.update(Message::RepeatError), None);
    assert_eq!(window.repeat_text, "7");
}

#[test]
fn repeating_edit_enter_commits_valid_text_and_restores_invalid_text() {
    let mut window = Window::default();

    assert_eq!(window.repeating_edit_key_pressed('x'), None);
    assert_eq!(window.accepted_repeat_count, 1);

    let _ = window.update(Message::RepeatTextChanged("8".to_owned()));
    assert_eq!(window.update(Message::RepeatSubmitted), None);
    assert_eq!(window.accepted_repeat_count, 8);
    assert_eq!(window.repeat_text, "8");

    let _ = window.update(Message::RepeatTextChanged("0".to_owned()));
    assert_eq!(window.update(Message::RepeatSubmitted), None);
    assert_eq!(window.accepted_repeat_count, 8);
    assert_eq!(window.repeat_text, "8");
}

#[test]
fn run_axis_and_waveform_messages_preserve_typed_operations() {
    let mut window = Window::default();

    let actions = [
        window.update(Message::StartPressed),
        window.update(Message::StopPressed),
        window.update(Message::TimeAxisSelected),
        window.update(Message::ClickAxisSelected),
        window.update(Message::SetIntervalPressed),
        window.update(Message::InsertIntervalPressed),
        window.update(Message::DeleteIntervalPressed),
        window.update(Message::RepeatIntervalPressed),
    ];

    assert_eq!(
        actions,
        [
            Some(ControlAction::Start),
            Some(ControlAction::Stop),
            Some(ControlAction::SelectAxisMode(AxisMode::Time)),
            Some(ControlAction::SelectAxisMode(AxisMode::Click)),
            Some(ControlAction::Waveform(WaveformEditOperation::Set)),
            Some(ControlAction::Waveform(WaveformEditOperation::Insert)),
            Some(ControlAction::Waveform(WaveformEditOperation::Delete)),
            Some(ControlAction::Waveform(WaveformEditOperation::Repeat(1))),
        ]
    );
}
