use super::*;

fn update_main(window: &mut SteadyStateAnalysisWindow, message: Message) {
    let _ = window.update(message);
}

#[test]
fn integration_method_rebuilds_orders_and_resets_selection() {
    let mut window = SteadyStateAnalysisWindow::default();

    assert_eq!(window.integration_orders(), &[1, 2]);
    assert_eq!(window.selected_order(), Some(2));

    window.integration_method = IntegrationMethod::Gear;
    window.selected_order = Some(6);
    window.rebuild_integration_orders();

    assert_eq!(window.integration_orders(), &[1, 2, 3, 4, 5, 6]);
    assert_eq!(window.selected_order(), Some(2));
}

#[test]
fn integration_methods_and_validation_errors_have_complete_display_text() {
    assert_eq!(IntegrationMethod::Trapezoidal.to_string(), "Trapezoidal");
    assert_eq!(IntegrationMethod::Gear.to_string(), "Gear");
    assert_eq!(IntegrationMethod::Other(7).to_string(), "Method 7");
    assert_eq!(
        ValidationError::InvalidNumber("Value").to_string(),
        "Value must be a number."
    );
    assert_eq!(
        ValidationError::InvalidInteger("Count").to_string(),
        "Count must be an integer."
    );
    assert_eq!(
        ValidationError::InvalidTimeRange.to_string(),
        "Final checking time must be greater than max searching time, and max searching time must not be negative."
    );
}

#[test]
fn main_create_normalizes_and_loads_backing_state() {
    let record = AnalysisRecord {
        start_display: 1.1e30,
        transient_control: 2,
        draw_excitation: ToggleState::Enabled,
        integration_method: 2,
    };
    let shared_settings = SharedSettings {
        max_search_time: 3.0,
        final_check_time: 5.0,
        method_index: 1,
        final_accuracy_fraction: 0.025,
        solver_options: SolverOptions::default(),
    };

    let window = SteadyStateAnalysisWindow::from_state(record, shared_settings);

    assert_close(window.committed_record.start_display, 0.0);
    assert_eq!(window.edits.start_display, "0");
    assert_eq!(window.edits.max_search_time, "3");
    assert_eq!(window.edits.final_check_time, "5");
    assert_eq!(window.edits.final_accuracy, "2.5");
    assert_eq!(
        window.transient_control,
        TransientControl::UseInitialConditions
    );
    assert_eq!(window.draw_excitation, ToggleState::Enabled);
    assert_eq!(window.integration_method, IntegrationMethod::Gear);
    assert_eq!(
        window.steady_state_method,
        SteadyStateMethod::FiniteDifferenceJacobian
    );
    assert_eq!(window.integration_orders, vec![1, 2, 3, 4, 5, 6]);
    assert_eq!(window.selected_order, Some(2));
    assert_eq!(window.help_context, HELP_CONTEXT);
}

#[test]
fn unexpected_integration_method_uses_the_nonzero_order_branch() {
    let window = SteadyStateAnalysisWindow::from_state(
        AnalysisRecord {
            integration_method: 0,
            ..AnalysisRecord::default()
        },
        SharedSettings::default(),
    );

    assert_eq!(window.integration_method, IntegrationMethod::Other(0));
    assert_eq!(window.integration_orders, vec![1, 2, 3, 4, 5, 6]);
    assert_eq!(window.selected_order, Some(2));
}

#[test]
fn valid_main_settings_commit_record_and_convert_accuracy() {
    let mut window = SteadyStateAnalysisWindow {
        edits: AnalysisEdits {
            start_display: "0.25".to_owned(),
            max_search_time: "2".to_owned(),
            final_check_time: "4".to_owned(),
            final_accuracy: "0.5".to_owned(),
        },
        transient_control: TransientControl::ZeroInitialValues,
        draw_excitation: ToggleState::Enabled,
        integration_method: IntegrationMethod::Gear,
        steady_state_method: SteadyStateMethod::BroydenUpdateJacobian,
        integration_orders: (1..=6).collect(),
        selected_order: Some(6),
        ..SteadyStateAnalysisWindow::default()
    };

    let outcome = window.apply_settings();

    assert_eq!(outcome, ApplyOutcome::Accepted);
    assert_eq!(
        window.committed_record(),
        AnalysisRecord {
            start_display: 0.25,
            transient_control: 0,
            draw_excitation: ToggleState::Enabled,
            integration_method: 2,
        }
    );
    assert_close(window.shared_settings.max_search_time, 2.0);
    assert_close(window.shared_settings.final_check_time, 4.0);
    assert_eq!(window.shared_settings.method_index, 2);
    assert_close(window.shared_settings.final_accuracy_fraction, 0.005);
    assert_eq!(window.selected_order(), Some(6));
}

