use super::*;

#[derive(Debug, Default)]
struct Solver {
    value: f64,
    calls: usize,
}

impl FirstParameterSolver for Solver {
    fn solve_first_parameter(
        &mut self,
        _cached_parameters: [f64; 4],
        _electrical_length_degrees: f64,
    ) -> Result<f64, String> {
        self.calls += 1;
        Ok(self.value)
    }
}

#[derive(Default)]
struct Initializer {
    first_result: f64,
    other_result: f64,
    fail: bool,
    calls: Vec<(&'static str, [f64; 4], f64)>,
}

impl RfDialogInitializer for Initializer {
    fn first_parameter_electrical_length(
        &mut self,
        cached_parameters: [f64; 4],
    ) -> Result<f64, String> {
        self.calls.push(("first", cached_parameters, 0.0));
        if self.fail {
            Err("initial calculation failed".to_owned())
        } else {
            Ok(self.first_result)
        }
    }

    fn other_parameter_electrical_length(
        &mut self,
        cached_parameters: [f64; 4],
        reference_frequency_hz: f64,
    ) -> Result<f64, String> {
        self.calls
            .push(("other", cached_parameters, reference_frequency_hz));
        if self.fail {
            Err("initial calculation failed".to_owned())
        } else {
            Ok(self.other_result)
        }
    }
}

fn window(editor_index: usize) -> Window {
    Window::new(
        RfEditorState {
            parameter_values: vec![10.0, 20.0],
            effective_relative_permittivity: 4.0,
            reference_frequency_hz: 5.0,
            ..RfEditorState::default()
        },
        editor_index,
        1_000_000.0,
        180.0,
    )
}

#[test]
fn invalid_degree_range_blocks_close_and_preserves_all_writes() {
    let mut window = window(1);
    let original = window.state.clone();
    window.electrical_length_text = "361".to_owned();
    let mut solver = Solver::default();

    assert_eq!(
        window.accept_with(&mut solver),
        AcceptOutcome::Blocked(RfEditorError::Calculation(
            RfCalculationError::ElectricalLengthOutOfRange
        ))
    );
    assert_eq!(window.state, original);
    assert!(!window.close_query());
    assert!(window.close_query());
}

#[test]
fn index_zero_commits_solver_result_and_shared_frequency() {
    let mut window = window(0);
    let mut solver = Solver {
        value: 42.0,
        calls: 0,
    };

    let AcceptOutcome::Saved(commit) = window.accept_with(&mut solver) else {
        panic!("successful commit expected");
    };

    assert_eq!(solver.calls, 1);
    assert!((commit.value - 42.0).abs() < f64::EPSILON);
    assert!((window.state.parameter_values[0] - 42.0).abs() < f64::EPSILON);
    assert!((window.state.reference_frequency_hz - 1_000_000.0).abs() < f64::EPSILON);
    assert!(window.close_query());
}

#[test]
fn nonzero_index_commits_analytic_derived_value_without_solver() {
    let mut window = window(1);
    let mut solver = Solver::default();

    let AcceptOutcome::Saved(commit) = window.accept_with(&mut solver) else {
        panic!("successful commit expected");
    };

    assert_eq!(solver.calls, 0);
    assert!((commit.value - 75.0).abs() < f64::EPSILON);
    assert!((window.state.parameter_values[1] - 75.0).abs() < f64::EPSILON);
}

#[test]
fn invalid_edit_text_blocks_without_reaching_calculator() {
    let mut window = window(1);
    window.frequency_text = "not a number".to_owned();
    let original = window.state.clone();
    let mut solver = Solver::default();

    assert_eq!(
        window.accept_with(&mut solver),
        AcceptOutcome::Blocked(RfEditorError::InvalidFrequencyText)
    );
    assert_eq!(window.state, original);
    assert_eq!(solver.calls, 0);
}

#[test]
fn iced_message_stages_acceptance_for_external_solver_adapter() {
    let mut window = window(1);

    window.update(Message::AcceptRequested);

    assert!(window.accept_requested());
}

#[test]
fn form_create_caches_parameters_and_uses_the_index_zero_calculation() {
    let mut window = window(0);
    let mut initializer = Initializer {
        first_result: 45.0,
        ..Initializer::default()
    };

    window
        .form_create([1.0, 2.0, 3.0, 4.0], 10_000.0, &mut initializer)
        .expect("initial calculation should succeed");

    assert!(
        window
            .state
            .cached_parameters
            .iter()
            .zip([1.0, 2.0, 3.0, 4.0])
            .all(|(actual, expected)| (*actual - expected).abs() < f64::EPSILON)
    );
    assert!(!window.frequency_edit_enabled());
    assert_eq!(window.frequency_text, "10000");
    assert_eq!(window.electrical_length_text, "45");
    assert_eq!(initializer.calls, [("first", [1.0, 2.0, 3.0, 4.0], 0.0)]);
}

#[test]
fn form_create_uses_frequency_for_other_parameter_indices() {
    let mut window = window(2);
    let mut initializer = Initializer {
        other_result: 90.0,
        ..Initializer::default()
    };

    window
        .form_create([4.0, 3.0, 2.0, 1.0], 20_000.0, &mut initializer)
        .expect("initial calculation should succeed");

    assert!(window.frequency_edit_enabled());
    assert_eq!(window.electrical_length_text, "90");
    assert_eq!(
        initializer.calls,
        [("other", [4.0, 3.0, 2.0, 1.0], 20_000.0)]
    );
}

#[test]
fn float_edit_errors_keep_only_the_first_message_and_veto_once() {
    let mut window = window(1);

    window.report_float_edit_error("frequency error");
    window.report_float_edit_error("length error");

    assert_eq!(
        window.error(),
        Some(&RfEditorError::Edit("frequency error".to_owned()))
    );
    assert!(!window.close_query());
    assert!(window.close_query());
}

#[test]
fn failed_initial_calculation_keeps_the_earlier_form_assignments() {
    let mut window = window(0);
    let old_electrical_length = window.electrical_length_text.clone();
    let mut initializer = Initializer {
        fail: true,
        ..Initializer::default()
    };

    let result = window.form_create([9.0, 8.0, 7.0, 6.0], 30_000.0, &mut initializer);

    assert_eq!(
        result,
        Err(RfEditorError::Initialization(
            "initial calculation failed".to_owned()
        ))
    );
    assert_eq!(window.frequency_text, "30000");
    assert!(!window.frequency_edit_enabled());
    assert_eq!(window.electrical_length_text, old_electrical_length);
}
