use super::{
    CloseAction, Message, PythonShellHost, SampleLoadOutcome, ShellPreferences,
    TerminalKeyDecision, Window,
};
use iced::{
    Point,
    keyboard::{Key, Modifiers, key::Named},
    mouse,
    widget::text_editor,
};
use std::path::{Path, PathBuf};
use tiara_core::python_shell::{
    CaretPosition, CircuitElement, ExecutionOutcome, FontSettings, HIDE_MARKER, PlaceRequest,
    PythonMode, RunProgram,
};

#[derive(Default)]
struct FakeHost {
    preferences: ShellPreferences,
    startup_text: Option<String>,
    startup_path: Option<PathBuf>,
    saved_preferences: Option<ShellPreferences>,
    diagnostics_written: bool,
    session_finished: bool,
}

impl PythonShellHost for FakeHost {
    fn load_preferences(&mut self) -> Result<ShellPreferences, String> {
        Ok(self.preferences.clone())
    }

    fn save_preferences(&mut self, preferences: &ShellPreferences) -> Result<(), String> {
        self.saved_preferences = Some(preferences.clone());
        Ok(())
    }

    fn read_startup_document(&mut self, path: &Path) -> Result<Option<String>, String> {
        self.startup_path = Some(path.to_path_buf());
        Ok(self.startup_text.clone())
    }

    fn write_optional_wine_diagnostics(&mut self) -> Result<(), String> {
        self.diagnostics_written = true;
        Ok(())
    }

    fn finish_shell_session(&mut self) {
        self.session_finished = true;
    }
}

fn window() -> Window {
    Window::new(PathBuf::from("Examples/Python"))
}

#[allow(clippy::needless_pass_by_value)]
fn update(window: &mut Window, message: Message) {
    let _task = window.update(&message);
}

#[test]
fn exit_uses_a_host_close_query_without_saving() {
    let mut window = window();
    window.document.set_text("changed".to_owned());
    update(&mut window, Message::Exit);
    assert!(window.close_requested());
    assert!(!window.is_closed());
    update(&mut window, Message::CloseQueried(false));
    assert!(!window.is_closed());
    assert!(window.document.modified);
    update(&mut window, Message::Exit);
    update(&mut window, Message::CloseQueried(true));
    assert!(window.is_closed());
}

#[test]
fn hide_marker_uses_the_current_row_and_keeps_repeats() {
    let mut window = window();
    window.document.set_text("first\nsecond".to_owned());
    window.sync_editor_from_document();
    update(
        &mut window,
        Message::CaretMoved(CaretPosition { row: 1, column: 2 }),
    );
    update(&mut window, Message::HideMarker);
    update(&mut window, Message::HideMarker);
    assert_eq!(
        window.document.text,
        format!("first\n{HIDE_MARKER}\n{HIDE_MARKER}\nsecond")
    );
}

#[test]
fn new_document_uses_mode_extension_and_refreshes_caret() {
    let mut window = window();
    window.mode = PythonMode::NodalSolver;
    update(
        &mut window,
        Message::CaretMoved(CaretPosition { row: 8, column: 3 }),
    );
    update(&mut window, Message::NewDocument);
    assert_eq!(window.document.current_path, Path::new("noname.csv"));
    assert_eq!(window.caret_panel(), "Line:1 Col:1");
}

#[test]
fn open_cancel_is_a_no_op_and_success_sets_both_paths() {
    let mut window = window();
    let before = window.document.clone();
    update(&mut window, Message::OpenSelected(None));
    assert_eq!(window.document, before);
    let path = PathBuf::from("sample.py");
    update(
        &mut window,
        Message::DocumentLoaded {
            path: path.clone(),
            result: Ok("print(1)".to_owned()),
        },
    );
    assert_eq!(window.document.current_path, path);
    assert_eq!(
        window.document.baseline_path,
        Some(PathBuf::from("sample.py"))
    );
    assert!(!window.document.modified);
}

#[test]
fn save_as_normalizes_before_write_and_success_clears_modified() {
    let mut window = window();
    window.document.set_text("print(1)".to_owned());
    update(
        &mut window,
        Message::SavePathSelected(Some(PathBuf::from("C:/Work/Test.PY"))),
    );
    assert_eq!(window.document.current_path, Path::new("c:/work/test.py"));
    assert_eq!(
        window.pending_document_write(),
        Some(&PathBuf::from("c:/work/test.py"))
    );
    update(
        &mut window,
        Message::DocumentWritten {
            path: PathBuf::from("c:/work/test.py"),
            result: Ok(()),
        },
    );
    assert!(!window.document.modified);
}

#[test]
fn terminal_commands_clear_select_copy_and_export_without_touching_document() {
    let mut window = window();
    let document = window.document.clone();
    window.terminal.text = "output".to_owned();
    update(&mut window, Message::CopyTerminal);
    assert_eq!(window.last_clipboard_text(), Some("output"));
    assert_eq!(window.terminal.selection, 0..6);
    update(&mut window, Message::ClearTerminal);
    assert_eq!(window.terminal.text, ">>>  ");
    update(
        &mut window,
        Message::TerminalPathSelected(Some(PathBuf::from("terminal.txt"))),
    );
    assert_eq!(
        window.pending_terminal_write(),
        Some(&PathBuf::from("terminal.txt"))
    );
    assert_eq!(window.document, document);
}

