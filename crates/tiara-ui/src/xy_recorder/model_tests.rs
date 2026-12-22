use super::*;

#[derive(Default)]
struct DestroyHost(usize);

impl RecorderDestroyHost for DestroyHost {
    fn save_display_configuration(&mut self) {
        self.0 += 1;
    }
}

#[derive(Default)]
struct ScreenHost {
    down: Option<ScreenMouseDownInput>,
    movement: Option<ScreenMouseMoveInput>,
    up_count: u64,
}

impl RecorderScreenInteractionHost for ScreenHost {
    fn mouse_down(&mut self, input: ScreenMouseDownInput) {
        self.down = Some(input);
    }

    fn mouse_move(&mut self, input: ScreenMouseMoveInput) {
        self.movement = Some(input);
    }

    fn mouse_up(&mut self) {
        self.up_count += 1;
    }
}

fn curve(id: &str, bounds: CurveBounds) -> RecordedCurve {
    RecordedCurve::new(id, bounds)
}

fn assert_close(actual: f64, expected: f64) {
    assert!((actual - expected).abs() < 1.0e-12);
}

#[test]
fn load_is_a_noop_and_stopped_save_publishes_in_memory() {
    let mut state = RecorderState {
        buffered_curve: Some(curve("xy", CurveBounds::new(-2.0, 2.0, -3.0, 3.0))),
        ..RecorderState::default()
    };
    state.load_data_provider();
    state.data_load_clicked();
    assert_eq!(
        state.buffered_curve.as_ref().map(|curve| curve.id.as_str()),
        Some("xy")
    );

    state.acquisition_active = true;
    assert!(state.take_completed_curve_for_export().is_none());
    state.acquisition_active = false;
    state.plot_mode = PlotMode::YOverX;
    state.data_save_clicked();
    assert_eq!(
        state
            .analysis_workspace_curve
            .as_ref()
            .map(|curve| curve.id.as_str()),
        Some("xy")
    );
    assert_eq!(state.memory_writer_count, 2);
    assert_eq!(state.plot_transfers[0].mode_code, 0x0c);
}

#[test]
fn create_initializes_supported_model_and_keeps_unknown_model_explicit() {
    let mut state = RecorderState::default();
    let outcome = state.create(RecorderCreationConfig {
        model_kind: RecorderModelKind::Alternate,
        channels: Vec::new(),
        x_source_count: 0,
        time_scale: 2.0,
        x_source_scale: 2.0,
        horizontal_position: 0.6,
    });

    assert_eq!(outcome, RecorderCreationOutcome::Initialized);
    assert_eq!(state.channel_count(), 1);
    assert_eq!(state.selected_channel(), Some(0));
    assert_eq!(
        state.creation_state(),
        RecorderCreationState {
            shared_initialized: true,
            model_initialized: true,
            bitmap_resource_selected: true,
            timer_interval_ms: 24,
            y_channel_count: 1,
            x_source_count: 1,
        }
    );
    assert_close(state.horizontal_position, 0.5);
    assert_eq!(state.plot_revision, 1);

    let outcome = state.create(RecorderCreationConfig {
        model_kind: RecorderModelKind::Unsupported(3),
        channels: Vec::new(),
        x_source_count: 0,
        time_scale: 1.0,
        x_source_scale: 1.0,
        horizontal_position: 0.0,
    });
    assert_eq!(outcome, RecorderCreationOutcome::UnsupportedModel);
    assert!(state.creation_state().shared_initialized);
    assert!(!state.creation_state().model_initialized);
}

#[test]
fn horizontal_position_enter_snaps_value_and_rebuilds_plot_bounds() {
    let mut state = RecorderState {
        horizontal_scale: 2.0,
        ..RecorderState::default()
    };

    assert!(!state.horizontal_position_key_pressed('x', "0.6"));
    assert_eq!(state.plot_revision, 0);
    assert!(state.horizontal_position_key_pressed('\r', "0.6"));
    assert_close(state.horizontal_position, 0.5);
    assert_eq!(state.horizontal_plot_bounds(), Some((-10.5, 9.5)));
    assert_eq!(state.plot_revision, 1);

    assert!(state.horizontal_position_key_pressed('\r', "not a number"));
    assert_eq!(state.plot_revision, 1);
}

