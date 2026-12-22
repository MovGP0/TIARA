use super::*;

struct NumericEvaluator;

impl ExpressionEvaluator for NumericEvaluator {
    fn evaluate(&self, expression: &str, _context: &[ExpressionRecord]) -> Result<f64, String> {
        expression.parse::<f64>().map_err(|error| error.to_string())
    }
}

#[derive(Default)]
struct TextProvider {
    requested: Vec<u32>,
}

impl ColumnTextProvider for TextProvider {
    fn text(&mut self, resource_id: u32) -> String {
        self.requested.push(resource_id);
        format!("text-{resource_id:x}")
    }
}

#[derive(Default)]
struct ValueEditor {
    values: Vec<String>,
}

impl ValueCellEditor for ValueEditor {
    fn configure_for_value(&mut self, value: &str) {
        self.values.push(value.to_owned());
    }
}

struct ParameterDialog {
    accepted: bool,
    replacement: Vec<RuntimeParameterObject>,
    calls: Vec<(String, String)>,
}

impl ParameterDialogAdapter for ParameterDialog {
    type Error = String;

    fn edit_parameter(
        &mut self,
        name: &str,
        value: &str,
        working_objects: &mut Vec<RuntimeParameterObject>,
    ) -> Result<bool, Self::Error> {
        self.calls.push((name.to_owned(), value.to_owned()));
        if self.accepted {
            working_objects.clone_from(&self.replacement);
        }
        Ok(self.accepted)
    }
}

fn valid_rows() -> Vec<GlobalParameterRow> {
    vec![
        GlobalParameterRow::new("gain", "2", true),
        GlobalParameterRow::new("internal", "3", false),
    ]
}

fn window() -> Window {
    Window::new(
        valid_rows(),
        vec![
            RuntimeParameterObject {
                name: "gain".to_owned(),
                factor: 2,
            },
            RuntimeParameterObject {
                name: "internal".to_owned(),
                factor: 3,
            },
        ],
    )
}

#[test]
fn fun_0143a7c0_initializes_headers_flags_helpers_and_first_value_cell() {
    let mut window = window();
    let mut texts = TextProvider::default();
    let mut editor = ValueEditor::default();

    window.form_create(&mut texts, &mut editor, &["INTERNAL".to_owned()]);

    assert_eq!(texts.requested, [0x836, 0x832]);
    assert_eq!(window.column_headers(), &["text-836", "text-832", ""]);
    assert!(window.rows()[0].is_visible());
    assert!(!window.rows()[1].is_visible());
    assert_eq!(window.locked_parameter_names(), ["gain", "internal"]);
    assert_eq!(window.selected_column(), Some(GridColumn::Value));
    assert_eq!(editor.values, ["2"]);
    assert_eq!(window.help_context(), HELP_CONTEXT);
    assert!(window.checkmark_image_loaded());
}

#[test]
fn fun_0143a7c0_empty_input_creates_one_visible_row_without_select_callback() {
    let mut window = Window::new(Vec::new(), Vec::new());
    let mut texts = TextProvider::default();
    let mut editor = ValueEditor::default();

    window.form_create(&mut texts, &mut editor, &[]);

    assert_eq!(window.rows(), [GlobalParameterRow::new("", "", true)]);
    assert!(editor.values.is_empty());
    assert_eq!(window.selected_column(), None);
}

#[test]
fn fun_0143aec0_releases_helper_resources_but_preserves_grid_rows() {
    let mut window = window();
    let mut texts = TextProvider::default();
    let mut editor = ValueEditor::default();
    window.form_create(&mut texts, &mut editor, &[]);
    window.syntax_results.push(ExpressionRecord {
        name: "temporary".to_owned(),
        expression: "1".to_owned(),
        result: Some(1.0),
    });

    window.form_destroy();

    assert_eq!(window.rows().len(), 2);
    assert!(window.syntax_results().is_empty());
    assert!(window.working_parameter_objects().is_empty());
    assert!(window.locked_parameter_names().is_empty());
    assert!(!window.checkmark_image_loaded());
}

#[test]
fn fun_0143af00_selects_and_focuses_the_first_value_cell() {
    let mut window = window();
    window.selected_row = 1;

    let mut environment = EditorEnvironment::default();
    drop(window.update(Message::Shown, &mut environment, &NumericEvaluator));

    assert_eq!(window.selected_row(), 0);
    assert_eq!(window.selected_column(), Some(GridColumn::Value));
    assert_eq!(window.grid_focus_generation(), 1);
}

