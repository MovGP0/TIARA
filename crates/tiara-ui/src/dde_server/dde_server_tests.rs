use super::*;

struct Source {
    result: Result<String, AdapterError>,
    indexes: Vec<usize>,
}

impl MacroTextSource for Source {
    fn text_at(&mut self, index: usize) -> Result<String, AdapterError> {
        self.indexes.push(index);
        self.result.clone()
    }
}

struct Executor {
    result: Result<MacroExecution, AdapterError>,
    commands: Vec<String>,
}

impl MacroCommandExecutor for Executor {
    fn execute(&mut self, command: &str) -> Result<MacroExecution, AdapterError> {
        self.commands.push(command.to_owned());
        self.result.clone()
    }
}

#[derive(Default)]
struct Cleaner {
    calls: usize,
    error: Option<AdapterError>,
}

impl LegacyWorkFileCleaner for Cleaner {
    fn remove_legacy_work_files(&mut self) -> Result<(), AdapterError> {
        self.calls += 1;
        self.error.clone().map_or(Ok(()), Err)
    }
}

#[test]
fn fun_0139fd50_reads_item_zero_and_delegates_exact_text() {
    let mut server = DdeServer::default();
    let mut source = Source {
        result: Ok("  NewCircuit()  ".to_owned()),
        indexes: Vec::new(),
    };
    let execution = MacroExecution {
        command_succeeded: true,
    };
    let mut executor = Executor {
        result: Ok(execution),
        commands: Vec::new(),
    };

    let result = server.editor_execute_macro(&mut source, &mut executor);

    assert_eq!(result, Ok(execution));
    assert_eq!(source.indexes, [0]);
    assert_eq!(executor.commands, ["  NewCircuit()  "]);
    assert!(server.command_succeeded);
}

#[test]
fn fun_0139fd50_passes_an_empty_macro_to_the_interpreter() {
    let mut server = DdeServer {
        command_succeeded: true,
        ..DdeServer::default()
    };
    let mut source = Source {
        result: Ok(String::new()),
        indexes: Vec::new(),
    };
    let mut executor = Executor {
        result: Ok(MacroExecution {
            command_succeeded: false,
        }),
        commands: Vec::new(),
    };

    let result = server.editor_execute_macro(&mut source, &mut executor);

    assert_eq!(result.map(|value| value.command_succeeded), Ok(false));
    assert_eq!(executor.commands, [""]);
    assert!(!server.command_succeeded);
}

#[test]
fn fun_0139fd50_source_error_does_not_call_executor_or_change_state() {
    let error = AdapterError::new("payload unavailable");
    let mut server = DdeServer {
        command_succeeded: true,
        ..DdeServer::default()
    };
    let mut source = Source {
        result: Err(error.clone()),
        indexes: Vec::new(),
    };
    let mut executor = Executor {
        result: Ok(MacroExecution {
            command_succeeded: false,
        }),
        commands: Vec::new(),
    };

    assert_eq!(
        server.editor_execute_macro(&mut source, &mut executor),
        Err(error)
    );
    assert!(executor.commands.is_empty());
    assert!(server.command_succeeded);
}

#[test]
fn fun_0139fd50_executor_error_preserves_command_success_state() {
    let error = AdapterError::new("interpreter unavailable");
    let mut server = DdeServer {
        command_succeeded: true,
        ..DdeServer::default()
    };
    let mut source = Source {
        result: Ok("RefreshWire()".to_owned()),
        indexes: Vec::new(),
    };
    let mut executor = Executor {
        result: Err(error.clone()),
        commands: Vec::new(),
    };

    assert_eq!(
        server.editor_execute_macro(&mut source, &mut executor),
        Err(error)
    );
    assert!(server.command_succeeded);
}

#[test]
fn fun_013a3120_appends_initial_entry_runs_cleanup_and_sets_mode() {
    let mut server = DdeServer::default();
    let mut cleaner = Cleaner::default();

    let result = server.form_create(
        StartupData {
            initial_list_entry: "Recovered static value".to_owned(),
            remove_legacy_work_files: true,
        },
        &mut cleaner,
    );

    assert_eq!(result, Ok(()));
    assert_eq!(server.list_entries, ["Recovered static value"]);
    assert!(server.command_succeeded);
    assert_eq!(cleaner.calls, 1);
    assert_eq!(server.startup_mode, 2);
}

#[test]
fn fun_013a3120_skips_cleanup_when_the_recovered_flag_is_clear() {
    let mut server = DdeServer::default();
    let mut cleaner = Cleaner::default();

    let result = server.form_create(
        StartupData {
            initial_list_entry: "entry".to_owned(),
            remove_legacy_work_files: false,
        },
        &mut cleaner,
    );

    assert_eq!(result, Ok(()));
    assert_eq!(cleaner.calls, 0);
    assert_eq!(server.startup_mode, 2);
}

#[test]
fn fun_013a3120_cleanup_error_preserves_the_recovered_write_order() {
    let mut server = DdeServer {
        startup_mode: 9,
        ..DdeServer::default()
    };
    let error = AdapterError::new("delete failed");
    let mut cleaner = Cleaner {
        calls: 0,
        error: Some(error.clone()),
    };

    let result = server.form_create(
        StartupData {
            initial_list_entry: "entry".to_owned(),
            remove_legacy_work_files: true,
        },
        &mut cleaner,
    );

    assert_eq!(result, Err(error));
    assert_eq!(server.list_entries, ["entry"]);
    assert!(server.command_succeeded);
    assert_eq!(server.startup_mode, 9);
}

#[test]
fn fun_013a4f60_clears_only_the_activation_marker() {
    let mut server = DdeServer {
        list_entries: vec!["keep".to_owned()],
        command_succeeded: true,
        activation_marker: 27,
        startup_mode: 2,
    };

    server.update(Message::Activated);

    assert_eq!(server.activation_marker, 0);
    assert_eq!(server.list_entries, ["keep"]);
    assert!(server.command_succeeded);
    assert_eq!(server.startup_mode, 2);
}