#[test]
fn horizontal_position_exit_uses_enter_commit_path() {
    let mut state = RecorderState {
        horizontal_scale: 4.0,
        ..RecorderState::default()
    };

    state.horizontal_position_edit_exited("1.4");

    assert_close(state.horizontal_position, 1.0);
    assert_eq!(state.horizontal_plot_bounds(), Some((-21.0, 19.0)));
    assert_eq!(state.plot_revision, 1);
}

#[test]
fn horizontal_position_error_restores_last_accepted_value() {
    let mut state = RecorderState {
        horizontal_position: -2.5,
        displayed_horizontal_position: 99.0,
        plot_revision: 7,
        ..RecorderState::default()
    };

    state.restore_horizontal_position_after_error();

    assert_close(state.displayed_horizontal_position(), -2.5);
    assert_eq!(state.plot_revision, 7);
}

#[test]
fn horizontal_position_spin_end_rebuilds_bounds_and_refreshes_plot() {
    let mut state = RecorderState {
        horizontal_scale: 0.5,
        horizontal_position: -1.0,
        ..RecorderState::default()
    };

    state.commit_horizontal_position();

    assert_eq!(state.horizontal_plot_bounds(), Some((-1.5, 3.5)));
    assert_eq!(state.plot_revision, 1);
}

#[test]
fn horizontal_position_down_snaps_and_waits_for_end_event() {
    let mut state = RecorderState {
        horizontal_scale: 2.0,
        horizontal_position: -0.6,
        ..RecorderState::default()
    };

    state.decrease_horizontal_position();

    assert_close(state.horizontal_position, -1.0);
    assert_close(state.displayed_horizontal_position(), -1.0);
    assert!(state.horizontal_plot_bounds().is_none());
    assert_eq!(state.plot_revision, 0);
}

#[test]
fn horizontal_position_up_snaps_and_waits_for_end_event() {
    let mut state = RecorderState {
        horizontal_scale: 2.0,
        horizontal_position: 0.6,
        ..RecorderState::default()
    };

    state.increase_horizontal_position();

    assert_close(state.horizontal_position, 1.0);
    assert_close(state.displayed_horizontal_position(), 1.0);
    assert!(state.horizontal_plot_bounds().is_none());
    assert_eq!(state.plot_revision, 0);
}

#[test]
fn x_sensitivity_end_rebuilds_horizontal_bounds_and_refreshes_plot() {
    let mut state = RecorderState {
        horizontal_scale: 0.2,
        horizontal_position: 0.5,
        ..RecorderState::default()
    };

    state.commit_x_sensitivity();

    assert_eq!(state.horizontal_plot_bounds(), Some((-1.5, 0.5)));
    assert_eq!(state.plot_revision, 1);
}

#[test]
fn x_sensitivity_up_uses_current_mode_table_and_stops_at_last_entry() {
    let mut state = RecorderState::default();
    state.set_horizontal_scale_steps([0.1, 0.2], [1.0, 2.0, 5.0]);

    state.increase_x_sensitivity();
    assert_eq!(state.horizontal_scale_index(), 1);
    assert_close(state.horizontal_scale, 0.2);
    assert_close(state.stored_time_scale, 0.2);
    state.increase_x_sensitivity();
    assert_eq!(state.horizontal_scale_index(), 1);

    state.plot_mode = PlotMode::YOverX;
    state.increase_x_sensitivity();
    assert_eq!(state.horizontal_scale_index(), 2);
    assert_close(state.horizontal_scale, 5.0);
    assert_close(state.x_source_scale, 5.0);
    assert_eq!(state.plot_revision, 0);
}

#[test]
fn x_sensitivity_down_uses_current_mode_table_and_stops_at_zero() {
    let mut state = RecorderState {
        horizontal_scale_index: 2,
        horizontal_scale: 0.5,
        ..RecorderState::default()
    };
    state.set_horizontal_scale_steps([0.1, 0.2, 0.5], [1.0, 2.0, 5.0]);

    state.decrease_x_sensitivity();
    assert_eq!(state.horizontal_scale_index(), 1);
    assert_close(state.horizontal_scale, 0.2);
    state.decrease_x_sensitivity();
    state.decrease_x_sensitivity();
    assert_eq!(state.horizontal_scale_index(), 0);
    assert_close(state.stored_time_scale, 0.1);

    state.plot_mode = PlotMode::YOverX;
    state.horizontal_scale_index = 2;
    state.decrease_x_sensitivity();
    assert_eq!(state.horizontal_scale_index(), 1);
    assert_close(state.x_source_scale, 2.0);
    assert_eq!(state.plot_revision, 0);
}

