use super::*;

#[test]
fn iced_design_control_messages_route_through_update() {
    let mut window = Window::default();

    assert!(window.update(Message::TextChanged(0, "-6".to_owned())));
    assert!(window.update(Message::FilterTypeSelected(FilterType::Highpass)));
    assert!(window.update(Message::ApproximationChanged));
    assert!(window.update(Message::ActiveModeSelected(ActiveMode::Passive)));
    assert!(window.update(Message::OpampSelected(OpampType::Standard)));
    assert!(window.update(Message::BuildTargetSelected(BuildTarget::Macro)));

    assert_eq!(window.filter_type, FilterType::Highpass);
    assert_eq!(window.active_mode, ActiveMode::Passive);
    assert_eq!(window.opamp, OpampType::Standard);
    assert_eq!(window.build_target, BuildTarget::Macro);
}

#[test]
fn iced_defaults_spin_and_command_messages_route_through_update() {
    let mut window = Window::default();

    assert!(window.update(Message::LoadDefaults));
    assert!(window.defaults_confirmation_pending);
    assert!(window.update(Message::DefaultsDecision(false)));
    assert!(window.update(Message::LoadDefaults));
    assert!(window.update(Message::DefaultsDecision(true)));

    assert!(window.update(Message::FirstValueSpinDown));
    assert!(window.update(Message::FirstValueSpinUp));
    for index in 0..6 {
        assert!(window.update(Message::SpinValue(index, SpinDirection::Decrease)));
        assert!(window.update(Message::SpinValue(index, SpinDirection::Increase)));
    }

    assert!(window.update(Message::Accept));
    assert!(window.update(Message::NoOp));
}

#[test]
fn every_filter_type_is_displayable_and_the_window_builds_its_view() {
    for filter_type in FilterType::ALL {
        assert!(!filter_type.to_string().is_empty());
    }

    let window = Window::default();
    let _ = window.view();
}

#[test]
fn settings_xml_keeps_all_raw_text_and_selector_indexes() {
    let window = Window {
        values: ["-3.0", "-50", "10k", "100k", "retained one", "retained two"].map(str::to_owned),
        active_mode: ActiveMode::Passive,
        opamp: OpampType::Standard,
        build_target: BuildTarget::Macro,
        ..Window::default()
    };
    let mut xml = Vec::new();
    window.write_settings(&mut xml).expect("serialize settings");
    let document = XmlElement::parse(xml.as_slice()).expect("parse serialized XML");
    assert_eq!(document.attributes["FloatEdit0"], "-3.0");
    assert_eq!(document.attributes["FloatEdit4"], "retained one");
    assert_eq!(document.attributes["FloatEdit5"], "retained two");
    assert_eq!(document.attributes["Type"], "0");
    assert_eq!(document.attributes["Active"], "1");
    assert_eq!(document.attributes["Opamp"], "1");
    assert_eq!(document.attributes["Build"], "1");
}

#[test]
fn loaded_settings_change_controls_but_not_staged_preview() {
    let mut window = Window::default();
    let previous_specification = window.staged_specification.clone();
    let previous_refresh_count = window.preview_refresh_count;
    let xml = br#"<filter Type="2" Active="1" Opamp="1" Build="1" FloatEdit0="-50" FloatEdit1="-3" FloatEdit2="1k" FloatEdit3="20k" FloatEdit4="40k" FloatEdit5="100k"/>"#;
    let settings = Window::parse_settings(xml.as_slice()).expect("parse settings");
    window
        .apply_loaded_settings(&settings)
        .expect("apply loaded settings");
    assert_eq!(window.filter_type, FilterType::Bandpass);
    assert_eq!(
        window.values,
        ["-50", "-3", "1000", "20000", "40000", "100000"]
    );
    assert!(window.fields.iter().all(|field| field.visible));
    assert_eq!(window.staged_specification, previous_specification);
    assert_eq!(window.preview_refresh_count, previous_refresh_count);
    let expected_rate = 47.0 / 20.0_f64.log10();
    assert!((window.roll_off_rates[0].expect("first rate") - expected_rate).abs() < 1e-9);
}

