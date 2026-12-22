use super::*;
use tiara_core::network_analysis::DiagramMask;

fn settings() -> NetworkAnalysisSettings {
    NetworkAnalysisSettings {
        start_frequency_hz: 10.0,
        end_frequency_hz: 1_000.0,
        point_count: 100,
        sweep_type_index: 1,
        mode_index: 0,
        diagrams: NetworkDiagramOptions {
            szyh: DiagramMask::new(0x0002),
            reflection: DiagramMask::new(0x1234),
            transmission: DiagramMask::new(0x5678),
        },
    }
}

#[test]
fn form_create_initializes_every_control_group_from_saved_settings() {
    let settings = NetworkAnalysisSettings {
        start_frequency_hz: 1_250.0,
        end_frequency_hz: 2_500_000.0,
        point_count: 321,
        sweep_type_index: 1,
        mode_index: 5,
        diagrams: NetworkDiagramOptions {
            szyh: DiagramMask::new(0x0065),
            reflection: DiagramMask::new(0x01e2),
            transmission: DiagramMask::new(0x00f3),
        },
    };

    let window = Window::new(settings.clone(), DiagramPage::Reflection);

    assert_eq!(window.edits.start_frequency, "1.25k");
    assert_eq!(window.edits.end_frequency, "2.5M");
    assert_eq!(window.edits.point_count, "321");
    assert_eq!(window.edits.sweep_type_index, 1);
    assert_eq!(window.edits.mode_index, 5);
    assert_eq!(window.edits.pages.szyh, vec![true, true, false, true, true]);
    assert_eq!(
        window.edits.pages.reflection,
        vec![true, true, true, true, true]
    );
    assert_eq!(
        window.edits.pages.transmission,
        vec![true, true, true, true, true, true]
    );
    assert_eq!(window.committed(), &settings);
    assert_eq!(window.active_page(), DiagramPage::Reflection);
    assert_eq!(window.active_page_help_context(), 0);
    assert_eq!(window.first_error(), None);
}

#[test]
fn valid_accept_commits_values_and_only_active_page_mask() {
    let mut window = Window::new(settings(), DiagramPage::Szyh);
    window.edits.start_frequency = "1k".to_owned();
    window.edits.end_frequency = "2Meg".to_owned();
    window.edits.point_count = "250".to_owned();
    window.edits.pages.szyh = vec![true, false, true, false, true];
    assert_eq!(window.collect_and_commit(), CommitOutcome::Committed);
    assert!((window.committed().start_frequency_hz - 1_000.0).abs() <= f64::EPSILON);
    assert!((window.committed().end_frequency_hz - 2_000_000.0).abs() <= f64::EPSILON);
    assert_eq!(window.committed().point_count, 250);
    assert_eq!(window.committed().diagrams.szyh.bits(), 0x0046);
    assert_eq!(window.committed().diagrams.reflection.bits(), 0x1234);
    assert_eq!(window.committed().diagrams.transmission.bits(), 0x5678);
}

#[test]
fn invalid_range_preserves_owner_and_vetoes_exactly_one_close() {
    let original = settings();
    let mut window = Window::new(original.clone(), DiagramPage::Szyh);
    window.edits.start_frequency = "100".to_owned();
    window.edits.end_frequency = "100".to_owned();
    assert_eq!(window.collect_and_commit(), CommitOutcome::Rejected);
    assert_eq!(window.committed(), &original);
    assert!(matches!(
        window.first_error(),
        Some(ValidationError::FrequencyRange)
    ));
    assert!(!window.query_close());
    assert!(window.query_close());
}

#[test]
fn first_error_is_not_replaced_by_later_reports() {
    let mut window = Window::new(settings(), DiagramPage::Szyh);
    window.report_first_error(ValidationError::Editor("first".to_owned()));
    window.report_first_error(ValidationError::Editor("second".to_owned()));
    assert_eq!(
        window.first_error(),
        Some(&ValidationError::Editor("first".to_owned()))
    );
}