#[test]
fn cursor_left_mouse_down_moves_once_and_starts_repeat_delay() {
    let mut state = RecorderState::default();
    state.cursor_a.position = 4.0;

    state.cursor_left_mouse_down(false);
    assert_close(state.cursor_a.position, 4.0);

    state.cursor_left_mouse_down(true);
    assert_close(state.cursor_a.position, 3.0);
    assert!(!state.cursor_a.cache_valid);
    assert_eq!(
        state.cursor_repeat(),
        CursorRepeatState {
            direction: Some(CursorMoveDirection::Left),
            delay_ms: 300,
            step: 1,
        }
    );
    assert_eq!(state.cursor_readout_revision, 1);
}

#[test]
fn cursor_right_mouse_down_moves_once_and_starts_repeat_delay() {
    let mut state = RecorderState::default();
    state.cursor_a.position = -2.0;

    state.cursor_right_mouse_down(false);
    assert_close(state.cursor_a.position, -2.0);

    state.cursor_right_mouse_down(true);
    assert_close(state.cursor_a.position, -1.0);
    assert_eq!(
        state.cursor_repeat(),
        CursorRepeatState {
            direction: Some(CursorMoveDirection::Right),
            delay_ms: 300,
            step: 1,
        }
    );
    assert_eq!(state.cursor_readout_revision, 1);
}

#[test]
fn cursor_right_mouse_up_cancels_repeat_and_forwards_primary_release() {
    let mut state = RecorderState::default();
    state.cursor_right_mouse_down(true);

    state.cursor_right_mouse_up(false);
    assert_eq!(
        state.cursor_repeat().direction,
        Some(CursorMoveDirection::Right)
    );

    state.cursor_right_mouse_up(true);
    assert_eq!(state.cursor_repeat(), CursorRepeatState::default());
    assert_eq!(
        state.last_cursor_release(),
        Some(CursorMoveDirection::Right)
    );
}

#[test]
fn cursor_left_mouse_up_cancels_repeat_and_forwards_primary_release() {
    let mut state = RecorderState::default();
    state.cursor_left_mouse_down(true);

    state.cursor_left_mouse_up(false);
    assert_eq!(
        state.cursor_repeat().direction,
        Some(CursorMoveDirection::Left)
    );

    state.cursor_left_mouse_up(true);
    assert_eq!(state.cursor_repeat(), CursorRepeatState::default());
    assert_eq!(state.last_cursor_release(), Some(CursorMoveDirection::Left));
}

#[test]
fn x_source_selection_updates_model_only_for_a_different_valid_item() {
    let mut state = RecorderState {
        x_source_count: 3,
        selected_x_source: Some(0),
        acquisition_controls_enabled: false,
        ..RecorderState::default()
    };

    state.select_x_source(None);
    state.select_x_source(Some(3));
    state.select_x_source(Some(0));
    assert!(state.backend_commands.is_empty());
    assert!(!state.acquisition_controls_enabled);

    state.select_x_source(Some(2));
    assert_eq!(state.selected_x_source(), Some(2));
    assert!(state.acquisition_controls_enabled);
    assert_eq!(
        state.backend_commands,
        vec![BackendCommand::SelectXSource { index: 2 }]
    );
}

#[test]
fn recording_mode_change_forwards_typed_and_empty_selections() {
    let mut state = RecorderState::default();

    state.select_recording_mode(Some(RecordingMode::Rms));
    state.select_recording_mode(None);

    assert_eq!(state.selected_recording_mode(), None);
    assert_eq!(
        state.backend_commands,
        vec![
            BackendCommand::SetRecordingMode {
                mode: Some(RecordingMode::Rms),
            },
            BackendCommand::SetRecordingMode { mode: None },
        ]
    );
}

