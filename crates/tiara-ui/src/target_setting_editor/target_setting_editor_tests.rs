use super::{
    CatalogError, CatalogLoadResult, EditorMode, MeasurementUnit, Message, RecordField,
    TargetRecord, Window,
};
use std::path::PathBuf;

fn source_table() -> Vec<TargetRecord> {
    vec![
        TargetRecord::new(5.0, 7.0),
        TargetRecord::new(3.0, 30.0),
        TargetRecord::new(1.0, 10.0),
        TargetRecord::new(3.0, 31.0),
    ]
}

#[test]
fn construction_deep_copies_state_and_configures_mode_specific_rows() {
    let dc = Window::new(source_table(), EditorMode::Dc);
    assert!((dc.caller_table()[0].first - 5.0).abs() <= f64::EPSILON);
    assert!(dc.working_records()[0].first.abs() <= f64::EPSILON);
    assert_eq!(dc.row_labels()[0], "1. X");
    assert!(!dc.measurement_unit_enabled());

    let ac = Window::new(source_table(), EditorMode::Ac);
    assert_eq!(ac.row_labels()[0], "Magnitude");
    assert!(ac.measurement_unit_enabled());
}

#[test]
fn failed_accept_preserves_caller_table_and_rejects_one_close_request() {
    let original = source_table();
    let mut window = Window::new(original.clone(), EditorMode::Dc);
    window.set_grid_value(1, RecordField::First, "bad".to_owned());

    assert!(!window.accept_changes());
    assert_eq!(window.caller_table(), original);
    assert!(!window.query_close());
    assert!(window.query_close());
}

#[test]
fn accepted_table_writes_tolerance_and_stably_sorts_nonreserved_points() {
    let mut window = Window::new(source_table(), EditorMode::Ac);
    window.tolerance = "2.5".to_owned();
    window.measurement_unit = MeasurementUnit::Volts;

    assert!(window.accept_changes());
    assert_eq!(window.caller_table()[0], TargetRecord::new(2.5, 7.0));
    assert_eq!(
        &window.caller_table()[1..],
        &[
            TargetRecord::new(1.0, 10.0),
            TargetRecord::new(3.0, 30.0),
            TargetRecord::new(3.0, 31.0),
        ]
    );
    assert_eq!(
        window.accepted_measurement_unit(),
        Some(MeasurementUnit::Volts)
    );
}

#[test]
fn point_commands_keep_one_reserved_record_and_refresh_labels() {
    let mut window = Window::new(vec![TargetRecord::new(5.0, 0.0)], EditorMode::Dc);
    assert!(!window.remove_last_point());

    window.add_new_point();
    assert_eq!(window.working_records()[1], TargetRecord::new(1.0, 0.0));
    assert_eq!(window.row_labels(), &["1. X", "1. Y"]);
    assert!(window.remove_last_point());

    window.add_new_point();
    window.clear_all_points();
    assert_eq!(window.working_records(), &[TargetRecord::default()]);
    assert!(window.row_labels().is_empty());
}

#[test]
fn arrange_uses_existing_guard_and_refreshes_the_staged_order_only() {
    let original = source_table();
    let mut window = Window::new(original.clone(), EditorMode::Dc);

    assert!(window.arrange_points());
    assert!((window.working_records()[1].first - 1.0).abs() <= f64::EPSILON);
    assert_eq!(window.caller_table(), original);

    window.validation_failed = true;
    assert!(!window.arrange_points());
}

#[test]
fn catalog_round_trip_uses_engineering_values_and_keeps_tolerance_separate() {
    let mut window = Window::new(source_table(), EditorMode::Ac);
    let text = window.catalog_text();
    assert!(text.starts_with("@ Catalog file for optimization\n\n"));
    assert!(text.ends_with(".@ end of file\n"));

    window.working_records.clear();
    assert_eq!(window.append_catalog_text(&text), Ok(()));
    let mut serialized_records = source_table();
    serialized_records[0].first = 0.0;
    assert_eq!(window.working_records(), serialized_records);
    assert_eq!(window.tolerance, "5");
}

#[test]
fn catalog_parser_keeps_complete_records_before_a_later_error() {
    let mut window = Window::new(vec![TargetRecord::default()], EditorMode::Dc);
    window.working_records.clear();

    let result = window.append_catalog_text("ignored header\n1k\n2m\n\n3\nbad\n");

    assert_eq!(result, Err(CatalogError::InvalidNumber("bad".to_owned())));
    assert_eq!(
        window.working_records(),
        &[TargetRecord::new(1_000.0, 0.002)]
    );
}

#[test]
fn draw_excludes_reserved_state_and_does_not_sort_or_accept() {
    let original = source_table();
    let mut window = Window::new(original.clone(), EditorMode::Ac);

    assert_eq!(
        window.build_result_graph().map(|curve| curve.points),
        Some(source_table()[1..].to_vec())
    );
    assert_eq!(window.caller_table(), original);
    assert!(window.is_visible());
}

