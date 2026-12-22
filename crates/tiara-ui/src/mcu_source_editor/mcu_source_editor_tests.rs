use super::*;

#[derive(Debug, Default)]
struct TestStore {
    writes: Vec<(PathBuf, Vec<String>)>,
    failure: Option<String>,
}

impl SourceTextStore for TestStore {
    fn load_lines(&mut self, _path: &Path) -> Result<Vec<String>, String> {
        Ok(Vec::new())
    }

    fn save_lines(&mut self, path: &Path, lines: &[String]) -> Result<(), String> {
        if let Some(failure) = &self.failure {
            return Err(failure.clone());
        }
        self.writes.push((path.to_owned(), lines.to_vec()));
        Ok(())
    }
}

#[derive(Debug)]
struct TestCompiler {
    report: Result<AssemblyCompileReport, String>,
    requests: Vec<AssemblyCompileRequest>,
}

#[derive(Debug, Default)]
struct TestLifecycleHost {
    calls: Vec<&'static str>,
    cursor_reads: usize,
}

impl EditorLifecycleHost for TestLifecycleHost {
    fn initialize_editor_services(&mut self) {
        self.calls.push("initialize");
    }

    fn install_editor_message_hook(&mut self) {
        self.calls.push("install-hook");
    }

    fn activate_editor(&mut self) {
        self.calls.push("activate");
    }

    fn cursor_status(
        &mut self,
        line_label_resource: u16,
        column_label_resource: u16,
    ) -> CursorStatus {
        assert_eq!(line_label_resource, LINE_LABEL_RESOURCE);
        assert_eq!(column_label_resource, COLUMN_LABEL_RESOURCE);
        self.cursor_reads += 1;
        CursorStatus {
            line: 4,
            column: 9,
            display_text: "Line: 4 Column: 9".to_owned(),
        }
    }
}

#[test]
fn lifecycle_initializes_activates_and_refreshes_cursor_status() {
    let mut window = test_window();
    window.error_line = Some(12);
    let mut host = TestLifecycleHost::default();

    window.create(&mut host);
    assert_eq!(window.lifecycle(), LifecycleState::Created);
    assert_eq!(window.error_line(), None);
    assert_eq!(host.calls, ["initialize", "install-hook"]);

    window.show(&mut host);
    window.editor_mouse_down(&mut host);
    window.editor_key_up(&mut host);

    assert_eq!(window.lifecycle(), LifecycleState::Visible);
    assert_eq!(host.calls, ["initialize", "install-hook", "activate"]);
    assert_eq!(host.cursor_reads, 3);
    assert_eq!(window.cursor_status().map(|status| status.line), Some(4));
    assert_eq!(
        window
            .cursor_status()
            .map(|status| status.display_text.as_str()),
        Some("Line: 4 Column: 9")
    );
}

impl AssemblyCompiler for TestCompiler {
    fn compile(
        &mut self,
        request: &AssemblyCompileRequest,
    ) -> Result<AssemblyCompileReport, String> {
        self.requests.push(request.clone());
        self.report.clone()
    }
}

#[test]
fn save_replaces_macro_staging_and_accepts_without_file_output() {
    let mut window = test_window();

    drop(window.update(Message::SaveToMacro));

    assert_eq!(window.target_lines(), ["MOV A, B", "END"]);
    assert!(window.accepted());
    assert!(window.closed());
    assert!(window.messages().is_empty());
}

#[test]
fn compile_writes_temporary_source_and_reports_success() {
    let mut window = test_window();
    let mut store = TestStore::default();
    let mut compiler = TestCompiler {
        report: Ok(AssemblyCompileReport::Success),
        requests: Vec::new(),
    };

    let report = window.compile_current_source(&mut store, &mut compiler, true);

    assert_eq!(report, Ok(AssemblyCompileReport::Success));
    assert_eq!(store.writes[0].0, PathBuf::from("temp/flash_rom.asm"));
    assert_eq!(compiler.requests[0].mcu_identifier, "PIC16F84");
    assert!(compiler.requests[0].use_external_toolchain);
    assert_eq!(window.messages(), [COMPILE_SUCCESS]);
    assert!(!window.accepted());
    assert!(!window.closed());
}

#[test]
fn compile_failure_replaces_messages_and_centers_the_error_line() {
    let mut window = test_window();
    let mut store = TestStore::default();
    let mut compiler = TestCompiler {
        report: Ok(AssemblyCompileReport::Failure {
            message: "unknown opcode".to_owned(),
            line: 7,
        }),
        requests: Vec::new(),
    };

    let report = window.compile_current_source(&mut store, &mut compiler, false);

    assert!(matches!(
        report,
        Ok(AssemblyCompileReport::Failure { line: 7, .. })
    ));
    assert_eq!(window.messages(), ["Error: unknown opcode in line 7"]);
    assert_eq!(window.error_line(), Some(7));
    assert_eq!(window.centered_error_line(), Some(7));
    assert!(window.editor_focused());
}

#[test]
fn compiler_exception_keeps_old_messages_after_source_write() {
    let mut window = test_window();
    window.messages.push("old message".to_owned());
    window.error_line = Some(3);
    let mut store = TestStore::default();
    let mut compiler = TestCompiler {
        report: Err("DLL unavailable".to_owned()),
        requests: Vec::new(),
    };

    let error = window
        .compile_current_source(&mut store, &mut compiler, false)
        .expect_err("the compiler error must propagate");

    assert_eq!(error, "DLL unavailable");
    assert_eq!(store.writes.len(), 1);
    assert_eq!(window.messages(), ["old message"]);
    assert_eq!(window.error_line(), None);
}

#[test]
fn export_cancel_is_noop_and_acceptance_writes_without_committing() {
    let mut window = test_window();
    let mut store = TestStore::default();

    window
        .export_current_source(None, &mut store)
        .expect("cancel must succeed");
    assert!(store.writes.is_empty());

    window
        .export_current_source(Some(Path::new("output.asm")), &mut store)
        .expect("export must succeed");

    assert_eq!(store.writes[0].0, PathBuf::from("output.asm"));
    assert!(!window.accepted());
    assert!(!window.closed());
}

fn test_window() -> Window {
    Window::new(
        vec!["MOV A, B".to_owned(), "END".to_owned()],
        vec!["old".to_owned()],
        "PIC16F84",
        "temp",
    )
}