#[test]
fn recording_interval_up_advances_model_and_refreshes_edit_text() {
    let mut state = RecorderState::default();
    state.set_recording_interval_steps([0.01, 0.1]);

    state.increase_recording_interval();

    assert_eq!(state.recording_interval_index(), 1);
    assert_close(state.recording_interval(), 0.1);
    assert_eq!(state.recording_interval_text(), "100m");
    assert_eq!(
        state.backend_commands,
        vec![BackendCommand::SetRecordingIntervalIndex { index: 1 }]
    );

    state.increase_recording_interval();
    assert_eq!(state.backend_commands.len(), 1);
}

#[test]
fn recording_interval_down_updates_model_and_stops_at_zero() {
    let mut state = RecorderState::default();
    state.set_recording_interval_steps([0.01, 0.1]);
    state.increase_recording_interval();
    state.backend_commands.clear();

    state.decrease_recording_interval();

    assert_eq!(state.recording_interval_index(), 0);
    assert_close(state.recording_interval(), 0.01);
    assert_eq!(state.recording_interval_text(), "10m");
    assert_eq!(
        state.backend_commands,
        vec![BackendCommand::SetRecordingIntervalIndex { index: 0 }]
    );

    state.decrease_recording_interval();
    assert_eq!(state.backend_commands.len(), 1);
}

#[test]
fn recording_interval_enter_parses_snaps_and_normalizes_text() {
    let mut state = RecorderState::default();
    state.set_recording_interval_steps([0.01, 0.1, 1.0]);

    assert!(!state.recording_interval_key_pressed('x', "90m"));
    assert!(state.recording_interval_key_pressed('\r', "90m"));

    assert_eq!(state.recording_interval_index(), 1);
    assert_close(state.recording_interval(), 0.1);
    assert_eq!(state.recording_interval_text(), "100m");
    assert_eq!(
        state.backend_commands,
        vec![BackendCommand::SetRecordingIntervalIndex { index: 1 }]
    );

    assert!(state.recording_interval_key_pressed('\r', "invalid"));
    assert!(state.recording_interval_key_pressed('\r', "-1"));
    assert_eq!(state.backend_commands.len(), 1);
}

#[test]
fn recording_interval_exit_uses_the_enter_commit_path() {
    let mut state = RecorderState::default();
    state.set_recording_interval_steps([0.01, 0.1, 1.0]);

    state.recording_interval_edit_exited("900m");

    assert_eq!(state.recording_interval_index(), 2);
    assert_close(state.recording_interval(), 1.0);
    assert_eq!(state.recording_interval_text(), "1");
    assert_eq!(
        state.backend_commands,
        vec![BackendCommand::SetRecordingIntervalIndex { index: 2 }]
    );
}

#[test]
fn recording_interval_error_restores_current_model_value_without_command() {
    let mut state = RecorderState::default();
    state.set_recording_interval_steps([0.01, 0.1]);
    state.increase_recording_interval();
    state.backend_commands.clear();
    state.recording_interval = 99.0;
    state.recording_interval_text = "invalid".to_owned();

    state.restore_recording_interval_after_error();

    assert_close(state.recording_interval(), 0.1);
    assert_eq!(state.recording_interval_text(), "100m");
    assert!(state.backend_commands.is_empty());
}

#[test]
fn channel_toggle_avoids_repeated_plot_work() {
    let mut state = RecorderState::default();
    state.set_selected_channel_enabled(true);
    state.set_selected_channel_enabled(true);
    assert!(state.channels[0].plot_attached);
    assert_eq!(state.plot_revision, 1);
    assert_eq!(state.backend_commands.len(), 2);
    state.set_selected_channel_enabled(false);
    assert!(!state.channels[0].plot_attached);
}

