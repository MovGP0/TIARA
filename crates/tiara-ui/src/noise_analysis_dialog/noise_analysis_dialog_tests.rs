use super::*;

fn settings() -> NoiseSettings {
    NoiseSettings {
        start_frequency_hz: 10.0,
        end_frequency_hz: 1_000.0,
        point_count: 100,
        signal_amplitude: 1.0,
        diagrams: NoiseDiagrams::new([true, false, true, false]),
    }
}

fn window() -> Window {
    let Ok(bounds) = PointBounds::new(2, 10_000) else {
        panic!("test bounds must be ordered");
    };
    Window::new(settings(), bounds)
}

#[test]
fn diagram_and_numeric_field_labels_cover_every_choice() {
    assert_eq!(
        NoiseDiagram::ALL.map(NoiseDiagram::label),
        [
            "Output Noise",
            "Input Noise",
            "Total Noise",
            "Signal to Noise"
        ]
    );
    assert_eq!(NumericField::StartFrequency.to_string(), "Start frequency");
    assert_eq!(NumericField::EndFrequency.to_string(), "End frequency");
    assert_eq!(NumericField::PointCount.to_string(), "Number of points");
    assert_eq!(
        NumericField::SignalAmplitude.to_string(),
        "S/N Signal Amplitude"
    );
}

#[test]
fn every_validation_error_has_a_specific_message() {
    assert_eq!(
        ValidationError::InvalidNumber(NumericField::StartFrequency).to_string(),
        "Enter a valid Start frequency value."
    );
    assert_eq!(
        ValidationError::PointCountOutsideBounds {
            minimum: 2,
            maximum: 100,
        }
        .to_string(),
        "Number of points must be from 2 through 100."
    );
    assert_eq!(
        ValidationError::FrequencyRange.to_string(),
        "Start frequency must be greater than zero, and end frequency must be greater than start frequency and no greater than 1e50."
    );
    assert_eq!(
        ValidationError::Editor {
            kind: EditorErrorKind::Float,
            message: "editor error".to_owned(),
        }
        .to_string(),
        "editor error"
    );
}

#[test]
fn form_create_loads_the_selected_record_and_help_context() {
    let selected = settings();

    let window = window();

    assert_eq!(window.committed(), &selected);
    assert_eq!(window.help_context(), HELP_CONTEXT);
    assert_eq!(window.edits.start_frequency, "10");
    assert_eq!(window.edits.end_frequency, "1k");
    assert_eq!(window.edits.point_count, "100");
    assert_eq!(window.edits.signal_amplitude, "1");
    assert_eq!(window.diagrams, selected.diagrams);
}

#[test]
fn valid_engineering_values_and_clear_diagrams_commit() {
    let mut window = window();
    let _ = window.update(Message::StartFrequencyChanged("1k".to_owned()));
    let _ = window.update(Message::EndFrequencyChanged("2MEG".to_owned()));
    let _ = window.update(Message::PointCountChanged("250".to_owned()));
    let _ = window.update(Message::SignalAmplitudeChanged("3m".to_owned()));
    for diagram in NoiseDiagram::ALL {
        let _ = window.update(Message::DiagramToggled(diagram, false));
    }

    assert_eq!(window.collect_and_validate(), CommitOutcome::Committed);
    assert!((window.committed().start_frequency_hz - 1_000.0).abs() <= f64::EPSILON);
    assert!((window.committed().end_frequency_hz - 2_000_000.0).abs() <= f64::EPSILON);
    assert_eq!(window.committed().point_count, 250);
    assert!(
        NoiseDiagram::ALL
            .into_iter()
            .all(|diagram| !window.committed().diagrams.is_selected(diagram))
    );
}

