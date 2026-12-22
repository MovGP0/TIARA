use std::cell::RefCell;
use std::rc::Rc;

use tiara_core::goal_functions::{DcGoalKind, DcGoalRecord};

use super::{Message, Window};

#[test]
fn constructor_loads_the_last_existing_record() {
    let records = Rc::new(RefCell::new(vec![
        DcGoalRecord::new(DcGoalKind::Minimum, 0.0, 0.0),
        DcGoalRecord::new(DcGoalKind::Value, 12.0, 3.0),
    ]));

    let window = Window::new(records);

    assert_eq!(window.kind, DcGoalKind::Value);
    assert_eq!(window.value, "12");
    assert_eq!(window.tolerance_percent, "3");
}

#[test]
fn iced_update_replaces_the_caller_shared_record() {
    let records = Rc::new(RefCell::new(vec![DcGoalRecord::new(
        DcGoalKind::Value,
        10.0,
        5.0,
    )]));
    let mut window = Window::new(Rc::clone(&records));

    window.update(Message::KindSelected(DcGoalKind::Maximum));
    window.update(Message::ValueChanged("not parsed".to_owned()));
    window.update(Message::Ok);

    assert_eq!(
        records.borrow().as_slice(),
        &[DcGoalRecord::new(DcGoalKind::Maximum, 0.0, 0.0)]
    );
}

#[test]
fn value_parse_failure_leaves_the_list_cleared_and_blocks_one_close() {
    let records = Rc::new(RefCell::new(vec![DcGoalRecord::new(
        DcGoalKind::Minimum,
        0.0,
        0.0,
    )]));
    let mut window = Window::new(Rc::clone(&records));

    window.update(Message::KindSelected(DcGoalKind::Value));
    window.update(Message::ValueChanged("invalid".to_owned()));
    window.update(Message::Ok);

    assert!(records.borrow().is_empty());
    assert!(!window.query_close());
    assert!(window.query_close());
}

#[test]
fn numeric_error_update_keeps_only_the_first_message() {
    let records = Rc::new(RefCell::new(Vec::new()));
    let mut window = Window::new(records);

    window.update(Message::NumericError("first".to_owned()));
    window.update(Message::NumericError("second".to_owned()));

    assert_eq!(window.last_error.as_deref(), Some("first"));
}