#[test]
fn defaults_confirmation_has_an_exact_no_op_and_lowpass_yes_path() {
    let mut window = Window {
        filter_type: FilterType::Bandstop,
        ..Window::default()
    };
    window.apply_selected_type(true);
    let values = window.values.clone();
    let refresh_count = window.preview_refresh_count;
    window.answer_defaults_confirmation(false);
    assert_eq!(window.filter_type, FilterType::Bandstop);
    assert_eq!(window.values, values);
    assert_eq!(window.preview_refresh_count, refresh_count);
    window.answer_defaults_confirmation(true);
    assert_eq!(window.filter_type, FilterType::Lowpass);
    assert_eq!(&window.values[..4], ["-3", "-50", "10000", "100000"]);
    assert_eq!(window.active_mode, ActiveMode::Active);
    assert_eq!(window.opamp, OpampType::Ideal);
    assert_eq!(window.build_target, BuildTarget::Circuit);
    assert_eq!(window.preview_refresh_count, refresh_count + 1);
    assert_eq!(window.roll_off_rates[0], Some(-47.0));
}

#[test]
fn first_spin_down_adds_captured_tenth_and_refreshes_at_upper_limit() {
    let mut window = Window::default();
    "-10".clone_into(&mut window.values[0]);
    let refresh_count = window.preview_refresh_count;

    window
        .spin_first_value_down()
        .expect("spin value within limits");

    assert_eq!(window.values[0], "-9.7");
    assert_eq!(window.preview_refresh_count, refresh_count + 1);

    "-3".clone_into(&mut window.values[0]);
    window
        .spin_first_value_down()
        .expect("out-of-range candidate keeps current value");
    assert_eq!(window.values[0], "-3");
    assert_eq!(window.preview_refresh_count, refresh_count + 2);
}

#[test]
fn first_spin_up_subtracts_captured_tenth_and_refreshes_at_lower_limit() {
    let mut window = Window::default();
    "-10".clone_into(&mut window.values[0]);
    let refresh_count = window.preview_refresh_count;

    window
        .spin_first_value_up()
        .expect("spin value within limits");

    assert_eq!(window.values[0], "-10.3");
    assert_eq!(window.preview_refresh_count, refresh_count + 1);

    "-30".clone_into(&mut window.values[0]);
    window
        .spin_first_value_up()
        .expect("out-of-range candidate keeps current value");
    assert_eq!(window.values[0], "-30");
    assert_eq!(window.preview_refresh_count, refresh_count + 2);
}

#[test]
fn second_spin_down_adds_captured_tenth_and_refreshes_at_upper_limit() {
    let mut window = Window::default();
    "-100".clone_into(&mut window.values[1]);
    let refresh_count = window.preview_refresh_count;

    window
        .spin_second_value_down()
        .expect("spin value within limits");

    assert_eq!(window.values[1], "-95");
    assert_eq!(window.preview_refresh_count, refresh_count + 1);

    "-3".clone_into(&mut window.values[1]);
    window
        .spin_second_value_down()
        .expect("out-of-range candidate keeps current value");
    assert_eq!(window.values[1], "-3");
    assert_eq!(window.preview_refresh_count, refresh_count + 2);
}

#[test]
fn second_spin_up_subtracts_captured_tenth_and_refreshes_at_lower_limit() {
    let mut window = Window::default();
    "-100".clone_into(&mut window.values[1]);
    let refresh_count = window.preview_refresh_count;

    window
        .spin_second_value_up()
        .expect("spin value within limits");

    assert_eq!(window.values[1], "-105");
    assert_eq!(window.preview_refresh_count, refresh_count + 1);

    "-300".clone_into(&mut window.values[1]);
    window
        .spin_second_value_up()
        .expect("out-of-range candidate keeps current value");
    assert_eq!(window.values[1], "-300");
    assert_eq!(window.preview_refresh_count, refresh_count + 2);
}