#[test]
fn invalid_frequency_range_preserves_active_settings_and_vetoes_once() {
    let original = settings();
    let mut window = window();
    let _ = window.update(Message::StartFrequencyChanged("10".to_owned()));
    let _ = window.update(Message::EndFrequencyChanged("10".to_owned()));
    let _ = window.update(Message::DiagramToggled(NoiseDiagram::InputNoise, true));

    assert_eq!(window.collect_and_validate(), CommitOutcome::Rejected);
    assert_eq!(window.committed(), &original);
    assert_eq!(window.first_error(), Some(&ValidationError::FrequencyRange));
    assert!(!window.query_close());
    assert!(window.query_close());
}

#[test]
fn parser_and_point_bound_errors_stop_before_commit() {
    let original = settings();
    let mut window = window();
    let _ = window.update(Message::StartFrequencyChanged("bad".to_owned()));
    assert_eq!(window.collect_and_validate(), CommitOutcome::Rejected);
    assert_eq!(window.committed(), &original);
    assert_eq!(
        window.first_error(),
        Some(&ValidationError::InvalidNumber(
            NumericField::StartFrequency
        ))
    );

    assert!(!window.query_close());
    let _ = window.update(Message::StartFrequencyChanged("10".to_owned()));
    let _ = window.update(Message::PointCountChanged("1".to_owned()));
    assert_eq!(window.collect_and_validate(), CommitOutcome::Rejected);
    assert_eq!(
        window.first_error(),
        Some(&ValidationError::PointCountOutsideBounds {
            minimum: 2,
            maximum: 10_000
        })
    );
}

#[test]
fn float_editor_error_routes_text_and_blocks_commit_until_close_query() {
    let original = settings();
    let mut window = window();
    let _ = window.update(Message::FloatEditorError("float editor error".to_owned()));

    assert_eq!(
        window.first_error(),
        Some(&ValidationError::Editor {
            kind: EditorErrorKind::Float,
            message: "float editor error".to_owned(),
        })
    );
    assert_eq!(window.collect_and_validate(), CommitOutcome::Rejected);
    assert_eq!(window.committed(), &original);
    assert!(!window.query_close());
    assert_eq!(window.collect_and_validate(), CommitOutcome::Committed);
}

#[test]
fn point_editor_error_uses_the_integer_route_and_preserves_its_text() {
    let mut window = window();

    let _ = window.update(Message::PointEditorError(
        "point count editor error".to_owned(),
    ));

    assert_eq!(
        window.first_error(),
        Some(&ValidationError::Editor {
            kind: EditorErrorKind::PointCount,
            message: "point count editor error".to_owned(),
        })
    );
    assert!(!window.query_close());
    assert!(window.query_close());
}

#[test]
fn first_editor_error_wins_across_float_and_integer_routes() {
    let mut window = window();

    window.report_float_editor_error("first".to_owned());
    window.report_point_editor_error("second".to_owned());

    assert_eq!(
        window.first_error(),
        Some(&ValidationError::Editor {
            kind: EditorErrorKind::Float,
            message: "first".to_owned(),
        })
    );
}

#[test]
fn batch_collector_accepts_recovered_limits_without_extra_diagram_or_amplitude_rule() {
    let mut window = window();
    let _ = window.update(Message::StartFrequencyChanged("1".to_owned()));
    let _ = window.update(Message::EndFrequencyChanged("1e50".to_owned()));
    let _ = window.update(Message::SignalAmplitudeChanged("-1e50".to_owned()));
    for diagram in NoiseDiagram::ALL {
        let _ = window.update(Message::DiagramToggled(diagram, false));
    }

    assert_eq!(window.collect_noise_settings(), CommitOutcome::Committed);
    assert!((window.committed().end_frequency_hz - 1.0e50).abs() <= f64::EPSILON);
    assert!((window.committed().signal_amplitude + 1.0e50).abs() <= f64::EPSILON);
    assert!(
        NoiseDiagram::ALL
            .into_iter()
            .all(|diagram| !window.committed().diagrams.is_selected(diagram))
    );
}
