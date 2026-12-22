use std::path::PathBuf;

use super::{Message, PointField, Window};
use tiara_core::complex_parameter::{
    ComplexCatalogError, ComplexCatalogParseOutcome, ComplexParameterEntry, ComplexPoint,
    ComplexRepresentation, PhaseUnit,
};

fn entry() -> ComplexParameterEntry {
    ComplexParameterEntry::new(vec![
        ComplexPoint::new(5.0, 1.0, 0.0),
        ComplexPoint::new(3.0, 3.0, 30.0),
        ComplexPoint::new(1.0, 1.0, 10.0),
        ComplexPoint::new(3.0, 4.0, 40.0),
    ])
}

#[test]
fn form_create_initializes_owned_mode_file_and_grid_state() {
    let source = entry();

    let window = Window::new(source.clone());

    assert_eq!(window.caller_entry(), &source);
    assert_eq!(window.representation, ComplexRepresentation::Rectangular);
    assert_eq!(window.phase_unit, PhaseUnit::Degrees);
    assert_eq!(window.remembered_path, PathBuf::from("noname.cpl"));
    assert_eq!(window.row_labels.len(), source.points.len() * 3);
    assert_eq!(window.grid_edits.len(), source.points.len());
    assert_eq!(
        window.grid_row_capacity,
        window.saved_row_capacity.max(source.points.len() * 3)
    );
    assert!(window.visible);
    assert!(!window.accepted);
    assert!(!window.validation_failed);
}

#[test]
fn initial_rectangular_grid_normalizes_base_frequency_and_keeps_caller_data() {
    let window = Window::new(entry());

    assert!((window.working_points()[0].frequency - 1e-12).abs() <= f64::EPSILON);
    assert!((window.caller_entry().points[0].frequency - 5.0).abs() <= f64::EPSILON);
    assert_eq!(window.row_labels()[1], "Real part");
    assert_eq!(window.row_labels()[2], "Imaginary part");
}

#[test]
fn representation_and_unit_changes_convert_all_staged_values() {
    let mut window = Window::new(ComplexParameterEntry::new(vec![ComplexPoint::new(
        1.0, 0.0, 2.0,
    )]));

    window.select_representation(ComplexRepresentation::Polar, false);
    assert_eq!(window.phase_unit(), PhaseUnit::Degrees);
    assert!((window.working_points()[0].first - 2.0).abs() <= f64::EPSILON);
    assert!((window.working_points()[0].second - 90.0).abs() <= f64::EPSILON);
    assert!(window.toggle_phase_unit());
    assert_eq!(window.phase_unit(), PhaseUnit::Radians);
    assert!((window.working_points()[0].second - std::f64::consts::FRAC_PI_2).abs() <= 1e-12);
}

#[test]
fn point_commands_preserve_and_restore_the_base_record() {
    let mut window = Window::new(ComplexParameterEntry::new(vec![ComplexPoint::new(
        1.0, 1.0, 0.0,
    )]));
    assert!(!window.remove_last_point());

    window.add_new_point();
    assert_eq!(
        window.working_points()[1],
        ComplexPoint::new(1.000_000_000_001, 0.0, 0.0)
    );
    assert!(window.remove_last_point());
    window.clear_all_points();
    assert_eq!(
        window.working_points(),
        &[ComplexPoint::new(1e-12, 1.0, 0.0)]
    );
}

#[test]
fn invalid_cell_blocks_arrange_and_accept_without_caller_mutation() {
    let original = entry();
    let mut window = Window::new(original.clone());
    window.set_grid_value(1, PointField::Frequency, "bad".to_owned());

    assert!(!window.arrange_points());
    assert!(!window.accept_changes());
    assert_eq!(window.caller_entry(), &original);
    assert!(window.is_visible());
}

#[test]
fn accept_stably_sorts_and_commits_cartesian_values() {
    let mut window = Window::new(entry());
    window.select_representation(ComplexRepresentation::Polar, true);
    window.phase_unit = PhaseUnit::Degrees;

    assert!(window.accept_changes());
    assert_eq!(
        window
            .caller_entry()
            .points
            .iter()
            .skip(1)
            .map(|point| point.frequency)
            .collect::<Vec<_>>(),
        vec![1.0, 3.0, 3.0]
    );
    assert!(!window.is_visible());
    assert!(
        (window.caller_entry().real - window.caller_entry().points[0].first).abs() <= f64::EPSILON
    );
}