#[test]
fn third_spin_down_uses_decrease_direction_and_frequency_lower_limit() {
    let mut window = Window::default();
    "20000".clone_into(&mut window.values[2]);
    let refresh_count = window.preview_refresh_count;

    window
        .spin_third_value_down()
        .expect("spin value within limits");

    assert_eq!(window.values[2], "19000");
    assert_eq!(window.preview_refresh_count, refresh_count + 1);

    "100".clone_into(&mut window.values[2]);
    window
        .spin_third_value_down()
        .expect("out-of-range candidate keeps current value");
    assert_eq!(window.values[2], "100");
    assert_eq!(window.preview_refresh_count, refresh_count + 2);
}

#[test]
fn third_spin_up_uses_increase_direction_and_frequency_upper_limit() {
    let mut window = Window::default();
    "20000".clone_into(&mut window.values[2]);
    let refresh_count = window.preview_refresh_count;

    window
        .spin_third_value_up()
        .expect("spin value within limits");

    assert_eq!(window.values[2], "21000");
    assert_eq!(window.preview_refresh_count, refresh_count + 1);

    "1000000".clone_into(&mut window.values[2]);
    window
        .spin_third_value_up()
        .expect("out-of-range candidate keeps current value");
    assert_eq!(window.values[2], "1000000");
    assert_eq!(window.preview_refresh_count, refresh_count + 2);
}

#[test]
fn fourth_spin_down_uses_decrease_direction_and_frequency_lower_limit() {
    let mut window = Window::default();
    "20000".clone_into(&mut window.values[3]);
    let refresh_count = window.preview_refresh_count;

    window
        .spin_fourth_value_down()
        .expect("spin value within limits");

    assert_eq!(window.values[3], "10000");
    assert_eq!(window.preview_refresh_count, refresh_count + 1);

    "100".clone_into(&mut window.values[3]);
    window
        .spin_fourth_value_down()
        .expect("out-of-range candidate keeps current value");
    assert_eq!(window.values[3], "100");
    assert_eq!(window.preview_refresh_count, refresh_count + 2);
}

#[test]
fn fourth_spin_up_uses_increase_direction_and_frequency_upper_limit() {
    let mut window = Window::default();
    "20000".clone_into(&mut window.values[3]);
    let refresh_count = window.preview_refresh_count;

    window
        .spin_fourth_value_up()
        .expect("spin value within limits");

    assert_eq!(window.values[3], "30000");
    assert_eq!(window.preview_refresh_count, refresh_count + 1);

    "1000000".clone_into(&mut window.values[3]);
    window
        .spin_fourth_value_up()
        .expect("out-of-range candidate keeps current value");
    assert_eq!(window.values[3], "1000000");
    assert_eq!(window.preview_refresh_count, refresh_count + 2);
}

#[test]
fn fifth_spin_down_uses_decrease_direction_and_frequency_lower_limit() {
    assert_eq!(
        spin_button_directions(4),
        (SpinDirection::Decrease, SpinDirection::Increase)
    );

    let mut window = Window {
        filter_type: FilterType::Bandpass,
        ..Window::default()
    };
    window.apply_selected_type(true);
    "20000".clone_into(&mut window.values[4]);
    let refresh_count = window.preview_refresh_count;

    window
        .spin_fifth_value_down()
        .expect("spin value within limits");

    assert_eq!(window.values[4], "16000");
    assert_eq!(window.preview_refresh_count, refresh_count + 1);

    "100".clone_into(&mut window.values[4]);
    window
        .spin_fifth_value_down()
        .expect("out-of-range candidate keeps current value");
    assert_eq!(window.values[4], "100");
    assert_eq!(window.preview_refresh_count, refresh_count + 2);
}

