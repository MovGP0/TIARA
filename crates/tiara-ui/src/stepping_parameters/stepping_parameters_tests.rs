use std::cell::RefCell;
use std::rc::Rc;

use tiara_core::parameter_stepping::{ParameterStepRecord, SweepMode};

use super::{DialogResult, Frame, FrameMessage, Message, Window};

#[test]
fn update_routes_frame_accept_and_remove_messages() {
    let records = Rc::new(RefCell::new(Vec::new()));
    let mut window = Window::new("R1=100", Rc::clone(&records));
    let _ = window.update(Message::Frame(FrameMessage::CasesChanged("4".to_owned())));
    let _ = window.update(Message::Accept);
    assert_eq!(records.borrow()[0].cases, 4);
    let _ = window.update(Message::Remove);
    assert!(records.borrow().is_empty());
}
use crate::parameter_step_list_editor;

#[test]
fn frame_latches_only_the_first_validation_error() {
    let mut frame = Frame::new(ParameterStepRecord::defaults("R".to_owned(), 10.0));
    frame.update(FrameMessage::StartChanged("invalid".to_owned()));
    frame.update(FrameMessage::EndChanged("invalid".to_owned()));
    let _ = frame.read_and_validate();
    assert!(frame.has_error());
    assert_eq!(frame.last_error.as_deref(), Some("Invalid start value"));
}

#[test]
fn typed_edit_error_routes_share_the_same_first_error_latch() {
    let mut frame = Frame::new(ParameterStepRecord::defaults("R".to_owned(), 10.0));

    frame.report_float_edit_error("invalid start");
    frame.report_integer_edit_error("invalid cases");

    assert!(frame.has_error());
    assert_eq!(frame.last_error.as_deref(), Some("invalid start"));
}

#[test]
fn sweep_mode_controls_list_button_and_range_rules() {
    let mut frame = Frame::new(ParameterStepRecord::defaults("R".to_owned(), 10.0));
    frame.select_sweep_mode(SweepMode::List);
    assert!(frame.list_button_enabled());
    frame.update(FrameMessage::StartChanged("0".to_owned()));
    frame.update(FrameMessage::EndChanged("0".to_owned()));
    let _ = frame.read_and_validate();
    assert!(!frame.has_error());
    frame.select_sweep_mode(SweepMode::Logarithmic);
    let _ = frame.read_and_validate();
    assert!(frame.has_error());
}

#[test]
fn accepted_list_editor_copies_values_and_count() {
    let mut frame = Frame::new(ParameterStepRecord::defaults("R".to_owned(), 10.0));
    frame.open_list_editor();
    frame.update(FrameMessage::ListEditor(
        parameter_step_list_editor::Message::Accept,
    ));
    frame.close_list_editor(DialogResult::Accepted);
    assert_eq!(frame.working_record.list_values.len(), 3);
    assert_eq!(frame.working_record.cases, 3);
}

#[test]
fn form_loads_existing_record_by_parameter_name() {
    let mut existing = ParameterStepRecord::defaults("R1".to_owned(), 100.0);
    existing.cases = 7;
    let records = Rc::new(RefCell::new(vec![existing]));
    let window = Window::new("R1=120", records);
    assert_eq!(window.current_index, Some(0));
    assert_eq!(window.frame.working_record.cases, 7);
}

#[test]
fn invalid_frame_does_not_change_collection_and_vetoes_close() {
    let records = Rc::new(RefCell::new(Vec::new()));
    let mut window = Window::new("R1=100", Rc::clone(&records));
    window
        .frame
        .update(FrameMessage::StartChanged("100".to_owned()));
    window
        .frame
        .update(FrameMessage::EndChanged("100".to_owned()));
    assert!(!window.accept());
    assert!(records.borrow().is_empty());
    assert!(!window.query_close());
}

#[test]
fn add_update_and_remove_change_the_caller_collection() {
    let records = Rc::new(RefCell::new(Vec::new()));
    let mut window = Window::new("R1=100", Rc::clone(&records));
    assert!(window.accept());
    assert_eq!(records.borrow().len(), 1);
    window
        .frame
        .update(FrameMessage::CasesChanged("4".to_owned()));
    assert!(window.accept());
    assert_eq!(records.borrow()[0].cases, 4);
    window.remove();
    assert!(records.borrow().is_empty());
}

#[test]
fn list_without_values_is_stored_as_linear() {
    let records = Rc::new(RefCell::new(Vec::new()));
    let mut window = Window::new("R1=100", Rc::clone(&records));
    window.frame.select_sweep_mode(SweepMode::List);
    assert!(window.accept());
    assert_eq!(records.borrow()[0].sweep_mode, SweepMode::Linear);
}