#[test]
fn fun_0143afb0_draws_a_centered_checked_visibility_cell() {
    let mut window = window();
    let mut texts = TextProvider::default();
    let mut editor = ValueEditor::default();
    window.form_create(&mut texts, &mut editor, &[]);

    let drawing = window.parameter_editor_draw_cell(
        GridColumn::Visibility,
        0,
        Rectangle {
            x: 10.0,
            y: 20.0,
            width: 30.0,
            height: 20.0,
        },
        true,
    );

    assert!(drawing.selected_background);
    assert_eq!(
        drawing.checkbox,
        Some(CheckboxCell {
            bounds: Rectangle {
                x: 18.0,
                y: 23.0,
                width: 14.0,
                height: 14.0,
            },
            checked: true,
        })
    );
    assert_eq!(
        window
            .parameter_editor_draw_cell(GridColumn::Name, 0, Rectangle::default(), false,)
            .checkbox,
        None
    );
}

#[test]
fn fun_0143b130_acceptance_rebuilds_names_from_edited_working_objects() -> Result<(), String> {
    let mut window = window();
    let mut dialog = ParameterDialog {
        accepted: true,
        replacement: vec![RuntimeParameterObject {
            name: "replacement".to_owned(),
            factor: 7,
        }],
        calls: Vec::new(),
    };

    let accepted = window.parameter_editor_ellipsis_clicked(1, &mut dialog)?;

    assert!(accepted);
    assert_eq!(dialog.calls, [("internal".to_owned(), "3".to_owned())]);
    assert_eq!(window.locked_parameter_names(), ["replacement"]);
    Ok(())
}

#[test]
fn fun_0143b2e0_applies_name_value_and_visibility_selection_rules() {
    let mut window = window();
    let mut texts = TextProvider::default();
    let mut editor = ValueEditor::default();
    window.form_create(&mut texts, &mut editor, &[]);
    editor.values.clear();
    let bounds = Rectangle {
        x: 0.0,
        y: 0.0,
        width: 20.0,
        height: 20.0,
    };

    let name =
        window.parameter_editor_select_cell(GridColumn::Name, 0, bounds, true, true, &mut editor);
    let value =
        window.parameter_editor_select_cell(GridColumn::Value, 1, bounds, true, true, &mut editor);
    let visibility = window.parameter_editor_select_cell(
        GridColumn::Visibility,
        1,
        bounds,
        true,
        true,
        &mut editor,
    );

    assert!(!name.can_select);
    assert!(value.can_select);
    assert_eq!(editor.values, ["3"]);
    assert!(!visibility.can_select);
    assert_eq!(
        visibility.checkbox,
        Some(CheckboxCell {
            bounds: Rectangle {
                x: 3.0,
                y: 3.0,
                width: 14.0,
                height: 14.0,
            },
            checked: true,
        })
    );
    assert_eq!(window.selected_row(), 1);
    assert_eq!(window.selected_column(), Some(GridColumn::Value));
}

#[test]
fn fun_0143b2e0_guarded_or_noncurrent_selection_preserves_caller_result() {
    let mut window = window();
    let mut editor = ValueEditor::default();
    window.grid_update_guard = true;

    let guarded = window.parameter_editor_select_cell(
        GridColumn::Value,
        0,
        Rectangle::default(),
        false,
        true,
        &mut editor,
    );
    window.grid_update_guard = false;
    let noncurrent = window.parameter_editor_select_cell(
        GridColumn::Value,
        0,
        Rectangle::default(),
        true,
        false,
        &mut editor,
    );

    assert!(!guarded.can_select);
    assert!(noncurrent.can_select);
    assert!(editor.values.is_empty());
    assert_eq!(window.grid_invalidation_generation(), 2);
}

#[test]
fn add_inserts_after_selection_and_sets_the_flag() {
    let mut window = window();
    window.selected_row = 0;

    window.add_row();

    assert_eq!(window.rows().len(), 3);
    assert_eq!(window.selected_row(), 1);
    assert_eq!(window.rows()[1], GlobalParameterRow::new("", "", true));
    assert_eq!(window.row_flag(1), Some(true));
    assert!(!window.grid_update_guard());
    assert_eq!(window.grid_focus_generation(), 1);
}

#[test]
fn delete_preserves_one_row_and_always_refreshes_focus() {
    let mut window = Window::new(vec![GlobalParameterRow::new("only", "1", true)], Vec::new());

    window.delete_selected_row();

    assert_eq!(window.rows().len(), 1);
    assert_eq!(window.grid_focus_generation(), 1);
    assert!(!window.grid_update_guard());
}