#[test]
fn all_modes_select_the_recovered_pages_and_invalid_is_noop() {
    let mut window = Window::new(settings(), DiagramPage::Reflection);
    for mode in [0, 1, 2, 3, 6] {
        window.select_page_for_mode(mode);
        assert_eq!(window.active_page(), DiagramPage::Szyh);
    }
    window.select_page_for_mode(4);
    assert_eq!(window.active_page(), DiagramPage::Transmission);
    window.select_page_for_mode(5);
    assert_eq!(window.active_page(), DiagramPage::Reflection);
    assert_eq!(
        window.active_page_help_context(),
        NOTEBOOK_PAGE_HELP_CONTEXT
    );
    window.select_page_for_mode(8);
    assert_eq!(window.active_page(), DiagramPage::Reflection);
    assert_eq!(
        window.active_page_help_context(),
        NOTEBOOK_PAGE_HELP_CONTEXT
    );
}

#[test]
fn notebook_change_assigns_the_recovered_active_page_help_context() {
    let mut window = Window::new(settings(), DiagramPage::Transmission);

    assert_eq!(window.active_page_help_context(), 0);
    window.notebook_changed();
    assert_eq!(
        window.active_page_help_context(),
        NOTEBOOK_PAGE_HELP_CONTEXT
    );
}

#[test]
fn invalid_numeric_editor_sets_the_shared_first_error_guard() {
    let mut window = Window::new(settings(), DiagramPage::Szyh);
    window.edits.point_count = "many".to_owned();
    assert_eq!(window.collect_and_commit(), CommitOutcome::Rejected);
    assert!(matches!(
        window.first_error(),
        Some(ValidationError::InvalidNumber(NumericField::PointCount))
    ));
}

#[test]
fn update_routes_every_dialog_message_and_each_diagram_page() {
    let mut window = Window::new(settings(), DiagramPage::Szyh);

    drop(window.update(Message::StartFrequencyChanged("20".to_owned())));
    drop(window.update(Message::EndFrequencyChanged("2k".to_owned())));
    drop(window.update(Message::PointCountChanged("50".to_owned())));
    drop(window.update(Message::SweepTypeChanged(2)));
    drop(window.update(Message::ModeChanged(4)));
    drop(window.update(Message::DiagramToggled(DiagramPage::Szyh, 0, true)));
    drop(window.update(Message::DiagramToggled(DiagramPage::Reflection, 0, false)));
    drop(window.update(Message::DiagramToggled(DiagramPage::Transmission, 0, true)));
    drop(window.update(Message::DiagramToggled(
        DiagramPage::Transmission,
        usize::MAX,
        true,
    )));
    drop(window.update(Message::Cancel));
    drop(window.update(Message::Accept));

    assert!((window.committed().start_frequency_hz - 20.0).abs() <= f64::EPSILON);
    assert!((window.committed().end_frequency_hz - 2_000.0).abs() <= f64::EPSILON);
    assert_eq!(window.committed().point_count, 50);
    assert_eq!(window.committed().sweep_type_index, 2);
    assert_eq!(window.active_page(), DiagramPage::Transmission);
}

#[test]
fn numeric_fields_and_validation_errors_have_stable_text() {
    assert_eq!(NumericField::StartFrequency.to_string(), "start frequency");
    assert_eq!(NumericField::EndFrequency.to_string(), "end frequency");
    assert_eq!(NumericField::PointCount.to_string(), "number of points");

    assert_eq!(
        ValidationError::InvalidNumber(NumericField::PointCount).to_string(),
        "Enter a valid number of points."
    );
    assert_eq!(
        ValidationError::FrequencyRange.to_string(),
        "Start frequency must be positive, and end frequency must be greater than start frequency and no greater than 1e50."
    );
    assert_eq!(
        ValidationError::Editor("editor failed".to_owned()).to_string(),
        "editor failed"
    );
}

#[test]
fn view_builds_each_diagram_page_and_an_error_state() {
    let mut window = Window::new(settings(), DiagramPage::Szyh);
    drop(window.view());

    window.active_page = DiagramPage::Reflection;
    drop(window.view());

    window.active_page = DiagramPage::Transmission;
    window.first_error = Some(ValidationError::FrequencyRange);
    drop(window.view());
}
