use super::*;
use model::{
    PlotMode, RecorderCanResizeInput, RecorderCloseAction, RecorderModelKind, RecorderResizeInput,
    ScreenDoubleClickAction, ScreenDoubleClickInput, ScreenHitTarget,
};

fn creation_config() -> RecorderCreationConfig {
    RecorderCreationConfig {
        model_kind: RecorderModelKind::Standard,
        channels: Vec::new(),
        x_source_count: 2,
        time_scale: 1.0,
        x_source_scale: 2.0,
        horizontal_position: 0.0,
    }
}

#[test]
fn update_routes_setup_messages() {
    let mut window = Window::default();

    window.update(&Message::TextChanged(0, "cursor-a".to_owned()));
    window.update(&Message::TextChanged(99, "ignored".to_owned()));
    window.update(&Message::Created(creation_config()));

    assert_eq!(window.values[0], "cursor-a");
    assert!(window.recorder.creation_state().model_initialized);
    assert_eq!(window.recorder.channel_count(), 1);
}

#[test]
fn update_routes_horizontal_control_messages() {
    let mut window = Window::default();
    window.update(&Message::Created(creation_config()));

    window.update(&Message::HorizontalPositionKeyPressed {
        key: '\r',
        text: "1".to_owned(),
    });
    window.update(&Message::HorizontalPositionExited("2".to_owned()));
    window.update(&Message::HorizontalPositionError);
    window.update(&Message::HorizontalPositionDown);
    window.update(&Message::HorizontalPositionUp);
    window.update(&Message::HorizontalPositionEnd);
    window.update(&Message::XSensitivityUp);
    window.update(&Message::XSensitivityDown);
    window.update(&Message::XSensitivityEnd);

    assert!(window.recorder.horizontal_plot_bounds().is_some());
    assert_eq!(window.recorder.horizontal_scale_index(), 0);
}

#[test]
fn update_routes_cursor_control_messages() {
    let mut window = Window::default();
    window
        .recorder
        .replace_curve_names(["first".to_owned(), "second".to_owned()]);

    window.update(&Message::CursorLeftMouseDown {
        primary_button: true,
    });
    window.update(&Message::CursorLeftMouseUp {
        primary_button: true,
    });
    window.update(&Message::CursorRightMouseDown {
        primary_button: true,
    });
    window.update(&Message::CursorRightMouseUp {
        primary_button: true,
    });
    window.update(&Message::PreviousCurve);
    window.update(&Message::NextCurve);
    window.update(&Message::CursorOnChanged(true));
    assert!(window.recorder.cursor_on());
    window.update(&Message::SelectCursorA);
    window.update(&Message::SelectCursorB);

    assert!(!window.recorder.cursor_on());
    assert!(window.recorder.last_cursor_release().is_some());
}

#[test]
fn update_routes_recording_control_messages() {
    let mut window = Window::default();
    window.update(&Message::Created(creation_config()));
    window
        .recorder
        .set_recording_interval_steps([0.01, 0.1, 1.0]);

    window.update(&Message::ChannelSelected(Some(0)));
    window.update(&Message::XSourceSelected(Some(1)));
    window.update(&Message::RecordingModeSelected(Some(RecordingMode::Rms)));
    window.update(&Message::RecordingIntervalUp);
    window.update(&Message::RecordingIntervalDown);
    window.update(&Message::RecordingIntervalKeyPressed {
        key: '\r',
        text: "100m".to_owned(),
    });
    window.update(&Message::RecordingIntervalExited("1".to_owned()));
    window.update(&Message::RecordingIntervalError);
    window.update(&Message::ChannelOnChanged(true));
    window.update(&Message::YSensitivityUp);
    window.update(&Message::YSensitivityDown);
    window.update(&Message::YSensitivityEnd);

    assert_eq!(window.recorder.selected_channel(), Some(0));
    assert_eq!(window.recorder.selected_x_source(), Some(1));
    assert_eq!(
        window.recorder.selected_recording_mode(),
        Some(RecordingMode::Rms)
    );
    assert!(window.recorder.channel_on());
    assert!(window.recorder.vertical_plot_bounds().is_some());
}

#[test]
fn update_routes_window_lifecycle_messages() {
    let mut window = Window::default();

    window.update(&Message::Shown {
        current_width: 640,
        current_height: 480,
        saved_width: 600,
        saved_height: 400,
    });
    assert!(window.recorder.visible());
    window.update(&Message::Hidden);
    assert!(!window.recorder.visible());

    window.update(&Message::CloseQueried {
        application_exiting: false,
        current_decision: true,
    });
    window.update(&Message::CloseRequested);
    window.update(&Message::VerticalPositionUp);
    window.update(&Message::VerticalPositionDown);
    window.update(&Message::VerticalPositionEnd);
    window.update(&Message::ScreenPaint {
        width: 320,
        height: 200,
        front_overlay_visible: true,
    });
    window.update(&Message::Resized(RecorderResizeInput {
        ui_scale_percent: 100,
        header_height: Some(24),
        compact_layout: false,
        reference_height: 480,
        plot_available: true,
    }));
    window.update(&Message::CanResize(RecorderCanResizeInput {
        proposed_width: 640,
        proposed_height: 480,
        current_width: 600,
        content_bottom: 420,
        content_top: 20,
        reference_width: 600,
        reference_height: 400,
        available_screen_height: 1080,
    }));
    window.update(&Message::ScreenDoubleClicked(ScreenDoubleClickInput {
        busy: false,
        plot_available: true,
        plot_locked: false,
        target: ScreenHitTarget::HorizontalAxis,
    }));

    assert_eq!(window.recorder.close_action(), RecorderCloseAction::Free);
    assert!(window.recorder.last_screen_paint().is_some());
    assert!(window.recorder.last_resize_layout().is_some());
    assert!(window.recorder.last_can_resize().is_some());
    assert_eq!(
        window.recorder.last_double_click_action(),
        ScreenDoubleClickAction::EditHorizontalAxis
    );
}

#[test]
fn update_routes_acquisition_and_data_messages() {
    let mut window = Window::default();

    window.update(&Message::Start);
    assert!(window.recorder.acquisition_active());
    window.update(&Message::Stop);
    assert!(!window.recorder.acquisition_active());
    window.update(&Message::Erase);
    window.update(&Message::AutoScale);
    window.update(&Message::LoadData);
    window.update(&Message::SaveData);
    window.update(&Message::SelectYOverX);
    assert_eq!(window.recorder.plot_mode(), PlotMode::YOverX);
    window.update(&Message::SelectYOverTime);
    assert_eq!(window.recorder.plot_mode(), PlotMode::YOverTime);
}

#[test]
fn iced_messages_route_to_recorder_state_without_a_live_window() {
    let mut window = Window::default();

    window.update(&Message::ChannelOnChanged(true));
    window.update(&Message::Start);

    assert!(window.recorder.channel_on());
    assert!(window.recorder.acquisition_active());
}
