use super::*;

#[test]
fn create_clears_only_the_settings_marker() {
    let mut window = Window {
        timeout_text: "25".to_owned(),
        settings_loaded: true,
        ..Window::default()
    };

    window.initialize_model_test_options();

    assert!(!window.settings_loaded);
    assert_eq!(window.timeout_text, "25");
}

#[test]
fn show_loads_both_settings_and_recovered_defaults() {
    let mut window = Window::default();

    window.load_model_test_options(StoredSettings::default());

    assert_eq!(window.timeout_text, "0");
    assert!(window.copy_reference_results);
    assert!(window.settings_loaded);
}

#[test]
fn accept_captures_timeout_and_checkbox_without_extra_range_check() {
    let mut window = Window {
        timeout_text: "-$80000000".to_owned(),
        copy_reference_results: false,
        ..Window::default()
    };

    assert_eq!(window.capture_model_test_options(), Ok(()));
    assert_eq!(
        window.accepted_request,
        Some(ModelTestOptionsRequest {
            timeout: i32::MIN,
            copy_reference_results: false,
        })
    );
}

#[test]
fn invalid_timeout_preserves_previous_staged_request() {
    let previous = ModelTestOptionsRequest {
        timeout: 60,
        copy_reference_results: true,
    };
    let mut window = Window {
        timeout_text: "invalid".to_owned(),
        accepted_request: Some(previous),
        ..Window::default()
    };

    assert!(window.capture_model_test_options().is_err());
    assert_eq!(window.accepted_request, Some(previous));
}

#[test]
fn update_routes_every_message_and_view_builds_each_error_state() {
    let mut window = Window::default();

    drop(window.view());
    drop(window.update(Message::TimeoutChanged("15".to_owned())));
    drop(window.update(Message::CopyReferenceResultsChanged(false)));
    drop(window.update(Message::Accept));
    assert_eq!(
        window.accepted_request,
        Some(ModelTestOptionsRequest {
            timeout: 15,
            copy_reference_results: false,
        })
    );
    assert_eq!(window.last_error, None);

    drop(window.update(Message::TimeoutChanged("invalid".to_owned())));
    drop(window.update(Message::Accept));
    assert!(window.last_error.is_some());
    drop(window.view());

    drop(window.update(Message::Cancel));
    drop(window.update(Message::Help));
}