#[test]
fn channel_combo_selection_mirrors_channel_and_applies_shared_on_state() {
    let mut state = RecorderState {
        channels: vec![
            RecorderChannel::default(),
            RecorderChannel {
                vertical_scale_index: 1,
                vertical_scale_steps: vec![0.001, 0.002],
                vertical_scale: 0.002,
                vertical_position: -1.5,
                ..RecorderChannel::default()
            },
        ],
        channel_on: false,
        ..RecorderState::default()
    };

    state.select_y_channel_from_combo(Some(1));

    assert_eq!(state.selected_channel(), Some(1));
    assert_eq!(state.plot_selected_channel(), Some(1));
    assert_eq!(state.displayed_vertical_scale_index(), 1);
    assert!(state.channel_control_enabled());
    assert_close(state.displayed_vertical_scale(), 0.002);
    assert_close(state.displayed_vertical_position(), -1.5);
    assert!(!state.channels[1].active);
    assert_eq!(
        state.backend_commands.last(),
        Some(&BackendCommand::SetChannel {
            index: 1,
            enabled: false,
        })
    );

    let revision = state.plot_revision;
    state.select_y_channel_from_combo(None);
    state.select_y_channel_from_combo(Some(5));
    assert_eq!(state.plot_revision, revision);
}

#[test]
fn sensitivity_down_selects_previous_scale_and_stops_at_zero() {
    let mut state = RecorderState {
        channels: vec![RecorderChannel {
            vertical_scale_index: 2,
            vertical_scale_steps: vec![0.001, 0.002, 0.005],
            vertical_scale: 0.005,
            ..RecorderChannel::default()
        }],
        ..RecorderState::default()
    };

    state.decrease_y_sensitivity();
    assert_eq!(state.displayed_vertical_scale_index(), 1);
    assert_close(state.displayed_vertical_scale(), 0.002);
    assert_eq!(state.plot_revision, 1);

    state.decrease_y_sensitivity();
    state.decrease_y_sensitivity();
    assert_eq!(state.displayed_vertical_scale_index(), 0);
    assert_close(state.displayed_vertical_scale(), 0.001);
    assert_eq!(state.plot_revision, 2);
}

#[test]
fn sensitivity_up_selects_next_scale_and_stops_at_last_step() {
    let mut state = RecorderState {
        channels: vec![RecorderChannel {
            vertical_scale_index: 0,
            vertical_scale_steps: vec![0.001, 0.002],
            vertical_scale: 0.001,
            ..RecorderChannel::default()
        }],
        ..RecorderState::default()
    };

    state.increase_y_sensitivity();
    assert_eq!(state.displayed_vertical_scale_index(), 1);
    assert_close(state.displayed_vertical_scale(), 0.002);
    assert_eq!(state.plot_revision, 1);

    state.increase_y_sensitivity();
    assert_eq!(state.displayed_vertical_scale_index(), 1);
    assert_eq!(state.plot_revision, 1);
}

#[test]
fn sensitivity_end_applies_ten_division_bounds_and_refreshes_plot() {
    let mut state = RecorderState {
        channels: vec![RecorderChannel {
            vertical_scale: 0.2,
            ..RecorderChannel::default()
        }],
        ..RecorderState::default()
    };

    state.commit_y_sensitivity();

    assert_eq!(state.vertical_plot_bounds(), Some((-1.0, 1.0)));
    assert_eq!(state.plot_revision, 1);

    state.select_channel(None);
    state.commit_y_sensitivity();
    assert_eq!(state.plot_revision, 1);
}

#[test]
fn show_restores_only_height_for_matching_saved_width() {
    let mut state = RecorderState::default();

    state.show(554, 373, 554, 400);

    assert_eq!(
        state.show_lifecycle(),
        ShowLifecycleState {
            shared_initialized: true,
            recorder_initialized: true,
            requested_height: Some(400),
        }
    );

    state.show(600, 373, 554, 400);
    assert_eq!(state.show_lifecycle().requested_height, None);
}

#[test]
fn hide_clears_visibility_without_releasing_recorder_data() {
    let mut state = RecorderState::default();
    state.show(554, 373, 554, 373);
    assert!(state.visible());

    state.hide();

    assert!(!state.visible());
    assert_eq!(state.channel_count(), 1);
    assert!(!state.destroyed());
}

#[test]
fn close_frees_idle_window_and_defers_active_window_until_stop() {
    let mut idle = RecorderState::default();
    assert_eq!(idle.close(), RecorderCloseAction::Free);
    assert!(!idle.close_after_stop_requested());

    let mut active = RecorderState {
        acquisition_active: true,
        ..RecorderState::default()
    };
    assert_eq!(active.close(), RecorderCloseAction::None);
    assert!(active.close_after_stop_requested());
    assert!(!active.acquisition_active());
    assert_eq!(active.backend_commands.last(), Some(&BackendCommand::Stop));
}