#[test]
fn fifth_spin_up_uses_increase_direction_and_frequency_upper_limit() {
    assert_eq!(
        spin_button_directions(4),
        (SpinDirection::Decrease, SpinDirection::Increase)
    );

    let mut window = Window {
        filter_type: FilterType::Bandpass,
        ..Window::default()
    };
    window.apply_selected_type(true);
    "20000".clone_into(&mut window.values[4]);
    let refresh_count = window.preview_refresh_count;

    window
        .spin_fifth_value_up()
        .expect("spin value within limits");

    assert_eq!(window.values[4], "24000");
    assert_eq!(window.preview_refresh_count, refresh_count + 1);

    "1000000".clone_into(&mut window.values[4]);
    window
        .spin_fifth_value_up()
        .expect("out-of-range candidate keeps current value");
    assert_eq!(window.values[4], "1000000");
    assert_eq!(window.preview_refresh_count, refresh_count + 2);
}

#[test]
fn sixth_spin_down_uses_decrease_direction_and_frequency_lower_limit() {
    assert_eq!(
        spin_button_directions(5),
        (SpinDirection::Decrease, SpinDirection::Increase)
    );

    let mut window = Window {
        filter_type: FilterType::Bandpass,
        ..Window::default()
    };
    window.apply_selected_type(true);
    "20000".clone_into(&mut window.values[5]);
    let refresh_count = window.preview_refresh_count;

    window
        .spin_sixth_value_down()
        .expect("spin value within limits");

    assert_eq!(window.values[5], "10000");
    assert_eq!(window.preview_refresh_count, refresh_count + 1);

    "100".clone_into(&mut window.values[5]);
    window
        .spin_sixth_value_down()
        .expect("out-of-range candidate keeps current value");
    assert_eq!(window.values[5], "100");
    assert_eq!(window.preview_refresh_count, refresh_count + 2);
}

#[test]
fn sixth_spin_up_uses_increase_direction_and_frequency_upper_limit() {
    assert_eq!(
        spin_button_directions(5),
        (SpinDirection::Decrease, SpinDirection::Increase)
    );

    let mut window = Window {
        filter_type: FilterType::Bandpass,
        ..Window::default()
    };
    window.apply_selected_type(true);
    "20000".clone_into(&mut window.values[5]);
    let refresh_count = window.preview_refresh_count;

    window
        .spin_sixth_value_up()
        .expect("spin value within limits");

    assert_eq!(window.values[5], "30000");
    assert_eq!(window.preview_refresh_count, refresh_count + 1);

    "1000000".clone_into(&mut window.values[5]);
    window
        .spin_sixth_value_up()
        .expect("out-of-range candidate keeps current value");
    assert_eq!(window.values[5], "1000000");
    assert_eq!(window.preview_refresh_count, refresh_count + 2);
}

#[test]
fn close_query_rejects_one_request_and_clears_the_block() {
    let mut window = Window {
        close_blocked: true,
        ..Window::default()
    };

    assert!(!window.update(Message::CloseRequested));
    assert!(window.update(Message::CloseRequested));
}

#[test]
fn form_initialization_resets_transient_state_and_loads_selected_defaults() {
    let mut window = Window {
        defaults_confirmation_pending: true,
        close_blocked: true,
        host_values_loaded: true,
        preview_activation: PreviewActivation::Pending,
        filter_type: FilterType::Highpass,
        ..Window::default()
    };
    assert!(window.staged_specification.is_some());

    window.initialize_form();

    assert!(!window.defaults_confirmation_pending);
    assert!(!window.close_blocked);
    assert!(!window.host_values_loaded);
    assert_eq!(window.preview_activation, PreviewActivation::Inactive);
    assert!(window.staged_specification.is_none());
    assert_eq!(&window.values[..4], ["-50", "-3", "10000", "100000"]);
    assert_eq!(window.spin_bases[..4], [-50.0, -3.0, 10_000.0, 100_000.0]);
    assert_eq!(window.fields[0].label, "Stopband gain [dB]");
}

#[test]
fn form_destroy_consumes_all_dialog_owned_state() {
    let window = Window::default();

    window.on_destroy();
}

