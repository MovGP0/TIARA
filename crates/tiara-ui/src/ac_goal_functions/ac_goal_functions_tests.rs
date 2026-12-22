use std::cell::RefCell;
use std::rc::Rc;

use tiara_core::goal_functions::{AcGoalKind, AcGoalRecord, AcGoalUnit};

use super::{HELP_CONTEXT, Message, UnitConversionError, Window};

#[test]
fn update_rebuilds_the_caller_shared_record_list() {
    let records = Rc::new(RefCell::new(vec![AcGoalRecord::new(
        AcGoalKind::Minimum,
        [7.0, 1.0, 0.0, 0.0, 0.0],
        AcGoalUnit::Volts,
    )]));
    let mut window = Window::new(Rc::clone(&records));

    window.update(Message::Checked(AcGoalKind::Minimum, false));
    window.update(Message::Checked(AcGoalKind::CenterFrequency, true));
    window.update(Message::ValueChanged(
        AcGoalKind::CenterFrequency,
        0,
        "1000".to_owned(),
    ));
    window.update(Message::UnitSelected(
        AcGoalKind::CenterFrequency,
        AcGoalUnit::Decibels,
    ));
    window.update(Message::Ok);

    let records = records.borrow();
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].kind, AcGoalKind::CenterFrequency);
    assert!((records[0].values[0] - 1000.0).abs() <= f64::EPSILON);
}

#[test]
fn invalid_frequency_value_blocks_one_close_request() {
    let records = Rc::new(RefCell::new(Vec::new()));
    let mut window = Window::new(records);

    window.update(Message::Checked(AcGoalKind::LowPass, true));
    window.update(Message::ValueChanged(
        AcGoalKind::LowPass,
        0,
        "0".to_owned(),
    ));
    window.update(Message::Ok);

    assert!(!window.query_close());
    assert!(window.query_close());
}

#[test]
fn no_selection_clears_the_shared_list() {
    let records = Rc::new(RefCell::new(vec![AcGoalRecord::new(
        AcGoalKind::Maximum,
        [1.0; 5],
        AcGoalUnit::Decibels,
    )]));
    let mut window = Window::new(Rc::clone(&records));

    window.update(Message::Checked(AcGoalKind::Maximum, false));
    window.update(Message::Ok);

    assert!(records.borrow().is_empty());
}

#[test]
fn checklist_click_selects_matching_page_and_enables_ok_from_any_check() {
    let records = Rc::new(RefCell::new(Vec::new()));
    let mut window = Window::new(records);

    window.synchronize_checklist_click(Some(AcGoalKind::BandPass.index()));
    assert_eq!(window.active_page, Some(AcGoalKind::BandPass));
    assert!(!window.ok_enabled);

    window.update(Message::Checked(AcGoalKind::Minimum, true));
    window.synchronize_checklist_click(Some(99));
    assert_eq!(window.active_page, None);
    assert!(window.ok_enabled);
}

#[test]
fn shared_unit_handler_converts_the_tag_paired_target_edit() {
    let records = Rc::new(RefCell::new(Vec::new()));
    let mut window = Window::new(records);
    window.edits[AcGoalKind::BandPass.index()].values =
        ["100".to_owned(), "10".to_owned(), "5".to_owned()];

    let decibels = window
        .convert_target_unit(AcGoalKind::BandPass, AcGoalUnit::Decibels)
        .expect("linear target");
    assert!((decibels - 20.0).abs() <= f64::EPSILON);
    assert_eq!(
        window.edits[AcGoalKind::BandPass.index()].values,
        ["100", "20", "5"]
    );

    let volts = window
        .convert_target_unit(AcGoalKind::BandPass, AcGoalUnit::Volts)
        .expect("decibel target");
    assert!((volts - 10.0).abs() <= 1.0e-12);

    window.edits[AcGoalKind::BandPass.index()].values[1] = "1e50".to_owned();
    let saturated = window
        .convert_target_unit(AcGoalKind::BandPass, AcGoalUnit::Volts)
        .expect("extreme decibel target");
    assert!(saturated.is_finite());
    assert!((saturated - 300.0_f64.exp()).abs() <= f64::EPSILON);
}

#[test]
fn decibel_conversion_uses_floor_and_invalid_text_is_reported() {
    let records = Rc::new(RefCell::new(Vec::new()));
    let mut window = Window::new(records);
    window.edits[AcGoalKind::Minimum.index()].values[0] = "0".to_owned();
    let floor = window
        .convert_target_unit(AcGoalKind::Minimum, AcGoalUnit::Decibels)
        .expect("zero target");
    assert!((floor + 100.0).abs() <= f64::EPSILON);

    window.edits[AcGoalKind::Minimum.index()].values[0] = "invalid".to_owned();
    assert_eq!(
        window.convert_target_unit(AcGoalKind::Minimum, AcGoalUnit::Volts),
        Err(UnitConversionError::InvalidTargetValue)
    );
    assert_eq!(
        window.edits[AcGoalKind::Minimum.index()].unit,
        AcGoalUnit::Volts
    );
}

#[test]
fn form_create_restores_records_first_selection_and_help_context() {
    let records = Rc::new(RefCell::new(vec![
        AcGoalRecord::new(
            AcGoalKind::HighPass,
            [2.0, 3.0, 4.0, 0.0, 0.0],
            AcGoalUnit::Volts,
        ),
        AcGoalRecord::new(
            AcGoalKind::Minimum,
            [5.0, 6.0, 0.0, 0.0, 0.0],
            AcGoalUnit::Decibels,
        ),
    ]));

    let window = Window::new(records);

    assert_eq!(window.active_page, Some(AcGoalKind::HighPass));
    assert!(window.ok_enabled);
    assert_eq!(window.help_context, HELP_CONTEXT);
    assert_eq!(
        window.edits[AcGoalKind::HighPass.index()].values,
        ["2", "3", "4"]
    );
    assert_eq!(
        window.edits[AcGoalKind::HighPass.index()].unit,
        AcGoalUnit::Volts
    );
    assert!(window.edits[AcGoalKind::Minimum.index()].checked);
}

#[test]
fn form_create_with_empty_records_selects_center_and_disables_ok() {
    let window = Window::new(Rc::new(RefCell::new(Vec::new())));

    assert_eq!(window.active_page, Some(AcGoalKind::CenterFrequency));
    assert!(!window.ok_enabled);
}

#[test]
fn numeric_error_handler_keeps_only_first_error_until_close_query() {
    let mut window = Window::new(Rc::new(RefCell::new(Vec::new())));

    window.update(Message::NumericError("first".to_owned()));
    window.update(Message::NumericError("second".to_owned()));

    assert_eq!(window.last_error.as_deref(), Some("first"));
    assert!(!window.query_close());
    window.update(Message::NumericError("third".to_owned()));
    assert_eq!(window.last_error.as_deref(), Some("third"));
}

#[test]
fn page_change_applies_width_and_safely_ignores_missing_page() {
    let mut window = Window::new(Rc::new(RefCell::new(Vec::new())));
    window.active_page_content_width = 42.0;

    assert!(!window.apply_active_page_change(None));
    assert!((window.active_page_content_width - 42.0).abs() <= f32::EPSILON);
    assert!(window.apply_active_page_change(Some(AcGoalKind::Maximum)));
    assert_eq!(window.active_page, Some(AcGoalKind::Maximum));
    assert!((window.active_page_content_width - 150.0).abs() <= f32::EPSILON);
}
