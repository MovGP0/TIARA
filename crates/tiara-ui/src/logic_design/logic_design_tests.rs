use super::*;
use crate::minterm_maxterm_result::ResultContent;

#[test]
fn update_routes_every_logic_design_message() {
    let mut window = Window::default();
    for message in [
        Message::VariableCountChanged("3".to_owned()),
        Message::FunctionChanged("A+B".to_owned()),
        Message::ApplyVariableCount,
        Message::NewFunction,
        Message::OperationSelected(Operation::TruthTable),
        Message::Help,
    ] {
        window.update(message);
    }
    assert_eq!(window.take_action(), Some(Action::OpenHelp));
}

#[derive(Default)]
struct CreationHost(Vec<u32>);

#[derive(Default)]
struct VariableCountHost(Vec<String>);

struct ExpressionHost {
    valid: bool,
    events: Vec<String>,
}

#[derive(Default)]
struct CloseHost(Vec<u32>);

impl LogicDesignCloseHost for CloseHost {
    fn close_if_open(&mut self, window: LogicDesignOwnedWindow) {
        self.0.push(window.recovered_pointer_address());
    }
}

impl LogicDesignExpressionHost for ExpressionHost {
    fn set_help_hint_delay(&mut self, milliseconds: u32) {
        self.events.push(format!("delay:{milliseconds}"));
    }

    fn load_message(&mut self, resource_id: u32) -> String {
        self.events.push(format!("message:{resource_id:x}"));
        "Expression changed".to_owned()
    }

    fn reset_dependent_results(&mut self) {
        self.events.push("reset-results".to_owned());
    }

    fn expression_is_valid(&mut self, expression: &str) -> bool {
        self.events.push(format!("validate:{expression}"));
        self.valid
    }
}

impl LogicDesignVariableCountHost for VariableCountHost {
    fn set_help_hint_delay(&mut self, milliseconds: u32) {
        self.0.push(format!("delay:{milliseconds}"));
    }

    fn populate_variable_names(&mut self, count: usize, names: &mut [String; 8]) {
        self.0.push(format!("names:{count}"));
        names[0] = "Input".to_owned();
    }

    fn load_message(&mut self, resource_id: u32) -> String {
        self.0.push(format!("message:{resource_id:x}"));
        "Variable count changed".to_owned()
    }
}

impl LogicDesignCreationHost for CreationHost {
    fn set_help_hint_delay(&mut self, milliseconds: u32) {
        self.0.push(milliseconds);
    }
}

#[test]
fn creation_restores_fixed_form_arrays_flags_text_and_help_delay() {
    let mut window = Window::default();
    let mut host = CreationHost::default();
    window.variable_count_text = "8".to_owned();
    window.function_expression = "A+B".to_owned();
    window.mode_flags.fill(false);
    window.term_values.fill(9);
    window.term_enabled.fill(0);
    window.primary_tables[4].fill(7);
    window.secondary_tables[6].fill(8);
    window.end_action = EndActionState::Enabled;

    window.create(&mut host);

    assert_eq!(window.variable_count_text, "3");
    assert!(window.function_expression.is_empty());
    assert_eq!(window.help_text, DEFAULT_HELP_TEXT);
    assert_eq!(window.mode_flags, INITIAL_MODE_FLAGS);
    assert_eq!(window.term_values, vec![0; TERM_COUNT]);
    assert_eq!(window.term_enabled, vec![1; TERM_COUNT]);
    assert!(
        window
            .primary_tables
            .iter()
            .flatten()
            .all(|value| *value == 0)
    );
    assert!(
        window
            .secondary_tables
            .iter()
            .flatten()
            .all(|value| *value == 0)
    );
    assert_eq!(window.end_action, EndActionState::Disabled);
    assert_eq!(window.help_context, 1_000);
    assert_eq!(host.0, [1_000]);
}

#[test]
fn variable_count_change_normalizes_names_signature_availability_and_message() {
    let mut window = Window::default();
    let mut results = seeded_results();
    let mut host = VariableCountHost::default();

    window
        .variable_count_changed("5".to_owned(), &mut results, &mut host)
        .expect("valid count");

    assert_eq!(window.variable_count, 5);
    assert_eq!(
        &window.variable_names,
        &["Input", "B", "C", "D", "E", "", "", ""]
    );
    assert_eq!(window.function_signature, "F(Input,B,C,D,E)");
    assert_eq!(window.operation_available, [false, true]);
    assert_eq!(window.variable_count_message, "Variable count changed");
    assert_eq!(host.0, ["delay:1100", "names:5", "message:88e"]);
}

#[test]
fn empty_variable_count_change_updates_only_help_delay() {
    let mut window = Window::default();
    let mut results = seeded_results();
    let mut host = VariableCountHost::default();

    window
        .variable_count_changed(String::new(), &mut results, &mut host)
        .expect("empty input is deferred");

    assert_eq!(window.variable_count, 0);
    assert_eq!(host.0, ["delay:1100"]);
}