#[test]
fn releasing_private_state_does_not_release_the_caller_table() {
    let original = source_table();
    let mut window = Window::new(original.clone(), EditorMode::Dc);

    window.release_private_state();

    assert!(window.working_records().is_empty());
    assert_eq!(window.caller_table(), original);
    assert!(!window.is_visible());
}

#[test]
fn iced_update_routes_every_editor_command_without_a_live_window() {
    let mut window = Window::new(vec![TargetRecord::default()], EditorMode::Dc);

    let _task = window.update(Message::ToleranceChanged("2.5".to_owned()));
    let _task = window.update(Message::MeasurementUnitSelected(MeasurementUnit::Volts));
    let _task = window.update(Message::AddNew);
    let _task = window.update(Message::GridValueChanged {
        record: 1,
        field: RecordField::First,
        value: "4.5".to_owned(),
    });
    let _task = window.update(Message::Arrange);
    let _task = window.update(Message::GridValueChanged {
        record: 1,
        field: RecordField::Second,
        value: "6".to_owned(),
    });
    let _task = window.update(Message::Draw);
    let _task = window.update(Message::RemoveLast);
    let _task = window.update(Message::AddNew);
    let _task = window.update(Message::ClearAll);
    let _task = window.update(Message::Accept);

    assert_eq!(
        window.generated_results()[0].points,
        vec![TargetRecord::new(4.5, 6.0)]
    );
    assert_eq!(window.measurement_unit, MeasurementUnit::Decibels);
    assert!(!window.is_visible());

    let mut ac = Window::new(vec![TargetRecord::default()], EditorMode::Ac);
    let _task = ac.update(Message::MeasurementUnitSelected(MeasurementUnit::Volts));
    assert_eq!(ac.measurement_unit, MeasurementUnit::Volts);

    let mut canceled = Window::new(vec![TargetRecord::default()], EditorMode::Dc);
    let _task = canceled.update(Message::Cancel);
    assert!(!canceled.is_visible());
}

#[test]
fn iced_update_routes_every_catalog_command_without_a_live_window() {
    let mut window = Window::new(source_table(), EditorMode::Ac);

    let _task = window.update(Message::SaveAs);
    let _task = window.update(Message::SavePathSelected(None));
    let saved_path = PathBuf::from("Saved.CPL");
    let _task = window.update(Message::CatalogSaved(Ok(saved_path.clone())));
    assert_eq!(window.remembered_path, saved_path);
    assert!(window.last_error().is_none());

    let _task = window.update(Message::CatalogSaved(Err(CatalogError::MissingHeader)));
    assert_eq!(window.last_error(), Some("The catalog has no header line."));

    let _task = window.update(Message::Load);
    let _task = window.update(Message::LoadPathSelected(None));
    let loaded_path = PathBuf::from("loaded.cpl");
    let _task = window.update(Message::CatalogLoaded(CatalogLoadResult {
        path: loaded_path.clone(),
        records: source_table(),
        error: None,
    }));
    assert_eq!(window.remembered_path, loaded_path);
    assert!(window.last_error().is_none());

    let _task = window.update(Message::CatalogLoaded(CatalogLoadResult {
        path: PathBuf::from("invalid.cpl"),
        records: vec![TargetRecord::default()],
        error: Some(CatalogError::MissingTerminator),
    }));
    assert_eq!(window.last_error(), Some("The catalog has no terminator."));

    let _task = window.update(Message::CatalogLoaded(CatalogLoadResult {
        path: PathBuf::from("empty.cpl"),
        records: Vec::new(),
        error: None,
    }));
    assert_eq!(
        window.last_error(),
        Some("The catalog has no target record.")
    );
}

#[test]
fn measurement_units_and_catalog_errors_have_stable_text() {
    assert_eq!(MeasurementUnit::Decibels.to_string(), "dB");
    assert_eq!(MeasurementUnit::Volts.to_string(), "V");
    assert_eq!(
        CatalogError::Io("disk error".to_owned()).to_string(),
        "disk error"
    );
    assert_eq!(
        CatalogError::MissingHeader.to_string(),
        "The catalog has no header line."
    );
    assert_eq!(
        CatalogError::MissingRecord.to_string(),
        "The catalog has no target record."
    );
    assert_eq!(
        CatalogError::MissingSecondValue.to_string(),
        "The catalog record has no second value."
    );
    assert_eq!(
        CatalogError::MissingTerminator.to_string(),
        "The catalog has no terminator."
    );
    assert_eq!(
        CatalogError::InvalidNumber("bad".to_owned()).to_string(),
        "Invalid catalog number: bad"
    );
}

#[test]
fn both_editor_modes_build_views_with_and_without_errors() {
    let dc = Window::new(source_table(), EditorMode::Dc);
    let _view = dc.view();

    let mut ac = Window::new(source_table(), EditorMode::Ac);
    ac.last_error = Some("error".to_owned());
    let _view = ac.view();
}
