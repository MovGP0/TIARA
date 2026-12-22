use super::*;

#[derive(Default)]
struct RecordingPresenter {
    errors: Vec<ValidationError>,
}

impl ValidationMessagePresenter for RecordingPresenter {
    fn show(&mut self, error: ValidationError) {
        self.errors.push(error);
    }
}

fn populated_options() -> HdlOptions {
    HdlOptions {
        system_c: SystemCOptions {
            enabled: true,
            device_type: 9,
            device_name: "Controller".into(),
            other_type: "Custom".into(),
        },
        mix_hdl: true,
    }
}

#[test]
fn form_show_loads_all_values_and_clears_the_error_flag() {
    let mut window = Window {
        validation_error: true,
        ..Window::default()
    };

    window.load_from(&populated_options());

    assert!(window.system_c_enabled);
    assert_eq!(window.device_type_index, Some(8));
    assert_eq!(window.other_type, "Custom");
    assert_eq!(window.device_name, "Controller");
    assert!(window.mix_hdl);
    assert!(window.can_close());
}

#[test]
fn other_type_uses_utf16_units_and_has_first_error_priority() {
    let original = populated_options();
    let mut options = original.clone();
    let mut presenter = RecordingPresenter::default();
    let mut window = Window {
        system_c_enabled: true,
        other_type: "123456789012345😀".into(),
        device_name: String::new(),
        ..Window::default()
    };

    let result = window.commit(&mut options, &mut presenter);

    assert_eq!(result, Err(ValidationError::OtherTypeTooLong));
    assert_eq!(presenter.errors, [ValidationError::OtherTypeTooLong]);
    assert_eq!(options, original);
    assert!(!window.can_close());
}

#[test]
fn enabled_empty_name_rejects_without_trimming_or_partial_writes() {
    let original = populated_options();
    let mut options = original.clone();
    let mut presenter = RecordingPresenter::default();
    let mut empty = Window {
        system_c_enabled: true,
        device_name: String::new(),
        ..Window::default()
    };

    assert_eq!(
        empty.commit(&mut options, &mut presenter),
        Err(ValidationError::DeviceNameEmpty)
    );
    assert_eq!(options, original);

    let mut spaces = Window {
        system_c_enabled: true,
        device_name: "   ".into(),
        ..Window::default()
    };
    assert_eq!(spaces.commit(&mut options, &mut presenter), Ok(()));
    assert_eq!(options.system_c.device_name, "   ");
}

#[test]
fn disabled_system_c_skips_text_validation_and_commits_every_field() {
    let mut options = populated_options();
    let mut presenter = RecordingPresenter::default();
    let mut window = Window {
        system_c_enabled: false,
        device_type_index: None,
        other_type: "12345678901234567".into(),
        device_name: String::new(),
        mix_hdl: false,
        validation_error: true,
        requested_action: None,
    };

    assert_eq!(window.commit(&mut options, &mut presenter), Ok(()));
    assert!(!options.system_c.enabled);
    assert_eq!(options.system_c.device_type, 0);
    assert_eq!(options.system_c.other_type, "12345678901234567");
    assert_eq!(options.system_c.device_name, "");
    assert!(!options.mix_hdl);
    assert!(presenter.errors.is_empty());
    assert!(window.can_close());
}

#[test]
fn close_stays_blocked_after_cancel_until_a_valid_ok_attempt() {
    let mut options = populated_options();
    let mut presenter = RecordingPresenter::default();
    let mut window = Window {
        system_c_enabled: true,
        device_name: String::new(),
        ..Window::default()
    };

    assert!(window.commit(&mut options, &mut presenter).is_err());
    let _ = window.update(Message::CancelRequested);
    assert_eq!(
        window.take_requested_action(),
        Some(RequestedAction::Cancel)
    );
    assert!(!window.can_close());

    window.device_name = "MCU".into();
    assert!(window.commit(&mut options, &mut presenter).is_ok());
    assert!(window.can_close());
}

#[test]
fn update_records_commit_request_separately_from_caller_owned_options() {
    let mut window = Window::default();

    let _ = window.update(Message::SystemCChanged(true));
    let _ = window.update(Message::DeviceTypeSelected(4));
    let _ = window.update(Message::CommitRequested);

    assert!(window.system_c_enabled);
    assert_eq!(window.device_type_index, Some(4));
    assert_eq!(
        window.take_requested_action(),
        Some(RequestedAction::Commit)
    );
    assert_eq!(window.take_requested_action(), None);
}
