use iced::Size;
use tiara_core::parameter_editor::{MacroValueRule, SpiceValueValidation};

use super::*;
use crate::macro_parameter_editor_lifecycle::ResizeConstraints;

struct RecordingLifecycle {
    size: Size,
    constraints: Vec<ResizeConstraints>,
    help_contexts: Vec<u32>,
}

impl LifecycleAdapter for RecordingLifecycle {
    fn current_size(&self) -> Size {
        self.size
    }

    fn apply_resize_constraints(&mut self, constraints: ResizeConstraints) {
        self.constraints.push(constraints);
    }

    fn set_help_context(&mut self, help_context: u32) {
        self.help_contexts.push(help_context);
    }
}

#[derive(Debug)]
struct TestHost {
    config: SpiceSerializationConfig,
    current_text: String,
    decoded_rows: Vec<ParameterRow>,
    applied: Vec<String>,
}

impl Host for TestHost {
    fn serialization_config(&self) -> SpiceSerializationConfig {
        self.config.clone()
    }

    fn current_parameter_text(&self) -> &str {
        &self.current_text
    }

    fn decode_parameter_rows(&self, serialized: &str) -> Vec<ParameterRow> {
        assert_eq!(serialized, self.current_text);
        self.decoded_rows.clone()
    }

    fn apply_serialized_text(&mut self, serialized: String) {
        serialized.clone_into(&mut self.current_text);
        self.applied.push(serialized);
    }
}

fn host() -> TestHost {
    TestHost {
        config: SpiceSerializationConfig {
            pair_separator: ';',
            validation: SpiceValueValidation::None,
            quoted_value_prefixes: vec![String::from("PWL(")],
        },
        current_text: String::from("old=1"),
        decoded_rows: vec![ParameterRow {
            name: String::from("old"),
            value: String::from("1"),
        }],
        applied: Vec::new(),
    }
}

#[test]
fn form_create_applies_vertical_resize_constraints_clears_modes_and_sets_help() {
    let mut window = Window::new_grid(
        Vec::new(),
        SpiceSerializationConfig::default(),
        String::new(),
    );
    window.editor_mode_flags = [true, true];
    let mut lifecycle = RecordingLifecycle {
        size: Size::new(480.0, 120.0),
        constraints: Vec::new(),
        help_contexts: Vec::new(),
    };

    window.initialize_lifecycle(&mut lifecycle);

    assert_eq!(window.editor_mode_flags(), [false, false]);
    assert_eq!(lifecycle.constraints.len(), 1);
    let constraints = lifecycle.constraints[0];
    assert!((constraints.minimum_size.width - 480.0).abs() <= f32::EPSILON);
    assert!((constraints.minimum_size.height - 120.0).abs() <= f32::EPSILON);
    assert!((constraints.maximum_width - 480.0).abs() <= f32::EPSILON);
    assert_eq!(lifecycle.help_contexts, [HELP_CONTEXT]);
}

#[test]
fn validation_failure_vetoes_exactly_one_close_request() {
    let mut window = Window::new_grid(
        vec![ParameterRow {
            name: "count".to_owned(),
            value: "-1".to_owned(),
        }],
        SpiceSerializationConfig {
            pair_separator: ',',
            validation: SpiceValueValidation::Typed(vec![MacroValueRule::NonNegativeInteger]),
            quoted_value_prefixes: Vec::new(),
        },
        String::new(),
    );

    window.accept();

    assert!(!window.query_close());
    assert!(window.query_close());
}

#[test]
fn accepted_grid_validates_rows_serializes_complete_pairs_and_sets_modal_result() {
    let mut window = Window::new_grid(
        vec![
            ParameterRow {
                name: "gain".to_owned(),
                value: "1k".to_owned(),
            },
            ParameterRow {
                name: String::new(),
                value: String::new(),
            },
        ],
        SpiceSerializationConfig::default(),
        "old".to_owned(),
    );

    drop(window.update(Message::Accept));

    assert_eq!(window.staged_result(), "gain=1k");
    assert_eq!(window.modal_result(), Some(1));
    assert!(window.last_error().is_none());
}

#[test]
fn validation_error_interrupts_acceptance_after_clearing_the_staged_result() {
    let mut window = Window::new_grid(
        vec![ParameterRow {
            name: "count".to_owned(),
            value: "-1".to_owned(),
        }],
        SpiceSerializationConfig {
            pair_separator: ',',
            validation: SpiceValueValidation::Typed(vec![MacroValueRule::NonNegativeInteger]),
            quoted_value_prefixes: Vec::new(),
        },
        "old".to_owned(),
    );

    drop(window.update(Message::Accept));

    assert_eq!(window.staged_result(), "");
    assert_eq!(window.modal_result(), None);
    assert_eq!(
        window.last_error(),
        Some(&ParameterEditorError::NegativeInteger("-1".to_owned()))
    );
}

#[test]
fn custom_separator_mode_skips_value_validation_and_quotes_selected_composites() {
    let mut window = Window::new_grid(
        vec![ParameterRow {
            name: "table".to_owned(),
            value: "PWL(0,1)".to_owned(),
        }],
        SpiceSerializationConfig {
            pair_separator: ';',
            validation: SpiceValueValidation::None,
            quoted_value_prefixes: vec!["PWL(".to_owned()],
        },
        String::new(),
    );

    window.accept();

    assert_eq!(window.staged_result(), "\"table=PWL(0,1)\"");
    assert_eq!(window.modal_result(), Some(1));
}

#[test]
fn memo_mode_appends_only_nonempty_lines_without_a_trailing_separator() {
    let mut window = Window::new_memo(
        &[String::new(), "a=1".to_owned(), "b=2".to_owned()],
        ';',
        "old".to_owned(),
    );

    window.accept();

    assert_eq!(window.staged_result(), "a=1;b=2");
    assert_eq!(window.modal_result(), Some(1));
}

#[test]
fn bridge_copies_host_modes_and_applies_only_accepted_serialized_text() {
    let mut host = host();

    let result = edit_host_parameters(&mut host, |editor| {
        drop(editor.update(Message::NameChanged {
            row: 0,
            value: String::from("table"),
        }));
        drop(editor.update(Message::ValueChanged {
            row: 0,
            value: String::from("PWL(0,1)"),
        }));
        editor.accept();
    });

    assert_eq!(result, 1);
    assert_eq!(host.applied, [String::from("\"table=PWL(0,1)\"")]);
    assert_eq!(host.current_text, "\"table=PWL(0,1)\"");
}

#[test]
fn bridge_cancel_discards_staged_changes_without_applying_text() {
    let mut host = host();

    let result = edit_host_parameters(&mut host, |editor| {
        drop(editor.update(Message::ValueChanged {
            row: 0,
            value: String::from("changed"),
        }));
        drop(editor.update(Message::Cancel));
    });

    assert_eq!(result, 2);
    assert!(host.applied.is_empty());
    assert_eq!(host.current_text, "old=1");
}

#[test]
fn bridge_failed_accept_does_not_apply_or_report_modal_ok() {
    let mut host = host();
    host.config.validation = SpiceValueValidation::Typed(vec![MacroValueRule::NonNegativeInteger]);
    host.decoded_rows[0].value = String::from("-1");

    let result = edit_host_parameters(&mut host, Window::accept);

    assert_eq!(result, 0);
    assert!(host.applied.is_empty());
    assert_eq!(host.current_text, "old=1");
}