#[test]
fn main_update_routes_every_message_and_builds_parent_and_child_views() {
    let mut window = SteadyStateAnalysisWindow::default();

    update_main(&mut window, Message::StartDisplayChanged("0.25".to_owned()));
    update_main(&mut window, Message::MaxSearchTimeChanged("2".to_owned()));
    update_main(&mut window, Message::FinalCheckTimeChanged("4".to_owned()));
    update_main(&mut window, Message::FinalAccuracyChanged("0.5".to_owned()));
    update_main(
        &mut window,
        Message::TransientControlChanged(TransientControl::ZeroInitialValues),
    );
    update_main(&mut window, Message::DrawExcitationChanged(true));
    update_main(
        &mut window,
        Message::IntegrationMethodChanged(IntegrationMethod::Gear),
    );
    update_main(&mut window, Message::IntegrationOrderChanged(6));
    update_main(
        &mut window,
        Message::SteadyStateMethodChanged(SteadyStateMethod::BroydenUpdateJacobian),
    );
    let _: Element<'_, Message> = window.view();
    update_main(&mut window, Message::OpenSolverOptions);
    let _: Element<'_, Message> = window.view();
    update_main(
        &mut window,
        Message::SolverOptions(SolverOptionsMessage::Help),
    );
    update_main(
        &mut window,
        Message::SolverOptions(SolverOptionsMessage::Cancel),
    );
    update_main(&mut window, Message::Accept);
    update_main(&mut window, Message::Cancel);
    update_main(&mut window, Message::Help);

    assert!(window.accepted);
    assert!(window.cancelled);
    assert!(window.solver_options_window.is_none());
    assert_eq!(window.selected_order(), Some(6));
}

#[test]
fn invalid_time_range_keeps_shared_writes_but_not_record_changes() {
    let original_record = AnalysisRecord {
        start_display: 9.0,
        transient_control: 2,
        draw_excitation: ToggleState::Disabled,
        integration_method: 1,
    };
    let mut window = SteadyStateAnalysisWindow {
        committed_record: original_record,
        edits: AnalysisEdits {
            start_display: "1".to_owned(),
            max_search_time: "5".to_owned(),
            final_check_time: "5".to_owned(),
            final_accuracy: "2".to_owned(),
        },
        steady_state_method: SteadyStateMethod::FiniteDifferenceJacobian,
        ..SteadyStateAnalysisWindow::default()
    };

    let outcome = window.apply_settings();

    assert_eq!(outcome, ApplyOutcome::Rejected);
    assert_eq!(window.committed_record(), original_record);
    assert_close(window.shared_settings.max_search_time, 5.0);
    assert_close(window.shared_settings.final_check_time, 5.0);
    assert_eq!(window.shared_settings.method_index, 1);
    assert_close(window.shared_settings.final_accuracy_fraction, 0.02);
    assert_eq!(window.first_error, Some(ValidationError::InvalidTimeRange));
}

#[test]
fn first_error_is_preserved_and_close_query_rejects_once() {
    let mut window = SteadyStateAnalysisWindow::default();
    window.report_first_error(ValidationError::InvalidTimeRange);
    window.report_first_error(ValidationError::InvalidNumber("Final accuracy"));

    assert_eq!(window.first_error, Some(ValidationError::InvalidTimeRange));
    assert!(!window.request_close());
    assert!(window.first_error.is_none());
    assert!(window.request_close());
}

#[test]
fn valid_solver_options_convert_percentages_and_store_every_value() {
    let mut window = SolverOptionsWindow::construct(SolverOptions::default());
    window.edits = SolverOptionEdits {
        accuracy: "2".to_owned(),
        max_relative_increment: "3".to_owned(),
        max_absolute_voltage_increment: "4".to_owned(),
        max_absolute_current_increment: "5".to_owned(),
        capacitor_state_threshold: "6".to_owned(),
        inductor_state_threshold: "7".to_owned(),
        iteration_limit: "8".to_owned(),
    };

    let result = window.apply_options();

    assert!(result.is_ok());
    assert_eq!(
        window.options(),
        SolverOptions {
            accuracy_fraction: 0.02,
            max_relative_increment_fraction: 0.03,
            max_absolute_voltage_increment: 4.0,
            max_absolute_current_increment: 5.0,
            capacitor_state_threshold: 6.0,
            inductor_state_threshold: 7.0,
            iteration_limit: 8,
        }
    );
}