#[test]
fn form_show_loads_defaults_only_without_host_values_and_always_refreshes() {
    let mut default_window = Window::default();
    "-10".clone_into(&mut default_window.values[0]);
    let default_refresh_count = default_window.preview_refresh_count;

    default_window
        .on_show()
        .expect("show default specification");

    assert_eq!(default_window.values[0], "-3");
    assert_eq!(
        default_window.preview_refresh_count,
        default_refresh_count + 1
    );

    let mut host_window = Window {
        host_values_loaded: true,
        ..Window::default()
    };
    "-10".clone_into(&mut host_window.values[0]);
    let host_refresh_count = host_window.preview_refresh_count;

    host_window.on_show().expect("show host specification");

    assert_eq!(host_window.values[0], "-10");
    assert_eq!(host_window.preview_refresh_count, host_refresh_count + 1);
}

#[test]
fn form_activation_is_a_no_op_until_preview_activation_is_pending() {
    let mut window = Window::default();

    window.on_activate();
    assert_eq!(window.preview_activation, PreviewActivation::Inactive);

    window.defer_preview_activation();
    window.on_activate();
    assert_eq!(window.preview_activation, PreviewActivation::Active);
}

#[test]
fn activation_timer_deactivates_preview_and_returns_focus_task() {
    let mut window = Window::default();
    window.defer_preview_activation();
    window.on_activate();
    assert_eq!(window.preview_activation, PreviewActivation::Active);

    let _focus_task = window.on_activation_timer(window::Id::unique());

    assert_eq!(window.preview_activation, PreviewActivation::Inactive);
}

#[test]
fn first_value_enter_recalculates_the_roll_off_display() {
    let mut window = Window::default();
    "-10".clone_into(&mut window.values[0]);

    window.first_value_entered();

    let expected = -40.0 / 10.0_f64.log10();
    assert!((window.roll_off_rates[0].expect("roll-off rate") - expected).abs() < 1e-9);
}

#[test]
fn second_value_enter_recalculates_the_roll_off_display() {
    let mut window = Window::default();
    "-40".clone_into(&mut window.values[1]);

    window.second_value_entered();

    let expected = -37.0 / 10.0_f64.log10();
    assert!((window.roll_off_rates[0].expect("roll-off rate") - expected).abs() < 1e-9);
}

#[test]
fn third_value_enter_recalculates_the_roll_off_display() {
    let mut window = Window::default();
    "2000".clone_into(&mut window.values[2]);

    window.third_value_entered();

    let expected = -47.0 / 50.0_f64.log10();
    assert!((window.roll_off_rates[0].expect("roll-off rate") - expected).abs() < 1e-9);
}

#[test]
fn fourth_value_enter_recalculates_the_roll_off_display() {
    let mut window = Window::default();
    "200k".clone_into(&mut window.values[3]);

    window.fourth_value_entered();

    let expected = -47.0 / 20.0_f64.log10();
    assert!((window.roll_off_rates[0].expect("roll-off rate") - expected).abs() < 1e-9);
}

#[test]
fn fifth_value_enter_recalculates_the_band_roll_off_display() {
    let mut window = Window {
        filter_type: FilterType::Bandpass,
        ..Window::default()
    };
    window.apply_selected_type(true);
    "200k".clone_into(&mut window.values[5]);

    window.fifth_value_entered();

    assert!((window.roll_off_rates[1].expect("second roll-off rate") - 47.0).abs() < 1e-9);
}

#[test]
fn sixth_value_enter_recalculates_the_band_roll_off_display() {
    let mut window = Window {
        filter_type: FilterType::Bandpass,
        ..Window::default()
    };
    window.apply_selected_type(true);
    "400k".clone_into(&mut window.values[5]);

    window.sixth_value_entered();

    let expected = 47.0 / 20.0_f64.log10();
    assert!((window.roll_off_rates[1].expect("second roll-off rate") - expected).abs() < 1e-9);
}

#[test]
fn first_value_error_latches_the_first_message_until_close_query() {
    let mut window = Window::default();

    assert!(window.update(Message::FirstValueError("first error".to_owned())));
    assert!(window.update(Message::FirstValueError("second error".to_owned())));
    assert_eq!(window.status, "first error");
    assert!(!window.update(Message::CloseRequested));

    assert!(window.update(Message::FirstValueError("third error".to_owned())));
    assert_eq!(window.status, "third error");
}