#[test]
fn invalid_commit_vetoes_the_modal_result_without_changing_runtime() {
    let mut window = Window::new(vec![GlobalParameterRow::new("", "1", true)], Vec::new());
    let mut environment = EditorEnvironment::default();

    window.commit(&mut environment);

    assert_eq!(window.modal_result(), Some(0));
    assert!(!window.closed());
    assert!(matches!(
        window.last_error(),
        Some(EditorError::Validation(
            GlobalParameterValidationError::EmptyName { row: 0 }
        ))
    ));
    assert!(environment.runtime.objects.is_empty());
}

#[test]
fn valid_commit_updates_objects_and_transfers_runtime_ownership() {
    let mut window = window();
    let mut environment = EditorEnvironment {
        document_objects: vec![ParameterTextObject {
            id: 4,
            object_type: 8,
            state: 2,
            lines: vec!["old=1".to_owned()],
            bounds: Bounds {
                width: 5.0,
                height: 1.0,
                ..Bounds::default()
            },
        }],
        attached_object: Some(4),
        ..EditorEnvironment::default()
    };

    window.commit(&mut environment);

    assert_eq!(window.modal_result(), Some(1));
    assert!(window.closed());
    assert!((environment.runtime.derived_aggregate - 6.0).abs() < f64::EPSILON);
    assert_eq!(environment.runtime.objects.len(), 2);
    assert_eq!(
        environment.document_objects[0].lines,
        [
            "gain=2",
            "@ Configuration begin",
            "internal",
            ".@ Configuration end"
        ]
    );
    assert_eq!(environment.invalidations.len(), 1);
}

#[test]
fn syntax_check_stores_temporary_results_without_committing() {
    let mut window = window();
    let mut environment = EditorEnvironment::default();

    drop(window.update(Message::SyntaxCheck, &mut environment, &NumericEvaluator));

    assert_eq!(window.syntax_results()[0].result, Some(2.0));
    assert_eq!(window.syntax_results()[1].result, Some(3.0));
    assert!(environment.runtime.objects.is_empty());
    assert!(!window.closed());
}

#[test]
fn place_refreshes_document_inserts_type_two_and_closes() {
    let mut window = window();
    let mut environment = EditorEnvironment {
        pointer_position: Point::new(10.0, 20.0),
        ..EditorEnvironment::default()
    };

    window.place_in_schematic(&mut environment);

    assert!(window.closed());
    assert!(environment.document_changed);
    assert_eq!(environment.placed_objects.len(), 1);
    assert_eq!(environment.placed_objects[0].subtype, 2);
    assert_eq!(
        environment.placed_objects[0].position,
        Point::new(10.0, 20.0)
    );
    assert_eq!(environment.refresh_generation, 1);
}

#[test]
fn update_routes_every_global_parameter_editor_message() {
    let mut editor = window();
    let mut environment = EditorEnvironment::default();

    drop(editor.update(Message::Shown, &mut environment, &NumericEvaluator));
    drop(editor.update(Message::SelectRow(1), &mut environment, &NumericEvaluator));
    drop(editor.update(Message::SelectRow(99), &mut environment, &NumericEvaluator));
    drop(editor.update(
        Message::NameChanged {
            row: 0,
            value: "renamed".to_owned(),
        },
        &mut environment,
        &NumericEvaluator,
    ));
    drop(editor.update(
        Message::NameChanged {
            row: 99,
            value: "ignored".to_owned(),
        },
        &mut environment,
        &NumericEvaluator,
    ));
    drop(editor.update(
        Message::ValueChanged {
            row: 0,
            value: "4".to_owned(),
        },
        &mut environment,
        &NumericEvaluator,
    ));
    drop(editor.update(
        Message::ValueChanged {
            row: 99,
            value: "ignored".to_owned(),
        },
        &mut environment,
        &NumericEvaluator,
    ));
    drop(editor.update(
        Message::VisibilityChanged {
            row: 0,
            visible: false,
        },
        &mut environment,
        &NumericEvaluator,
    ));
    drop(editor.update(Message::Add, &mut environment, &NumericEvaluator));
    drop(editor.update(Message::Delete, &mut environment, &NumericEvaluator));
    drop(editor.update(Message::SyntaxCheck, &mut environment, &NumericEvaluator));
    drop(editor.update(Message::Accept, &mut environment, &NumericEvaluator));

    assert_eq!(editor.selected_row(), 1);
    assert_eq!(editor.rows()[0].name, "renamed");
    assert_eq!(editor.rows()[0].value, "4");
    assert!(!editor.rows()[0].is_visible());
    assert!(editor.closed());

    let mut placed = window();
    drop(placed.update(Message::Place, &mut environment, &NumericEvaluator));
    assert_eq!(environment.placed_objects.len(), 1);

    let mut canceled = window();
    drop(canceled.update(Message::Cancel, &mut environment, &NumericEvaluator));
    assert!(canceled.closed());

    let _view = editor.view();
}
