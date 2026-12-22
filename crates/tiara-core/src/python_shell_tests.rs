use super::{
    CaretPosition, CircuitElement, Document, ExecutionOutcome, FontSettings, HIDE_MARKER,
    PlaceRequest, PythonMode, RUN_TIMEOUT, RunProgram, SaveDisposition, TerminalDocument,
    convert_circuit_elements, plan_mode_transition, prepare_place, prepare_run,
};
use std::path::{Path, PathBuf};

#[test]
fn generated_document_uses_the_selected_mode_extension() {
    let mut document = Document::default();
    document.create_blank(PythonMode::NodalSolver);
    assert_eq!(document.current_path, Path::new("noname.csv"));
    assert!(document.text.is_empty());
    assert!(document.modified);
    assert_eq!(document.title(), "Python Shell - <noname.csv>");
}

#[test]
fn hide_marker_inserts_at_the_current_row_without_deduplication() {
    let mut document = Document {
        text: "first\nsecond".to_owned(),
        ..Document::default()
    };
    document.insert_hide_marker(1);
    document.insert_hide_marker(1);
    assert_eq!(
        document.text,
        format!("first\n{HIDE_MARKER}\n{HIDE_MARKER}\nsecond")
    );
}

#[test]
fn save_dispatch_keeps_the_recovered_literal_noname_python_rule() {
    let mut document = Document::default();
    assert_eq!(document.save_disposition(), SaveDisposition::SelectPath);
    document.create_blank(PythonMode::NodalSolver);
    assert_eq!(
        document.save_disposition(),
        SaveDisposition::Write(PathBuf::from("noname.csv"))
    );
}

#[test]
fn save_as_lowercases_ascii_path_and_keeps_the_open_baseline() {
    let mut document = Document {
        baseline_path: Some(PathBuf::from("baseline.py")),
        ..Document::default()
    };
    let path = document.accept_save_as_path(Path::new("C:/Work/MyFile.PY"));
    assert_eq!(path, Path::new("c:/work/myfile.py"));
    assert_eq!(document.baseline_path, Some(PathBuf::from("baseline.py")));
}

#[test]
fn terminal_clear_copy_and_select_preserve_the_prompt_selection() {
    let mut terminal = TerminalDocument::default();
    terminal.text.push_str("print(1)");
    terminal.select_all();
    assert_eq!(terminal.selected_text(), Some(">>>  print(1)"));
    terminal.clear_and_restore_prompt();
    assert_eq!(terminal.text, ">>>  ");
    assert_eq!(terminal.prompt_position, terminal.text.len());
    assert!(terminal.input_ready);
}

#[test]
fn execution_timeout_restores_the_prompt() {
    let mut terminal = TerminalDocument::default();
    terminal.clear_for_execution();
    terminal.finish_execution(&ExecutionOutcome::TimedOut);
    assert_eq!(terminal.text, "Timeout received\n>>>  ");
    assert!(terminal.input_ready);
}

#[test]
fn mode_plan_marks_same_mode_as_a_loader_no_op() {
    let same = plan_mode_transition(PythonMode::Normal, PythonMode::Normal);
    let changed = plan_mode_transition(PythonMode::Normal, PythonMode::NodalResistance);
    assert!(!same.changed);
    assert!(changed.changed);
    assert!(changed.application_controls_enabled);
    assert_eq!(changed.file_filter, ("CSV file", "csv"));
}

#[test]
fn run_request_maps_each_mode_to_a_typed_program() {
    let normal = prepare_run(PythonMode::Normal, "print(1)".to_owned());
    let nodal = prepare_run(PythonMode::NodalResistance, "data".to_owned());
    assert_eq!(normal.program, RunProgram::Python);
    assert_eq!(normal.timeout, RUN_TIMEOUT);
    assert_eq!(
        nodal.program,
        RunProgram::Executable("nodal-resistance.exe")
    );
    assert_eq!(nodal.input_name, "temp.csv");
}

#[test]
fn place_adapter_separates_schematic_and_application_models() {
    let font = FontSettings::default();
    let normal = prepare_place(PythonMode::Normal, "label", &font, false);
    let application = prepare_place(PythonMode::NodalSolver, "a\nb", &font, false);
    assert!(matches!(
        normal.request,
        PlaceRequest::SchematicText { subtype: 7, .. }
    ));
    assert!(matches!(
        application.request,
        PlaceRequest::ApplicationModel {
            initialize_context: true,
            ..
        }
    ));
    assert!(normal.request_close && application.request_close);
}

#[test]
fn circuit_conversion_filters_kinds_and_uses_four_decimals() {
    let elements = [
        CircuitElement {
            kind: 9,
            first: "A".to_owned(),
            second: "B".to_owned(),
            value: 1.25,
            fourth: "C".to_owned(),
            fifth: "D".to_owned(),
        },
        CircuitElement {
            kind: 12,
            first: "ignored".to_owned(),
            second: String::new(),
            value: 0.0,
            fourth: String::new(),
            fifth: String::new(),
        },
    ];
    assert_eq!(convert_circuit_elements(&elements), ["A,B,1.2500,C,D"]);
}

#[test]
fn caret_panel_uses_one_based_row_and_column() {
    assert_eq!(
        CaretPosition { row: 4, column: 7 }.panel_text(),
        "Line:4 Col:7"
    );
}