#[test]
fn expression_change_resets_results_and_validates_normalized_text() {
    let mut window = Window::default();
    let mut host = ExpressionHost {
        valid: true,
        events: Vec::new(),
    };
    window.derived_primary = "old".to_owned();
    window.derived_secondary = "old".to_owned();
    window.variable_names[0] = "Input".to_owned();

    window.function_expression_changed("a+b".to_owned(), &mut host);

    assert_eq!(window.function_expression, "a+b");
    assert!(window.recalculation_required);
    assert!(window.derived_primary.is_empty());
    assert!(window.derived_secondary.is_empty());
    assert!(window.variable_names.iter().all(String::is_empty));
    assert_eq!(window.variable_count_message, "Expression changed");
    assert_eq!(
        host.events,
        ["delay:1200", "message:88e", "reset-results", "validate:A+B",]
    );
}

#[test]
fn rejected_expression_change_removes_final_entered_character() {
    let mut window = Window::default();
    let mut host = ExpressionHost {
        valid: false,
        events: Vec::new(),
    };

    window.function_expression_changed("A+?".to_owned(), &mut host);

    assert_eq!(window.function_expression, "A+");
}

#[test]
fn entering_expression_normalizes_every_double_quote() {
    let mut window = Window {
        function_expression: "A\" + \"B".to_owned(),
        ..Window::default()
    };

    window.function_expression_entered();

    assert_eq!(window.function_expression, "A' + 'B");
}

#[test]
fn exiting_expression_normalizes_every_double_quote() {
    let mut window = Window {
        function_expression: "\"A\" * B".to_owned(),
        ..Window::default()
    };

    window.function_expression_exited();

    assert_eq!(window.function_expression, "'A' * B");
}

#[test]
fn activation_restores_default_help_hint_delay() {
    let window = Window::default();
    let mut host = CreationHost::default();

    window.activate(&mut host);

    assert_eq!(host.0, [1_000]);
}

#[test]
fn close_releases_every_recovered_owned_window_slot_in_order() {
    let window = Window::default();
    let mut host = CloseHost::default();

    window.close(&mut host);

    assert_eq!(
        host.0,
        [
            0x0200_1a00,
            0x0200_1cc8,
            0x0200_4ae8,
            0x0200_40c0,
            0x0200_1d58,
            0x0200_1900,
            0x0200_48c8,
            0x0200_3230,
            0x0200_1d60,
        ]
    );
}

#[test]
fn auxiliary_input_change_marks_recalculation_required() {
    let mut window = Window {
        recalculation_required: false,
        ..Window::default()
    };

    window.auxiliary_input_changed();

    assert!(window.recalculation_required);
}

#[test]
fn applying_changed_count_clears_results_clamps_and_rebuilds_help() {
    let mut window = Window::default();
    let mut results = seeded_results();
    window.variable_count_text = "10".to_owned();
    window
        .apply_variable_count(&mut results)
        .expect("valid count");
    assert_eq!(window.variable_count, 8);
    assert_eq!(window.variable_count_text, "8");
    assert_eq!(window.help_text, "( ) / ' \" + * A B C D E F G H");
    assert!(window.recalculation_required);
    assert!(results.content().is_empty());
}

#[test]
fn applying_same_or_invalid_count_preserves_recovered_boundaries() {
    let mut window = Window::default();
    let mut results = seeded_results();
    window.variable_count = 3;
    window.variable_count_text = "3".to_owned();
    window
        .apply_variable_count(&mut results)
        .expect("same count");
    assert!(!results.content().is_empty());
    window.variable_count_text = "invalid".to_owned();
    assert!(window.apply_variable_count(&mut results).is_err());
    assert_eq!(window.variable_count, 3);
}

#[test]
fn new_function_restores_defaults_without_closing() {
    let mut window = Window::default();
    let mut results = seeded_results();
    window.variable_count = 5;
    window.variable_count_text = "5".to_owned();
    window.function_expression = "A+B".to_owned();
    window.start_new_function(&mut results);
    assert_eq!(window.variable_count, 0);
    assert_eq!(window.variable_count_text, "3");
    assert_eq!(window.help_text, DEFAULT_HELP_TEXT);
    assert!(window.function_expression.is_empty());
    assert!(results.content().is_empty());
}

#[test]
fn minterm_maxterm_rejects_small_count_and_shows_before_calculation() {
    let mut window = Window::default();
    let mut host = Host::default();
    assert_eq!(
        window.show_minterm_maxterm(&mut host),
        OperationResult::RejectedVariableCount
    );
    assert_eq!(host.events, ["minimum"]);
    window.variable_count = 3;
    host.events.clear();
    assert_eq!(
        window.show_minterm_maxterm(&mut host),
        OperationResult::Completed
    );
    assert_eq!(
        host.events,
        ["show:minterm", "callback:3", "calculate:true", "callback:0"]
    );
    assert_eq!(window.help_context, MINTERM_MAXTERM_CONTEXT);
}