#[test]
fn second_value_error_uses_the_shared_frame_latch() {
    let mut window = Window::default();

    assert!(window.update(Message::FirstValueError("first control".to_owned())));
    assert!(window.update(Message::SecondValueError("second control".to_owned())));
    assert_eq!(window.status, "first control");
    assert!(!window.update(Message::CloseRequested));

    assert!(window.update(Message::SecondValueError("second retry".to_owned())));
    assert_eq!(window.status, "second retry");
}

#[test]
fn third_value_error_uses_the_shared_frame_latch() {
    let mut window = Window::default();

    assert!(window.update(Message::SecondValueError("second control".to_owned())));
    assert!(window.update(Message::ThirdValueError("third control".to_owned())));
    assert_eq!(window.status, "second control");
    assert!(!window.update(Message::CloseRequested));

    assert!(window.update(Message::ThirdValueError("third retry".to_owned())));
    assert_eq!(window.status, "third retry");
}

#[test]
fn fourth_value_error_uses_the_shared_frame_latch() {
    let mut window = Window::default();

    assert!(window.update(Message::ThirdValueError("third control".to_owned())));
    assert!(window.update(Message::FourthValueError("fourth control".to_owned())));
    assert_eq!(window.status, "third control");
    assert!(!window.update(Message::CloseRequested));

    assert!(window.update(Message::FourthValueError("fourth retry".to_owned())));
    assert_eq!(window.status, "fourth retry");
}

#[test]
fn fifth_value_error_uses_the_shared_frame_latch() {
    let mut window = Window::default();

    assert!(window.update(Message::FourthValueError("fourth control".to_owned())));
    assert!(window.update(Message::FifthValueError("fifth control".to_owned())));
    assert_eq!(window.status, "fourth control");
    assert!(!window.update(Message::CloseRequested));

    assert!(window.update(Message::FifthValueError("fifth retry".to_owned())));
    assert_eq!(window.status, "fifth retry");
}

#[test]
fn sixth_value_error_uses_the_shared_frame_latch() {
    let mut window = Window::default();

    assert!(window.update(Message::FifthValueError("fifth control".to_owned())));
    assert!(window.update(Message::SixthValueError("sixth control".to_owned())));
    assert_eq!(window.status, "fifth control");
    assert!(!window.update(Message::CloseRequested));

    assert!(window.update(Message::SixthValueError("sixth retry".to_owned())));
    assert_eq!(window.status, "sixth retry");
}

#[test]
fn first_value_exit_refreshes_the_full_staged_specification() {
    let mut window = Window::default();
    "-10".clone_into(&mut window.values[0]);
    let previous_specification = window.staged_specification.clone();
    let refresh_count = window.preview_refresh_count;

    window.first_value_exited().expect("refresh staged preview");

    assert_ne!(window.staged_specification, previous_specification);
    assert_eq!(window.preview_refresh_count, refresh_count + 1);
    let FilterParameters::Lowpass {
        passband_gain_db, ..
    } = &window
        .staged_specification
        .as_ref()
        .expect("staged specification")
        .parameters
    else {
        panic!("expected Lowpass staged parameters");
    };
    assert!((*passband_gain_db - -10.0).abs() <= f64::EPSILON);
}

#[test]
fn second_value_exit_refreshes_the_full_staged_specification() {
    let mut window = Window::default();
    "-40".clone_into(&mut window.values[1]);
    let previous_specification = window.staged_specification.clone();
    let refresh_count = window.preview_refresh_count;

    window
        .second_value_exited()
        .expect("refresh staged preview");

    assert_ne!(window.staged_specification, previous_specification);
    assert_eq!(window.preview_refresh_count, refresh_count + 1);
    let FilterParameters::Lowpass {
        stopband_gain_db, ..
    } = &window
        .staged_specification
        .as_ref()
        .expect("staged specification")
        .parameters
    else {
        panic!("expected Lowpass staged parameters");
    };
    assert!((*stopband_gain_db - -40.0).abs() <= f64::EPSILON);
}