#[test]
fn close_query_blocks_only_active_instrument_during_application_exit() {
    let mut state = RecorderState {
        acquisition_active: true,
        ..RecorderState::default()
    };

    assert_eq!(
        state.query_close(false, true),
        CloseQueryResult {
            allow_close: true,
            block: None,
        }
    );
    assert_eq!(
        state.query_close(true, true),
        CloseQueryResult {
            allow_close: false,
            block: Some(CloseQueryBlock::ActiveMeasurementInstrument),
        }
    );

    state.acquisition_active = false;
    let result = state.query_close(true, false);
    assert!(result.allow_close);
    assert_eq!(state.last_close_query(), Some(result));
}

#[test]
fn vertical_position_up_snaps_and_waits_for_end_event_to_refresh_plot() {
    let mut state = RecorderState {
        channels: vec![RecorderChannel {
            vertical_scale: 2.0,
            vertical_position: 0.6,
            ..RecorderChannel::default()
        }],
        ..RecorderState::default()
    };

    state.increase_vertical_position();

    assert_close(state.channels[0].vertical_position, 1.0);
    assert_close(state.displayed_vertical_position(), 1.0);
    assert_eq!(state.plot_revision, 0);
}

#[test]
fn vertical_position_down_snaps_and_waits_for_end_event_to_refresh_plot() {
    let mut state = RecorderState {
        channels: vec![RecorderChannel {
            vertical_scale: 2.0,
            vertical_position: -0.6,
            ..RecorderChannel::default()
        }],
        ..RecorderState::default()
    };

    state.decrease_vertical_position();

    assert_close(state.channels[0].vertical_position, -1.0);
    assert_close(state.displayed_vertical_position(), -1.0);
    assert_eq!(state.plot_revision, 0);
}

#[test]
fn vertical_position_end_applies_value_and_refreshes_plot() {
    let mut state = RecorderState {
        channels: vec![RecorderChannel {
            vertical_position: -1.25,
            ..RecorderChannel::default()
        }],
        ..RecorderState::default()
    };

    state.commit_vertical_position();

    assert_eq!(state.applied_vertical_position(), Some(-1.25));
    assert_eq!(state.plot_revision, 1);

    state.select_channel(None);
    state.commit_vertical_position();
    assert_eq!(state.plot_revision, 1);
}

#[test]
fn screen_paint_clears_full_surface_and_invalidates_visible_overlay() {
    let mut state = RecorderState::default();

    let plan = state.paint_screen(305, 279, true);

    assert_eq!(
        plan,
        ScreenPaintPlan {
            right: 304,
            bottom: 278,
            background_rgb: 0xFF_FF_FF,
            paint_plot: true,
            paint_readouts: true,
            invalidate_front_overlay: true,
        }
    );
    assert_eq!(state.last_screen_paint(), Some(plan));

    assert_eq!(state.paint_screen(0, 0, false).right, 0);
}

#[test]
fn resize_calculates_scaled_metric_and_available_plot_offset() {
    let mut state = RecorderState::default();

    assert_eq!(
        state.resize(RecorderResizeInput {
            ui_scale_percent: 150,
            header_height: None,
            compact_layout: false,
            reference_height: 20,
            plot_available: true,
        }),
        RecorderResizeLayout {
            scaled_text_metric: 6,
            plot_top: Some(24),
        }
    );
    assert_eq!(
        state
            .resize(RecorderResizeInput {
                ui_scale_percent: 100,
                header_height: Some(10),
                compact_layout: false,
                reference_height: 20,
                plot_available: true,
            })
            .plot_top,
        Some(30)
    );
    assert_eq!(
        state
            .resize(RecorderResizeInput {
                ui_scale_percent: 100,
                header_height: Some(10),
                compact_layout: true,
                reference_height: 20,
                plot_available: false,
            })
            .plot_top,
        None
    );
    assert_eq!(
        state.last_resize_layout(),
        Some(RecorderResizeLayout {
            scaled_text_metric: 4,
            plot_top: None,
        })
    );
}