#[test]
fn truth_table_preserves_recovered_double_show() {
    let mut window = accepted_window(3);
    let mut host = Host::default();
    assert_eq!(
        window.show_truth_table(&mut host),
        OperationResult::Completed
    );
    assert_eq!(
        host.events,
        [
            "callback:3",
            "calculate:true",
            "callback:0",
            "show:truth",
            "show:truth"
        ]
    );
    assert!(!window.recalculation_required);
    assert!(!window.operation_active);
}

#[test]
fn veitch_and_quine_apply_their_distinct_show_limits() {
    let mut window = accepted_window(5);
    let mut host = Host::default();
    assert_eq!(
        window.show_veitch_karnaugh(&mut host),
        OperationResult::ResultNotShownForVariableCount
    );
    assert!(!host.events.iter().any(|event| event.starts_with("show:")));
    host.events.clear();
    assert_eq!(
        window.show_quine_mccluskey(&mut host),
        OperationResult::Completed
    );
    assert!(host.events.contains(&"show:quine".to_owned()));
}

#[test]
fn schematic_stops_on_parse_error_and_enforces_six_variable_limit() {
    let mut window = accepted_window(4);
    let mut host = Host {
        calculation_outcome: CalculationOutcome::ParseError,
        ..Host::default()
    };
    assert_eq!(
        window.show_schematic(&mut host),
        OperationResult::ParseStopped
    );
    assert_eq!(host.events, ["calculate:true"]);
    assert!(window.recalculation_required);
    window.variable_count = 6;
    host.calculation_outcome = CalculationOutcome::Success;
    host.events.clear();
    assert_eq!(
        window.show_schematic(&mut host),
        OperationResult::ResultNotShownForVariableCount
    );
    assert_eq!(
        host.events,
        ["calculate:true", "callback:3", "callback:0", "size"]
    );
}

#[test]
fn help_uses_current_operation_context_and_localized_candidate() {
    let mut window = accepted_window(3);
    let mut host = Host::default();
    let _ = window.show_quine_mccluskey(&mut host);
    let mut help = Help::default();
    window.open_help(Path::new("help"), &mut help);
    assert_eq!(help.candidate, PathBuf::from("help").join(HELP_FILE_NAME));
    assert_eq!(
        help.opened,
        Some((QUINE_MCCLUSKEY_CONTEXT, PathBuf::from("localized.chm")))
    );
}

#[test]
fn form_help_event_opens_localized_context_and_suppresses_default_help() {
    let window = Window::default();
    let mut help = Help::default();

    let outcome = window.handle_help_event(Path::new("help"), &mut help);

    assert_eq!(
        outcome,
        HelpEventOutcome {
            event_result: true,
            invoke_default_help: false,
        }
    );
    assert_eq!(help.candidate, PathBuf::from("help").join(HELP_FILE_NAME));
    assert_eq!(
        help.opened,
        Some((DEFAULT_HELP_CONTEXT, PathBuf::from("localized.chm")))
    );
}

fn accepted_window(variable_count: i32) -> Window {
    Window {
        variable_count,
        ..Window::default()
    }
}

fn seeded_results() -> minterm_maxterm_result::Window {
    let mut results = minterm_maxterm_result::Window::default();
    results.replace_content(ResultContent {
        minterm: "m".to_owned(),
        maxterm: "M".to_owned(),
        simplified_minterm: "sm".to_owned(),
        simplified_maxterm: "sM".to_owned(),
        simplification_steps: vec!["step".to_owned()],
        function_text: "f".to_owned(),
    });
    results
}

#[derive(Default)]
struct Host {
    events: Vec<String>,
    calculation_outcome: CalculationOutcome,
}

impl LogicDesignHost for Host {
    fn show_minimum_variable_error(&mut self) {
        self.events.push("minimum".to_owned());
    }
    fn show_schematic_size_error(&mut self) {
        self.events.push("size".to_owned());
    }
    fn framework_callback(&mut self, value: u8) {
        self.events.push(format!("callback:{value}"));
    }
    fn calculate(&mut self, recalculate: bool) -> CalculationOutcome {
        self.events.push(format!("calculate:{recalculate}"));
        self.calculation_outcome
    }
    fn show_form(&mut self, form: ResultForm) {
        let name = match form {
            ResultForm::MintermMaxterm => "minterm",
            ResultForm::TruthTable => "truth",
            ResultForm::VeitchKarnaugh => "veitch",
            ResultForm::QuineMcCluskey => "quine",
            ResultForm::Schematic => "schematic",
        };
        self.events.push(format!("show:{name}"));
    }
}

#[derive(Default)]
struct Help {
    candidate: PathBuf,
    opened: Option<(u32, PathBuf)>,
}

impl LogicDesignHelp for Help {
    fn resolve_localized_file(&mut self, candidate: &Path) -> PathBuf {
        self.candidate = candidate.to_owned();
        PathBuf::from("localized.chm")
    }
    fn open_context(&mut self, context: u32, help_file: &Path) {
        self.opened = Some((context, help_file.to_owned()));
    }
}