#[test]
fn third_value_exit_refreshes_the_full_staged_specification() {
    let mut window = Window::default();
    "20k".clone_into(&mut window.values[2]);
    let previous_specification = window.staged_specification.clone();
    let refresh_count = window.preview_refresh_count;

    window.third_value_exited().expect("refresh staged preview");

    assert_ne!(window.staged_specification, previous_specification);
    assert_eq!(window.preview_refresh_count, refresh_count + 1);
    let FilterParameters::Lowpass {
        passband_frequency_hz,
        ..
    } = &window
        .staged_specification
        .as_ref()
        .expect("staged specification")
        .parameters
    else {
        panic!("expected Lowpass staged parameters");
    };
    assert!((*passband_frequency_hz - 20_000.0).abs() <= f64::EPSILON);
}

#[test]
fn fourth_value_exit_refreshes_the_full_staged_specification() {
    let mut window = Window::default();
    "200k".clone_into(&mut window.values[3]);
    let previous_specification = window.staged_specification.clone();
    let refresh_count = window.preview_refresh_count;

    window
        .fourth_value_exited()
        .expect("refresh staged preview");

    assert_ne!(window.staged_specification, previous_specification);
    assert_eq!(window.preview_refresh_count, refresh_count + 1);
    let FilterParameters::Lowpass {
        stopband_frequency_hz,
        ..
    } = &window
        .staged_specification
        .as_ref()
        .expect("staged specification")
        .parameters
    else {
        panic!("expected Lowpass staged parameters");
    };
    assert!((*stopband_frequency_hz - 200_000.0).abs() <= f64::EPSILON);
}

#[test]
fn fifth_value_exit_refreshes_the_full_staged_specification() {
    let mut window = Window {
        filter_type: FilterType::Bandpass,
        ..Window::default()
    };
    window.apply_selected_type(true);
    window.refresh_staged_preview().expect("initial preview");
    "50k".clone_into(&mut window.values[4]);
    let previous_specification = window.staged_specification.clone();
    let refresh_count = window.preview_refresh_count;

    window.fifth_value_exited().expect("refresh staged preview");

    assert_ne!(window.staged_specification, previous_specification);
    assert_eq!(window.preview_refresh_count, refresh_count + 1);
    let FilterParameters::Bandpass {
        passband_frequencies_hz,
        ..
    } = &window
        .staged_specification
        .as_ref()
        .expect("staged specification")
        .parameters
    else {
        panic!("expected Bandpass staged parameters");
    };
    assert!((passband_frequencies_hz[1] - 50_000.0).abs() <= f64::EPSILON);
}

#[test]
fn sixth_value_exit_refreshes_the_full_staged_specification() {
    let mut window = Window {
        filter_type: FilterType::Bandpass,
        ..Window::default()
    };
    window.apply_selected_type(true);
    window.refresh_staged_preview().expect("initial preview");
    "200k".clone_into(&mut window.values[5]);
    let previous_specification = window.staged_specification.clone();
    let refresh_count = window.preview_refresh_count;

    window.sixth_value_exited().expect("refresh staged preview");

    assert_ne!(window.staged_specification, previous_specification);
    assert_eq!(window.preview_refresh_count, refresh_count + 1);
    let FilterParameters::Bandpass {
        stopband_frequencies_hz,
        ..
    } = &window
        .staged_specification
        .as_ref()
        .expect("staged specification")
        .parameters
    else {
        panic!("expected Bandpass staged parameters");
    };
    assert!((stopband_frequencies_hz[1] - 200_000.0).abs() <= f64::EPSILON);
}

#[test]
fn canceled_load_and_save_selections_are_no_ops() {
    let mut window = Window::default();
    "unchanged".clone_into(&mut window.status);
    let values = window.values.clone();
    window.handle_load_selection(None);
    window.handle_save_selection(None);
    assert_eq!(window.values, values);
    assert_eq!(window.status, "unchanged");
}