#[test]
fn can_resize_enforces_content_aspect_and_screen_height() {
    let mut state = RecorderState::default();
    let base = RecorderCanResizeInput {
        proposed_width: 400,
        proposed_height: 500,
        current_width: 400,
        content_bottom: 150,
        content_top: 100,
        reference_width: 900,
        reference_height: 600,
        available_screen_height: 1_000,
    };

    let constrained = state.can_resize(base);
    assert_eq!(
        constrained,
        RecorderCanResizeResult {
            width: 600,
            height: 450,
            allowed: true,
        }
    );

    let rejected = state.can_resize(RecorderCanResizeInput {
        proposed_height: 50,
        ..base
    });
    assert!(!rejected.allowed);
    assert_eq!((rejected.width, rejected.height), (400, 50));

    let limited = state.can_resize(RecorderCanResizeInput {
        proposed_width: 900,
        proposed_height: 500,
        available_screen_height: 400,
        ..base
    });
    assert_eq!((limited.width, limited.height), (498, 360));
    assert_eq!(state.last_can_resize(), Some(limited));
}

#[test]
fn screen_double_click_routes_editable_targets_and_honors_guards() {
    let mut state = RecorderState::default();
    let input = ScreenDoubleClickInput {
        busy: false,
        plot_available: true,
        plot_locked: false,
        target: ScreenHitTarget::DiagramText,
    };

    assert_eq!(
        state.screen_double_clicked(input),
        ScreenDoubleClickAction::EditDiagramText
    );
    assert_eq!(
        state.screen_double_clicked(ScreenDoubleClickInput {
            target: ScreenHitTarget::Arrow,
            ..input
        }),
        ScreenDoubleClickAction::EditArrow
    );
    assert_eq!(
        state.screen_double_clicked(ScreenDoubleClickInput {
            plot_locked: true,
            ..input
        }),
        ScreenDoubleClickAction::None
    );
    assert_eq!(
        state.last_double_click_action(),
        ScreenDoubleClickAction::None
    );
}

#[test]
fn screen_mouse_down_forwards_complete_pointer_event_to_shared_host() {
    let mut state = RecorderState::default();
    let mut host = ScreenHost::default();
    let input = ScreenMouseDownInput {
        button: PointerButton::Primary,
        double_click: false,
        shift: true,
        control: false,
        x: 120,
        y: 45,
    };

    state.screen_mouse_down(input, &mut host);

    assert_eq!(host.down, Some(input));
    assert_eq!(state.last_screen_mouse_down(), Some(input));
}

#[test]
fn screen_mouse_move_forwards_complete_pointer_event_to_shared_host() {
    let mut state = RecorderState::default();
    let mut host = ScreenHost::default();
    let input = ScreenMouseMoveInput {
        modifiers: PointerModifiers {
            shift: true,
            control: false,
            alt: true,
        },
        pressed_buttons: PressedPointerButtons {
            primary: true,
            secondary: false,
            middle: true,
        },
        x: -12,
        y: 45,
    };

    state.screen_mouse_move(input, &mut host);

    assert_eq!(host.movement, Some(input));
    assert_eq!(state.last_screen_mouse_move(), Some(input));
}

#[test]
fn screen_mouse_up_delegates_without_event_arguments() {
    let mut state = RecorderState::default();
    let mut host = ScreenHost::default();

    state.screen_mouse_up(&mut host);

    assert_eq!(host.up_count, 1);
    assert_eq!(state.screen_mouse_up_count(), 1);
}

#[test]
fn destroy_saves_display_configuration_and_releases_owned_state() {
    let mut state = RecorderState {
        buffered_curve: Some(curve("buffered", CurveBounds::new(0.0, 1.0, 0.0, 1.0))),
        curves: vec!["curve".to_owned()],
        ..RecorderState::default()
    };
    state.paint_screen(10, 10, false);
    let mut host = DestroyHost::default();

    state.destroy(&mut host);

    assert_eq!(host.0, 1);
    assert!(state.destroyed());
    assert_eq!(state.channel_count(), 0);
    assert!(state.curves.is_empty());
    assert!(state.buffered_curve.is_none());
    assert!(state.last_screen_paint().is_none());
}