#[test]
fn catalog_text_preserves_staged_representation_and_unit_marker() {
    let mut window = Window::new(entry());
    window.select_representation(ComplexRepresentation::Polar, false);
    assert!(window.catalog_text().contains("\nD\n"));
    assert!(window.toggle_phase_unit());
    assert!(window.catalog_text().contains("\nR\n"));
}

#[test]
fn inherited_help_and_cancel_handlers_do_not_change_staged_data() {
    let mut window = Window::new(entry());
    let staged = window.working_points().to_vec();

    let _task = window.update(&Message::Help);
    assert_eq!(window.working_points(), staged);
    let _task = window.update(&Message::Cancel);
    assert_eq!(window.working_points(), staged);
    assert!(!window.is_visible());
}

#[test]
fn iced_update_routes_staged_row_changes_without_a_live_window() {
    let mut window = Window::new(entry());

    let _task = window.update(&Message::GridValueChanged {
        point: 1,
        field: PointField::Frequency,
        value: "2".to_owned(),
    });
    let _task = window.update(&Message::Arrange);

    assert!((window.working_points()[1].frequency - 1.0).abs() <= f64::EPSILON);
    assert!((window.working_points()[2].frequency - 2.0).abs() <= f64::EPSILON);
}

#[test]
fn iced_update_routes_all_table_commands() {
    let mut window = Window::new(entry());

    drop(window.update(&Message::RepresentationSelected(
        ComplexRepresentation::Polar,
    )));
    drop(window.update(&Message::TogglePhaseUnit));
    drop(window.update(&Message::GridValueChanged {
        point: 1,
        field: PointField::First,
        value: "12".to_owned(),
    }));
    drop(window.update(&Message::AddNew));
    drop(window.update(&Message::RemoveLast));
    drop(window.update(&Message::Arrange));
    drop(window.update(&Message::ClearAll));

    assert_eq!(window.representation(), ComplexRepresentation::Polar);
    assert_eq!(window.phase_unit(), PhaseUnit::Radians);
    assert_eq!(window.working_points().len(), 1);
}

#[test]
fn iced_update_routes_file_commands_and_results() {
    let mut window = Window::new(entry());
    let saved_path = PathBuf::from("SAVED.CPL");

    drop(window.update(&Message::SaveAs));
    drop(window.update(&Message::SavePathSelected(None)));
    drop(
        window.update(&Message::CatalogSaved(Err(ComplexCatalogError::Io(
            "save failed".to_owned(),
        )))),
    );
    assert_eq!(window.last_error(), Some("save failed"));
    drop(window.update(&Message::CatalogSaved(Ok(saved_path.clone()))));
    assert_eq!(window.remembered_path, saved_path);
    assert_eq!(window.last_error(), None);

    drop(window.update(&Message::Load));
    drop(window.update(&Message::LoadPathSelected(None)));
    drop(
        window.update(&Message::CatalogLoaded(super::CatalogLoadResult {
            path: PathBuf::from("loaded.cpl"),
            outcome: ComplexCatalogParseOutcome {
                representation: Some(ComplexRepresentation::Polar),
                phase_unit: Some(PhaseUnit::Radians),
                points: vec![ComplexPoint::new(1.0, 2.0, 0.5)],
                error: None,
            },
        })),
    );

    assert_eq!(window.representation(), ComplexRepresentation::Polar);
    assert_eq!(window.phase_unit(), PhaseUnit::Radians);
    assert_eq!(window.working_points().len(), 1);
    assert_eq!(window.last_error(), None);
}

#[test]
fn iced_update_routes_dialog_commands() {
    let mut help_window = Window::new(entry());
    drop(help_window.update(&Message::Help));
    assert!(help_window.is_visible());

    let mut accept_window = Window::new(entry());
    drop(accept_window.update(&Message::Accept));
    assert!(!accept_window.is_visible());

    let mut cancel_window = Window::new(entry());
    drop(cancel_window.update(&Message::Cancel));
    assert!(!cancel_window.is_visible());
}

#[test]
fn view_builds_for_rectangular_polar_and_error_states() {
    let mut window = Window::new(entry());
    drop(window.view());

    window.select_representation(ComplexRepresentation::Polar, false);
    window.last_error = Some("catalog failed".to_owned());
    drop(window.view());
}