#[test]
fn solver_options_update_routes_every_message_and_both_accept_outcomes() {
    let mut window = SolverOptionsWindow::construct(SolverOptions::default());

    assert_eq!(
        window.update(SolverOptionsMessage::AccuracyChanged("2".to_owned())),
        SolverOptionsEvent::None
    );
    window.update(SolverOptionsMessage::MaxRelativeIncrementChanged(
        "3".to_owned(),
    ));
    window.update(SolverOptionsMessage::MaxAbsoluteVoltageIncrementChanged(
        "4".to_owned(),
    ));
    window.update(SolverOptionsMessage::MaxAbsoluteCurrentIncrementChanged(
        "5".to_owned(),
    ));
    window.update(SolverOptionsMessage::CapacitorStateThresholdChanged(
        "6".to_owned(),
    ));
    window.update(SolverOptionsMessage::InductorStateThresholdChanged(
        "7".to_owned(),
    ));
    window.update(SolverOptionsMessage::IterationLimitChanged("8".to_owned()));
    assert_eq!(
        window.update(SolverOptionsMessage::Help),
        SolverOptionsEvent::None
    );
    let _: Element<'_, SolverOptionsMessage> = window.view();
    assert_eq!(
        window.update(SolverOptionsMessage::Accept),
        SolverOptionsEvent::Accepted
    );
    assert_eq!(
        window.update(SolverOptionsMessage::Cancel),
        SolverOptionsEvent::Cancelled
    );

    let mut invalid = SolverOptionsWindow::construct(SolverOptions::default());
    invalid.update(SolverOptionsMessage::AccuracyChanged("invalid".to_owned()));
    assert_eq!(
        invalid.update(SolverOptionsMessage::Accept),
        SolverOptionsEvent::Rejected
    );
}

#[test]
fn solver_options_create_loads_percentages_and_help_context() {
    let options = SolverOptions {
        accuracy_fraction: 0.125,
        max_relative_increment_fraction: 0.25,
        max_absolute_voltage_increment: 3.0,
        max_absolute_current_increment: 4.0,
        capacitor_state_threshold: 5.0,
        inductor_state_threshold: 6.0,
        iteration_limit: 7,
    };

    let window = SolverOptionsWindow::construct(options);

    assert_eq!(window.edits.accuracy, "12.5");
    assert_eq!(window.edits.max_relative_increment, "25");
    assert_eq!(window.edits.max_absolute_voltage_increment, "3");
    assert_eq!(window.edits.max_absolute_current_increment, "4");
    assert_eq!(window.edits.capacitor_state_threshold, "5");
    assert_eq!(window.edits.inductor_state_threshold, "6");
    assert_eq!(window.edits.iteration_limit, "7");
    assert_eq!(window.help_context, HELP_CONTEXT);
}

#[test]
fn solver_edit_error_keeps_first_message_and_rejects_one_close() {
    let mut window = SolverOptionsWindow::construct(SolverOptions::default());
    window.report_edit_error(ValidationError::InvalidNumber("Accuracy"));
    window.report_edit_error(ValidationError::InvalidNumber("Threshold"));

    assert_eq!(
        window.first_error,
        Some(ValidationError::InvalidNumber("Accuracy"))
    );
    assert!(!window.request_close());
    assert!(window.first_error.is_none());
    assert!(window.request_close());
}

#[test]
fn invalid_later_solver_edit_preserves_earlier_writes() {
    let original = SolverOptions {
        accuracy_fraction: 0.1,
        max_relative_increment_fraction: 0.2,
        max_absolute_voltage_increment: 3.0,
        max_absolute_current_increment: 4.0,
        capacitor_state_threshold: 5.0,
        inductor_state_threshold: 6.0,
        iteration_limit: 7,
    };
    let mut window = SolverOptionsWindow::construct(original);
    window.edits.accuracy = "50".to_owned();
    window.edits.max_relative_increment = "invalid".to_owned();

    let result = window.apply_options();

    assert_eq!(
        result,
        Err(ValidationError::InvalidNumber("Max. rel. increment"))
    );
    assert_close(window.options.accuracy_fraction, 0.5);
    assert_close(window.options.max_relative_increment_fraction, 0.2);
    assert_close(window.options.max_absolute_voltage_increment, 3.0);
}

#[test]
fn options_dialog_uses_shared_state_and_parent_ignores_cancel_result() {
    let initial_options = SolverOptions {
        accuracy_fraction: 0.25,
        ..SolverOptions::default()
    };
    let mut window = SteadyStateAnalysisWindow {
        shared_settings: SharedSettings {
            solver_options: initial_options,
            ..SharedSettings::default()
        },
        ..SteadyStateAnalysisWindow::default()
    };

    window.open_solver_options();
    assert_eq!(
        window
            .solver_options_window
            .as_ref()
            .map(SolverOptionsWindow::options),
        Some(initial_options)
    );

    window.update_solver_options(SolverOptionsMessage::Cancel);

    assert!(window.solver_options_window.is_none());
    assert_eq!(window.shared_settings.solver_options, initial_options);
}

fn assert_close(actual: f64, expected: f64) {
    assert!((actual - expected).abs() <= f64::EPSILON);
}