#[test]
fn start_is_idle_only_and_stop_retains_completed_result() {
    let mut state = RecorderState::default();
    state.start_acquisition();
    state.start_acquisition();
    assert!(state.acquisition_active);
    assert!(!state.acquisition_controls_enabled);
    assert_eq!(
        state.backend_commands,
        vec![BackendCommand::Start { code: 0x538 }]
    );

    state.latest_completed_curve = Some(curve("result", CurveBounds::new(0.0, 5.0, -2.0, 2.0)));
    state.stop_acquisition();
    assert!(!state.acquisition_active);
    assert!(state.acquisition_controls_enabled);
    assert_eq!(
        state.buffered_curve.as_ref().map(|curve| curve.id.as_str()),
        Some("result")
    );
}

#[test]
fn erase_is_local_or_forwarded_and_keeps_active_acquisition() {
    let mut state = RecorderState {
        acquisition_active: true,
        channels: vec![RecorderChannel {
            plot_attached: true,
            ..RecorderChannel::default()
        }],
        ..RecorderState::default()
    };
    state.erase_display();
    assert!(state.erase_requested);
    assert!(state.acquisition_active);
    assert!(!state.channels[0].plot_attached);

    let mut remote = RecorderState {
        route: ControlRoute::Remote,
        ..RecorderState::default()
    };
    remote.channels[0].plot_attached = true;
    remote.erase_display();
    assert!(!remote.erase_requested);
    assert!(remote.channels[0].plot_attached);
}

#[test]
fn cursor_handlers_select_toggle_and_wrap_without_moving_position() {
    let mut state = RecorderState {
        curves: vec!["one".to_owned(), "two".to_owned(), "three".to_owned()],
        cursor_a: PlotCursor {
            curve_index: Some(2),
            position: 4.5,
            ..PlotCursor::default()
        },
        ..RecorderState::default()
    };
    state.select_following_curve();
    assert_eq!(state.cursor_a.curve_index, Some(0));
    state.select_preceding_curve();
    assert_eq!(state.cursor_a.curve_index, Some(2));
    assert_close(state.cursor_a.position, 4.5);

    state.cursor_b.active = true;
    state.select_cursor_b(false);
    assert_eq!(state.selected_cursor, CursorSelection::A);
    state.select_cursor_b(true);
    assert!(state.cursor_on);
    state.set_selected_cursor_enabled(false);
    assert!(!state.cursor_b.active);
    state.select_cursor_a(true);
    assert!(!state.cursor_on);
}

#[test]
fn auto_scale_uses_only_attached_recorded_channels() {
    let usable = RecorderChannel {
        active: true,
        plot_attached: true,
        recorded_curve: Some(curve("a", CurveBounds::new(-5.0, 20.0, -4.0, 6.0))),
        ..RecorderChannel::default()
    };
    let skipped = RecorderChannel {
        plot_attached: false,
        recorded_curve: Some(curve(
            "hidden",
            CurveBounds::new(-100.0, 100.0, -100.0, 100.0),
        )),
        vertical_scale: 9.0,
        ..RecorderChannel::default()
    };
    let mut state = RecorderState {
        channels: vec![usable, skipped],
        plot_mode: PlotMode::YOverX,
        ..RecorderState::default()
    };
    state.auto_scale();
    assert_close(state.channels[0].vertical_scale, 2.0);
    assert_close(state.channels[1].vertical_scale, 9.0);
    assert_close(state.horizontal_scale, 5.0);
}

#[test]
fn mode_change_can_be_rejected_or_stop_and_rebuild() {
    let mut state = RecorderState {
        mode_change_allowed: false,
        ..RecorderState::default()
    };
    state.select_y_over_x();
    assert_eq!(state.plot_mode, PlotMode::YOverTime);

    state.mode_change_allowed = true;
    state.acquisition_active = true;
    state.x_source_scale = 2.2;
    state.cursor_a.cache_valid = true;
    state.select_y_over_x();
    assert_eq!(state.plot_mode, PlotMode::YOverX);
    assert_close(state.horizontal_scale, 5.0);
    assert!(!state.acquisition_active);
    assert!(!state.cursor_a.cache_valid);

    state.stored_time_scale = 0.15;
    state.select_y_over_time();
    assert_close(state.horizontal_scale, 0.2);
}
