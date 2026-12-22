use std::cell::RefCell;
use std::rc::Rc;

use super::{EditorMode, MAXIMUM_VALUES, Message, TEMPERATURE_TITLE, TITLE, Window};

#[test]
fn empty_input_builds_start_midpoint_and_end() {
    let window = Window::new(Rc::new(RefCell::new(Vec::new())), 2.0, 6.0);
    assert_eq!(window.working_values(), &[2.0, 4.0, 6.0]);
}

#[test]
fn add_uses_one_or_twenty_percent_growth() {
    let mut empty = Window::new(Rc::new(RefCell::new(Vec::new())), 0.0, 0.0);
    empty.clear();
    empty.add_generated_value();
    assert_eq!(empty.working_values(), &[1.0]);
    empty.add_generated_value();
    assert!((empty.working_values()[1] - 1.2).abs() <= f64::EPSILON);
}

#[test]
fn add_stops_at_recovered_capacity() {
    let values = Rc::new(RefCell::new(vec![1.0; MAXIMUM_VALUES]));
    let mut window = Window::new(values, 0.0, 1.0);
    window.add_generated_value();
    assert_eq!(window.working_values().len(), MAXIMUM_VALUES);
}

#[test]
fn remove_keeps_two_value_minimum_but_clear_can_empty_grid() {
    let values = Rc::new(RefCell::new(vec![1.0, 2.0, 3.0]));
    let mut window = Window::new(values, 0.0, 1.0);
    assert!(window.remove_last());
    assert!(!window.remove_last());
    window.update(Message::Clear);
    assert!(window.working_values().is_empty());
}

#[test]
fn accept_rebuilds_before_close_query_checks_minimum() {
    let values = Rc::new(RefCell::new(vec![1.0, 2.0]));
    let mut window = Window::new(Rc::clone(&values), 0.0, 1.0);
    window.clear();
    window.add_generated_value();
    window.update(Message::ValueChanged(0, "5".to_owned()));
    window.update(Message::Accept);
    assert_eq!(values.borrow().as_slice(), &[5.0]);
    assert_eq!(window.output_count(), 1);
    assert!(!window.query_close());
}

#[test]
fn activation_selects_the_caption_for_the_owner_mode_only() {
    let mut window = Window::new(Rc::new(RefCell::new(Vec::new())), 2.0, 6.0);
    window.activate();
    assert_eq!(window.title(), TITLE);
    assert_eq!(window.working_values(), &[2.0, 4.0, 6.0]);

    window.set_mode(EditorMode::Temperature);
    window.activate();
    assert_eq!(window.title(), TEMPERATURE_TITLE);
    assert_eq!(window.working_values(), &[2.0, 4.0, 6.0]);
}
