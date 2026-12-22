use super::*;

#[test]
fn distribution_switch_resizes_only_when_panel_state_changes() {
    let mut window = Window::default();
    let compact_height = window.form_height;

    assert_eq!(
        window.select_distribution(Distribution::General),
        DistributionLayoutChange::Expanded
    );
    assert!((window.form_height - (compact_height + GENERAL_PANEL_HEIGHT)).abs() < f32::EPSILON);
    assert!(window.general_panel_enabled());
    assert!(!window.simple_distribution_editor_state());
    assert_eq!(
        window.select_distribution(Distribution::General),
        DistributionLayoutChange::None
    );
    assert!((window.form_height - (compact_height + GENERAL_PANEL_HEIGHT)).abs() < f32::EPSILON);

    assert_eq!(
        window.select_distribution(Distribution::Gaussian),
        DistributionLayoutChange::Collapsed
    );
    assert!((window.form_height - compact_height).abs() < f32::EPSILON);
    assert!(!window.general_panel_enabled());
    assert!(window.simple_distribution_editor_state());
}

#[test]
fn failed_grid_commit_does_not_change_target_and_blocks_one_close_attempt() {
    let original = ToleranceRecord {
        distribution: Distribution::Gaussian,
        tolerance_percent: 4.5,
        general_parameters: None,
    };
    let mut window = Window::new(original.clone());
    let _ = window.select_distribution(Distribution::General);
    window.tolerance_input = "12.5".to_owned();

    assert_eq!(window.accept(false), Err(AcceptError::GridCommitFailed));
    assert_eq!(window.record, original);
    assert!(!window.close_query());
    assert!(window.close_query());
}

#[test]
fn general_accept_copies_staged_fields_and_tolerance() {
    let mut window = Window::default();
    let _ = window.select_distribution(Distribution::General);
    window.tolerance_input = "7.25".to_owned();
    window.general_fields[0] = "minimum".to_owned();
    window.general_fields[6] = "maximum".to_owned();

    assert_eq!(window.accept(true), Ok(AcceptOutcome::Saved));
    assert_eq!(window.record.distribution, Distribution::General);
    assert!((window.record.tolerance_percent - 7.25).abs() < f32::EPSILON);
    let parameters = window
        .record
        .general_parameters
        .as_ref()
        .expect("general parameters");
    assert_eq!(parameters.fields[0], "minimum");
    assert_eq!(parameters.fields[6], "maximum");
    assert!(window.modal_accepted());
}

#[test]
fn simple_distribution_accept_releases_general_parameters() {
    let mut window = Window::new(ToleranceRecord {
        distribution: Distribution::General,
        tolerance_percent: 1.0,
        general_parameters: Some(GeneralDistributionParameters {
            fields: std::array::from_fn(|index| index.to_string()),
        }),
    });
    let _ = window.select_distribution(Distribution::Uniform);
    window.tolerance_input = "2".to_owned();

    assert_eq!(window.accept(true), Ok(AcceptOutcome::Saved));
    assert_eq!(window.record.distribution, Distribution::Uniform);
    assert!(window.record.general_parameters.is_none());
}

#[test]
fn invalid_or_non_finite_tolerance_preserves_target() {
    let original = ToleranceRecord {
        distribution: Distribution::Uniform,
        tolerance_percent: 3.0,
        general_parameters: None,
    };
    let mut window = Window::new(original.clone());

    for invalid in ["invalid", "NaN", "inf"] {
        window.tolerance_input = invalid.to_owned();
        assert_eq!(window.accept(true), Err(AcceptError::InvalidTolerance));
        assert_eq!(window.record, original);
        assert!(!window.close_query());
    }
}

#[test]
fn create_uses_supplied_general_defaults_when_record_has_no_parameter_block() {
    let defaults = GeneralDistributionParameters {
        fields: std::array::from_fn(|index| format!("default-{index}")),
    };
    let window = Window::new_with_defaults(
        ToleranceRecord {
            distribution: Distribution::Gaussian,
            tolerance_percent: 5.5,
            general_parameters: None,
        },
        defaults,
    );

    assert_eq!(window.distribution, Distribution::Gaussian);
    assert_eq!(window.tolerance_input, "5.5");
    assert_eq!(window.general_fields[0], "default-0");
    assert_eq!(window.general_fields[6], "default-6");
    assert!(!window.general_panel_enabled());
}

#[test]
fn tolerance_control_error_is_exposed_only_once() {
    let mut window = Window::default();

    assert_eq!(
        window.tolerance_error("First numeric error"),
        ToleranceErrorOutcome::Displayed
    );
    assert_eq!(
        window.tolerance_error("Later numeric error"),
        ToleranceErrorOutcome::Suppressed
    );
    assert_eq!(
        window.tolerance_control_error(),
        Some("First numeric error")
    );
}

#[test]
fn update_routes_every_message_and_view_builds_all_control_states() {
    let mut window = Window::default();

    drop(window.view());
    window.update(Message::DistributionSelected(Distribution::General));
    window.update(Message::ToleranceChanged("8.5".to_owned()));
    window.update(Message::GeneralFieldChanged(0, "minimum".to_owned()));
    window.update(Message::GeneralFieldChanged(99, "ignored".to_owned()));
    window.set_grid_commit_valid(false);
    window.update(Message::Accept);
    let _ = window.tolerance_error("Numeric control error");
    drop(window.view());

    window.set_grid_commit_valid(true);
    window.update(Message::ToleranceChanged("invalid".to_owned()));
    window.update(Message::Accept);
    drop(window.view());

    assert_eq!(window.general_fields[0], "minimum");
    assert_eq!(window.last_error, Some(AcceptError::InvalidTolerance));
}