#[test]
fn type_helper_preserves_values_without_defaults_and_configures_band_fields() {
    let mut window = Window {
        values: std::array::from_fn(|index| format!("value {index}")),
        filter_type: FilterType::Bandpass,
        ..Window::default()
    };
    window.apply_selected_type(false);
    assert_eq!(window.values[5], "value 5");
    assert!(window.fields.iter().all(|field| field.visible));
    assert_eq!(window.fields[4].label, "Passband frequency 2 [Hz]");
}

#[test]
fn design_selection_changes_apply_defaults_and_refresh_the_preview() {
    let mut window = Window::default();
    let refresh_count = window.preview_refresh_count;

    assert!(window.update(Message::FilterTypeSelected(FilterType::Highpass)));

    assert_eq!(window.values[0], "-50");
    assert_eq!(window.preview_refresh_count, refresh_count + 1);
    assert!(matches!(
        window
            .staged_specification
            .as_ref()
            .expect("staged specification")
            .parameters,
        FilterParameters::Highpass { .. }
    ));

    "changed".clone_into(&mut window.values[0]);
    assert!(window.update(Message::ApproximationChanged));
    assert_eq!(window.values[0], "-50");
    assert_eq!(window.preview_refresh_count, refresh_count + 2);
}

#[test]
fn refresh_collects_controls_and_marks_preview_once() {
    let mut window = Window::default();
    let initial_refresh_count = window.preview_refresh_count;
    window.filter_type = FilterType::Highpass;
    window.apply_selected_type(true);
    window.refresh_staged_preview().expect("refresh preview");
    assert_eq!(window.preview_refresh_count, initial_refresh_count + 1);
    assert_eq!(window.roll_off_rates[0], Some(47.0));
    assert!(matches!(
        window.staged_specification,
        Some(FilterSpecification {
            parameters: FilterParameters::Highpass {
                passband_gain_db: -3.0,
                stopband_gain_db: -50.0,
                passband_frequency_hz: 100_000.0,
                stopband_frequency_hz: 10_000.0
            },
            active: true,
            ..
        })
    ));
}

#[test]
fn ok_collects_without_refreshing_preview() {
    let mut window = Window::default();
    let refresh_count = window.preview_refresh_count;
    "-4".clone_into(&mut window.values[0]);
    window.accept_click().expect("collect controls");
    assert_eq!(window.preview_refresh_count, refresh_count);
    assert!(matches!(
        window.staged_specification,
        Some(FilterSpecification {
            parameters: FilterParameters::Lowpass {
                passband_gain_db: -4.0,
                ..
            },
            ..
        })
    ));
}

#[test]
fn collector_duplicates_outer_band_gain_and_forces_active() {
    let mut window = Window {
        filter_type: FilterType::Bandstop,
        ..Window::default()
    };
    window.apply_selected_type(true);
    window.active_mode = ActiveMode::Passive;
    window.build_target = BuildTarget::Macro;
    let specification = window.collect_controls().expect("collect controls");
    assert_eq!(
        specification,
        FilterSpecification {
            parameters: FilterParameters::Bandstop {
                passband_gains_db: [-3.0, -3.0],
                stopband_gain_db: -50.0,
                passband_frequencies_hz: [1_000.0, 100_000.0],
                stopband_frequencies_hz: [20_000.0, 40_000.0]
            },
            opamp: OpampType::Ideal,
            build_circuit: false,
            build_macro: true,
            active: true,
        }
    );
}

#[test]
fn parser_defaults_missing_attributes_and_accepts_engineering_numbers() {
    let settings = Window::parse_settings(
        br#"<document><filter FloatEdit0="1k" Type="invalid"/></document>"#.as_slice(),
    )
    .expect("parse settings");
    assert!(
        settings
            .values
            .iter()
            .zip([1000.0, 0.0, 0.0, 0.0, 0.0, 0.0])
            .all(|(actual, expected)| (actual - expected).abs() < f64::EPSILON)
    );
    assert_eq!(settings.filter_type, 0);
    assert_eq!(settings.active, 0);
    assert_eq!(settings.opamp, 0);
    assert_eq!(settings.build, 0);
}
