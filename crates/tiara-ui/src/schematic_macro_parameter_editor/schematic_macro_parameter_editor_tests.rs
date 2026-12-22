use iced::Size;

use super::*;
use crate::macro_parameter_editor_lifecycle::ResizeConstraints;

#[test]
fn update_routes_each_parameter_editor_message() {
    let mut window = Window::new(Vec::new(), String::new());
    for message in [
        Message::NameChanged {
            row: 0,
            value: "A".to_owned(),
        },
        Message::ValueChanged {
            row: 0,
            value: "1".to_owned(),
        },
        Message::NameChanged {
            row: usize::MAX,
            value: "ignored".to_owned(),
        },
        Message::ValueChanged {
            row: usize::MAX,
            value: "ignored".to_owned(),
        },
        Message::Add,
        Message::Delete,
        Message::Accept,
        Message::Cancel,
    ] {
        drop(window.update(message));
    }
    assert_eq!(window.serialized_result(), "A=1");
}

struct RecordingLifecycle {
    size: Size,
    constraints: Vec<ResizeConstraints>,
    help_context_calls: usize,
}

impl LifecycleAdapter for RecordingLifecycle {
    fn current_size(&self) -> Size {
        self.size
    }

    fn apply_resize_constraints(&mut self, constraints: ResizeConstraints) {
        self.constraints.push(constraints);
    }

    fn set_help_context(&mut self, _help_context: u32) {
        self.help_context_calls += 1;
    }
}

#[test]
fn form_create_applies_only_the_recovered_vertical_resize_constraints() {
    let window = Window::new(Vec::new(), String::new());
    let mut lifecycle = RecordingLifecycle {
        size: Size::new(519.0, 282.0),
        constraints: Vec::new(),
        help_context_calls: 0,
    };

    window.initialize_lifecycle(&mut lifecycle);

    assert_eq!(lifecycle.constraints.len(), 1);
    let constraints = lifecycle.constraints[0];
    assert!((constraints.minimum_size.width - 519.0).abs() <= f32::EPSILON);
    assert!((constraints.minimum_size.height - 282.0).abs() <= f32::EPSILON);
    assert!((constraints.maximum_width - 519.0).abs() <= f32::EPSILON);
    assert_eq!(lifecycle.help_context_calls, 0);
}

#[test]
fn add_appends_a_cleared_row_without_selecting_or_accepting() {
    let mut window = Window::new(
        vec![ParameterRow {
            name: "gain".to_owned(),
            value: "1".to_owned(),
        }],
        String::new(),
    );

    drop(window.update(Message::Add));

    assert_eq!(window.rows().len(), 2);
    assert_eq!(window.rows()[1], ParameterRow::default());
    assert_eq!(window.modal_result(), None);
}

#[test]
fn delete_removes_only_the_last_row_and_keeps_one_row() {
    let mut window = Window::new(
        vec![ParameterRow::default(), ParameterRow::default()],
        String::new(),
    );

    drop(window.update(Message::Delete));
    assert_eq!(window.rows().len(), 1);
    drop(window.update(Message::Delete));
    assert_eq!(window.rows().len(), 1);
}

#[test]
fn invalid_name_preserves_the_old_result_and_does_not_accept() {
    let mut window = Window::new(
        vec![ParameterRow {
            name: "TEMP".to_owned(),
            value: "1".to_owned(),
        }],
        "old".to_owned(),
    );

    drop(window.update(Message::Accept));

    assert_eq!(window.serialized_result(), "old");
    assert_eq!(window.modal_result(), None);
    assert_eq!(
        window.last_error(),
        Some(&ParameterEditorError::ReservedName("TEMP".to_owned()))
    );
}

#[test]
fn valid_rows_replace_the_result_quote_composites_and_accept() {
    let mut window = Window::new(
        vec![
            ParameterRow {
                name: "gain".to_owned(),
                value: "2".to_owned(),
            },
            ParameterRow {
                name: "model".to_owned(),
                value: "a,b".to_owned(),
            },
            ParameterRow {
                name: "unused".to_owned(),
                value: String::new(),
            },
        ],
        "old".to_owned(),
    );

    window.accept();

    assert_eq!(window.serialized_result(), "gain=2,\"model=a,b\"");
    assert_eq!(window.modal_result(), Some(1));
    assert!(window.last_error().is_none());
}