#[test]
fn font_cancel_is_a_no_op_and_acceptance_changes_the_editor_font() {
    let mut window = window();
    let original = window.font.clone();
    update(&mut window, Message::RequestFont);
    assert!(window.font_dialog_requested());
    update(&mut window, Message::FontChosen(None));
    assert_eq!(window.font, original);
    let selected = FontSettings {
        family: "Consolas".to_owned(),
        size: 18.0,
        bold: true,
        italic: false,
    };
    update(&mut window, Message::FontChosen(Some(selected.clone())));
    assert_eq!(window.font, selected);
}

#[test]
fn run_exposes_a_typed_request_and_restores_prompt_on_completion() {
    let mut window = window();
    window.document.set_text("print(1)".to_owned());
    update(&mut window, Message::Run);
    let request = window.last_run_request().expect("run request");
    assert_eq!(request.program, RunProgram::Python);
    assert_eq!(request.source, "print(1)");
    assert!(window.terminal.text.is_empty());
    update(
        &mut window,
        Message::RunFinished(ExecutionOutcome::Completed {
            output: "1".to_owned(),
            result_image: Some(PathBuf::from("PyImage.png")),
        }),
    );
    assert_eq!(window.terminal.text, "1\n>>>  ");
    assert_eq!(
        window.last_image_request(),
        Some(&PathBuf::from("PyImage.png"))
    );
}

#[test]
fn place_uses_separate_schematic_and_application_adapters_and_closes() {
    let mut window = window();
    window.document.set_text("label".to_owned());
    update(&mut window, Message::Place);
    let normal = window.take_place_action().expect("normal place");
    assert!(matches!(
        normal.request,
        PlaceRequest::SchematicText { subtype: 7, .. }
    ));
    assert!(window.close_requested());
    window.mode = PythonMode::NodalSolver;
    update(&mut window, Message::Place);
    let first = window.take_place_action().expect("application place");
    assert!(matches!(
        first.request,
        PlaceRequest::ApplicationModel {
            initialize_context: true,
            ..
        }
    ));
    update(&mut window, Message::Place);
    let second = window
        .take_place_action()
        .expect("second application place");
    assert!(matches!(
        second.request,
        PlaceRequest::ApplicationModel {
            initialize_context: false,
            ..
        }
    ));
}

#[test]
fn mode_change_clears_unsaved_text_and_loads_only_the_current_sample() {
    let mut window = window();
    window.document.set_text("unsaved".to_owned());
    update(
        &mut window,
        Message::ModeSelected(PythonMode::NodalResistance),
    );
    assert_eq!(window.mode(), PythonMode::NodalResistance);
    assert_eq!(window.checked_mode(), PythonMode::NodalResistance);
    assert!(window.application_controls_enabled());
    assert_eq!(window.document.current_path, Path::new("noname.csv"));
    let path = PathBuf::from("Examples/Python/nodal/test_1.csv");
    update(
        &mut window,
        Message::SampleLoaded {
            mode: PythonMode::NodalResistance,
            path: path.clone(),
            outcome: SampleLoadOutcome::Loaded("row".to_owned()),
        },
    );
    assert_eq!(window.document.current_path, path);
    assert_eq!(window.document.text, "row");
}

#[test]
fn repeated_mode_selection_does_not_clear_or_schedule_a_sample() {
    let mut window = window();
    window.document.set_text("keep".to_owned());
    update(&mut window, Message::ModeSelected(PythonMode::Normal));
    assert_eq!(window.document.text, "keep");
    assert!(window.pending_sample_path().is_none());
}

#[test]
fn circuit_conversion_filters_recovered_kinds_and_replaces_editor() {
    let mut window = window();
    let elements = vec![
        CircuitElement {
            kind: 13,
            first: "n1".to_owned(),
            second: "n2".to_owned(),
            value: 2.0,
            fourth: "a".to_owned(),
            fifth: "b".to_owned(),
        },
        CircuitElement {
            kind: 1,
            first: "ignored".to_owned(),
            second: String::new(),
            value: 0.0,
            fourth: String::new(),
            fifth: String::new(),
        },
    ];
    update(&mut window, Message::ConvertCircuit(elements));
    assert_eq!(window.document.text, "n1,n2,2.0000,a,b");
    assert!(window.document.modified);
}

#[test]
fn editor_key_and_mouse_events_share_the_caret_status_refresh() {
    let mut window = window();

    window.editor_key_up(CaretPosition { row: 2, column: 3 });
    assert_eq!(window.caret_panel(), "Line:2 Col:3");
    window.editor_mouse_down(CaretPosition { row: 4, column: 5 });
    assert_eq!(window.caret_panel(), "Line:4 Col:5");
    window.editor_mouse_up(CaretPosition { row: 6, column: 7 });
    assert_eq!(window.caret_panel(), "Line:6 Col:7");
}

#[test]
fn update_routes_all_editor_interactions() {
    let mut window = window();

    update(
        &mut window,
        Message::EditorAction(text_editor::Action::SelectAll),
    );
    update(
        &mut window,
        Message::EditorKeyUp(CaretPosition { row: 2, column: 3 }),
    );
    update(
        &mut window,
        Message::EditorMouseDown(CaretPosition { row: 4, column: 5 }),
    );
    update(
        &mut window,
        Message::EditorMouseUp(CaretPosition { row: 6, column: 7 }),
    );

    assert_eq!(window.caret_panel(), "Line:6 Col:7");
}

#[test]
fn terminal_key_down_protects_only_left_and_backspace_inside_the_prompt() {
    let mut window = window();

    assert_eq!(
        window.terminal_key_down(5, &Key::Named(Named::ArrowLeft)),
        TerminalKeyDecision::Suppress
    );
    assert_eq!(
        window.terminal_key_down(5, &Key::Named(Named::Backspace)),
        TerminalKeyDecision::Suppress
    );
    assert_eq!(
        window.terminal_key_down(6, &Key::Named(Named::Backspace)),
        TerminalKeyDecision::Accept
    );
    assert_eq!(
        window.terminal_key_down(2, &Key::Named(Named::ArrowRight)),
        TerminalKeyDecision::Accept
    );
}

#[test]
fn unshifted_enter_prepares_the_newest_terminal_prompt_line() {
    let mut window = window();
    window.terminal.text = ">>>  first\noutput\n>>>  second".to_owned();

    window.terminal_key_up(&Key::Named(Named::Enter), Modifiers::SHIFT);
    assert!(window.last_run_request().is_none());
    window.terminal_key_up(&Key::Named(Named::Enter), Modifiers::empty());

    assert_eq!(
        window
            .last_run_request()
            .map(|request| request.source.as_str()),
        Some(" second")
    );
}

#[test]
fn terminal_right_click_maps_client_coordinates_to_screen_coordinates() {
    let mut window = window();

    window.terminal_mouse_down(
        mouse::Button::Left,
        Point::new(3.0, 4.0),
        Point::new(10.0, 20.0),
    );
    assert_eq!(window.terminal_context_menu_position(), None);
    window.terminal_mouse_down(
        mouse::Button::Right,
        Point::new(3.0, 4.0),
        Point::new(10.0, 20.0),
    );
    assert_eq!(
        window.terminal_context_menu_position(),
        Some(Point::new(13.0, 24.0))
    );
}

#[test]
fn update_routes_all_terminal_interactions() {
    let mut window = window();
    window.terminal.text = ">>>  command".to_owned();

    update(
        &mut window,
        Message::TerminalKeyDown {
            caret_column: 5,
            key: Key::Named(Named::ArrowLeft),
        },
    );
    update(
        &mut window,
        Message::TerminalKeyUp {
            key: Key::Named(Named::Enter),
            modifiers: Modifiers::SHIFT,
        },
    );
    update(
        &mut window,
        Message::TerminalMouseDown {
            button: mouse::Button::Right,
            client_position: Point::new(3.0, 4.0),
            screen_origin: Point::new(10.0, 20.0),
        },
    );
    update(&mut window, Message::SelectAllTerminal);

    assert_eq!(
        window.last_terminal_key_decision(),
        TerminalKeyDecision::Suppress
    );
    assert_eq!(window.terminal.selection, 0..12);
    assert_eq!(
        window.terminal_context_menu_position(),
        Some(Point::new(13.0, 24.0))
    );
}

#[test]
fn lifecycle_uses_the_host_for_preferences_startup_and_session_cleanup() {
    let mut window = window();
    let mut host = FakeHost {
        preferences: ShellPreferences {
            font: FontSettings {
                family: "Recovered Mono".to_owned(),
                size: 14.0,
                bold: false,
                italic: false,
            },
            last_file: Some(PathBuf::from("saved.py")),
        },
        startup_text: Some("print('saved')".to_owned()),
        ..FakeHost::default()
    };

    window.on_create(&mut host);
    assert!(window.execution_model_initialized());
    assert!(window.syntax_highlighting_enabled());
    assert_eq!(window.tab_width(), 4);
    window.on_show(&mut host);
    assert_eq!(host.startup_path, Some(PathBuf::from("saved.py")));
    assert_eq!(window.document().text, "print('saved')");
    assert!((window.font().size - 10.0).abs() < f32::EPSILON);
    assert!(window.editor_gutter_enabled());
    assert!(host.diagnostics_written);

    window.on_close(&mut host);
    assert_eq!(window.close_action(), CloseAction::Free);
    assert!(window.is_closed());
    assert!(host.session_finished);
    assert_eq!(
        host.saved_preferences
            .as_ref()
            .and_then(|preferences| preferences.last_file.as_deref()),
        Some(Path::new("saved.py"))
    );

    window.on_destroy();
    assert!(!window.execution_model_initialized());
}
