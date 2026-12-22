use super::{
    CalculateError, CalculateOutcome, CloseAction, CloseQueryOutcome,
    HarmonicBalanceCalculationHost, HarmonicBalanceOptionsHost, HarmonicBalancePresentationHost,
    ModalResult, RememberedSettings, ResultFormat, ResultLabels, Window, WindowConstraints,
};
use crate::harmonic_balance_options::{
    Message as OptionsMessage, ModalResult as OptionsModalResult, Window as OptionsWindow,
};
use tiara_core::harmonic_balance_output::{
    ComplexValue, FrequencyRecord, HarmonicBalanceAnalysis, HarmonicBalanceDiagramHost,
    HarmonicBalanceMeter, HarmonicBalanceOutput, HarmonicBalancePlotData,
    HarmonicBalanceRunArtifacts, HarmonicBalanceRunError, HarmonicBalanceRunPlan,
    HarmonicBalanceRuntime,
};

#[derive(Default)]
struct Host(Vec<ResultFormat>);

#[derive(Default)]
struct CalculationHost {
    formats: Vec<ResultFormat>,
    progress_captions: Vec<String>,
    progress_hidden: usize,
    main_window_refreshes: usize,
    expanded_widths: Vec<u32>,
}

#[derive(Default)]
struct Runtime {
    artifacts: Option<HarmonicBalanceRunArtifacts>,
    error: Option<String>,
}

#[derive(Default)]
struct DiagramHost(Option<HarmonicBalancePlotData>);

struct OptionsHost {
    replacement: Option<String>,
    result: OptionsModalResult,
    loaded_text: Option<String>,
}

impl HarmonicBalancePresentationHost for Host {
    fn rebuild_result_grid_and_clipboard(&mut self, format: ResultFormat) {
        self.0.push(format);
    }
}

impl HarmonicBalancePresentationHost for CalculationHost {
    fn rebuild_result_grid_and_clipboard(&mut self, format: ResultFormat) {
        self.formats.push(format);
    }
}

impl HarmonicBalanceCalculationHost for CalculationHost {
    fn show_progress(&mut self, caption: &str) {
        self.progress_captions.push(caption.to_owned());
    }

    fn hide_progress(&mut self) {
        self.progress_hidden += 1;
    }

    fn refresh_main_window(&mut self) {
        self.main_window_refreshes += 1;
    }

    fn expand_and_recenter_results(&mut self, result_panel_width: u32) {
        self.expanded_widths.push(result_panel_width);
    }
}

impl HarmonicBalanceRuntime for Runtime {
    fn derive_initialization_mode(&mut self) -> i32 {
        1
    }

    fn run(
        &mut self,
        _plan: &HarmonicBalanceRunPlan,
    ) -> Result<HarmonicBalanceRunArtifacts, String> {
        if let Some(error) = self.error.take() {
            return Err(error);
        }
        Ok(self.artifacts.take().expect("test run artifacts"))
    }
}

impl HarmonicBalanceDiagramHost for DiagramHost {
    fn replace_current_and_show(&mut self, data: HarmonicBalancePlotData) {
        self.0 = Some(data);
    }
}

impl HarmonicBalanceOptionsHost for OptionsHost {
    fn show_modal(&mut self, dialog: &mut OptionsWindow) -> OptionsModalResult {
        self.loaded_text = Some(dialog.text());
        if let Some(replacement) = self.replacement.take() {
            dialog.load_text(&replacement);
        }
        match self.result {
            OptionsModalResult::Ok => dialog.update(OptionsMessage::Accept),
            OptionsModalResult::Cancel => dialog.update(OptionsMessage::Cancel),
            OptionsModalResult::None => {}
        }
        dialog.modal_result()
    }
}

fn meter() -> HarmonicBalanceMeter {
    HarmonicBalanceMeter {
        name: "V(out)".to_owned(),
        positive_node: "out".to_owned(),
        negative_node: None,
    }
}

fn shown_window() -> Window {
    let mut window = Window::default();
    window.on_create(581, 371);
    window.on_show(
        &RememberedSettings {
            base_frequency_text: "50, 100".to_owned(),
            number_of_harmonics_text: "16, 8".to_owned(),
            format: ResultFormat::AmplitudePhase,
            selected_output: Some("V(out)".to_owned()),
        },
        &["V(out)".to_owned()],
        193,
    );
    window
}

#[test]
fn format_change_rebuilds_existing_results_without_analysis_request() {
    let mut window = Window::default();
    let mut host = Host::default();

    window.format_changed(ResultFormat::AmplitudeAAmplitudeB, &mut host);

    assert_eq!(window.format(), ResultFormat::AmplitudeAAmplitudeB);
    assert_eq!(host.0, [ResultFormat::AmplitudeAAmplitudeB]);
}

#[test]
fn close_requests_dialog_release() {
    assert_eq!(Window::default().close_action(), CloseAction::Free);
}

#[test]
fn close_veto_applies_to_one_query_only() {
    let mut window = Window::default();
    window.request_close_veto();

    assert_eq!(window.query_close(), CloseQueryOutcome::Vetoed);
    assert_eq!(window.query_close(), CloseQueryOutcome::Allowed);
}

#[test]
fn create_initializes_recovered_dialog_state_and_layout() {
    let mut window = Window::default();
    window.request_close_veto();

    window.on_create(581, 371);

    assert_eq!(window.number_of_harmonics_text(), "16");
    assert_eq!(window.analysis_options(), (false, 1));
    assert!(!window.creation_flag());
    assert!(!window.analysis_attached());
    assert_eq!(window.result_panel_width(), 371);
    assert_eq!(window.result_column_widths(), [116, 105, 105]);
    assert_eq!(
        window.constraints(),
        WindowConstraints {
            min_height: 581,
            max_height: 581,
        }
    );
    assert_eq!(window.help_context(), 0x4B5);
    assert_eq!(window.query_close(), CloseQueryOutcome::Allowed);
}

#[test]
fn destroy_releases_both_parsed_analysis_input_arrays() {
    let mut window = Window::default();
    window.replace_analysis_inputs(vec![50.0, 100.0], vec![16, 8]);

    window.on_destroy();

    assert!(window.base_frequencies().is_empty());
    assert!(window.harmonic_counts().is_empty());
}

#[test]
fn show_restores_saved_inputs_and_matching_output() {
    let mut window = Window::default();
    let settings = RememberedSettings {
        base_frequency_text: "50, 100".to_owned(),
        number_of_harmonics_text: "16, 8".to_owned(),
        format: ResultFormat::AmplitudeAAmplitudeB,
        selected_output: Some("V(out)".to_owned()),
    };
    let outputs = vec!["V(in)".to_owned(), "V(out)".to_owned()];

    window.on_show(&settings, &outputs, 193);

    assert_eq!(window.base_frequency_text(), "50, 100");
    assert_eq!(window.number_of_harmonics_text(), "16, 8");
    assert_eq!(window.format(), ResultFormat::AmplitudeAAmplitudeB);
    assert_eq!(window.output_items(), outputs);
    assert_eq!(window.selected_output_index(), Some(1));
    assert!(window.calculate_enabled());
    assert_eq!(window.client_height(), 193);
}

#[test]
fn show_selects_first_output_when_saved_output_is_missing() {
    let mut window = Window::default();
    let settings = RememberedSettings {
        base_frequency_text: String::new(),
        number_of_harmonics_text: String::new(),
        format: ResultFormat::default(),
        selected_output: Some("missing".to_owned()),
    };
    window.on_show(&settings, &["V(first)".to_owned()], 193);

    assert_eq!(window.selected_output_index(), Some(0));
    assert!(window.calculate_enabled());
}

#[test]
fn show_disables_calculate_when_no_output_exists() {
    let mut window = Window::default();
    let settings = RememberedSettings {
        base_frequency_text: String::new(),
        number_of_harmonics_text: String::new(),
        format: ResultFormat::default(),
        selected_output: None,
    };
    window.on_show(&settings, &[], 193);

    assert_eq!(window.selected_output_index(), None);
    assert!(!window.calculate_enabled());
}

#[test]
fn calculate_runs_expands_publishes_and_commits_settings() {
    let mut window = shown_window();
    let mut analysis = HarmonicBalanceAnalysis::default();
    let mut runtime = Runtime {
        artifacts: Some(HarmonicBalanceRunArtifacts {
            cancelled: false,
            result: Some("frequency out.real out.imag\n50 1 2".to_owned()),
            simulator_log: None,
        }),
        error: None,
    };
    let mut host = CalculationHost::default();

    let outcome = window
        .calculate(&mut analysis, &[meter()], &mut runtime, &mut host)
        .expect("clean analysis result");

    assert_eq!(outcome, CalculateOutcome::Completed);
    assert_eq!(window.base_frequencies(), [50.0, 100.0]);
    assert_eq!(window.harmonic_counts(), [16, 8]);
    assert_eq!(window.result_row_count(), 20);
    assert!(window.draw_enabled());
    assert_eq!(host.expanded_widths, [371]);
    assert_eq!(host.formats, [ResultFormat::AmplitudePhase]);
    assert_eq!(host.progress_hidden, 1);
    assert_eq!(host.main_window_refreshes, 1);
    assert_eq!(
        window.accepted_settings(),
        Some(&RememberedSettings {
            base_frequency_text: "50, 100".to_owned(),
            number_of_harmonics_text: "16, 8".to_owned(),
            format: ResultFormat::AmplitudePhase,
            selected_output: Some("V(out)".to_owned()),
        })
    );
}

#[test]
fn calculate_rejects_mismatched_lists_before_starting_progress() {
    let mut window = shown_window();
    window.number_of_harmonics_text = "16".to_owned();
    let mut analysis = HarmonicBalanceAnalysis::default();
    let mut runtime = Runtime::default();
    let mut host = CalculationHost::default();

    let error = window
        .calculate(&mut analysis, &[meter()], &mut runtime, &mut host)
        .expect_err("mismatched list lengths");

    assert_eq!(error, CalculateError::HarmonicCountMismatch);
    assert_eq!(window.base_frequencies(), [50.0, 100.0]);
    assert_eq!(window.harmonic_counts(), [0]);
    assert!(host.progress_captions.is_empty());
    assert!(window.accepted_settings().is_none());
}

#[test]
fn calculate_rejects_each_invalid_input_contract() {
    assert_eq!(
        validation_error("bad", "16"),
        CalculateError::InvalidBaseFrequency("bad".to_owned())
    );
    assert_eq!(
        validation_error("0", "16"),
        CalculateError::FrequencyNotPositive
    );
    assert_eq!(
        validation_error("50", "bad"),
        CalculateError::InvalidHarmonicCount("bad".to_owned())
    );
    assert_eq!(
        validation_error("50", "0"),
        CalculateError::HarmonicCountNotPositive
    );
    assert_eq!(
        validation_error("50", "65"),
        CalculateError::HarmonicCountAboveLimit
    );
}

#[test]
fn calculate_errors_have_stable_text() {
    assert_eq!(
        CalculateError::InvalidBaseFrequency("bad".to_owned()).to_string(),
        "Invalid base frequency: bad"
    );
    assert_eq!(
        CalculateError::FrequencyNotPositive.to_string(),
        "Frequency must be a positive number!"
    );
    assert_eq!(
        CalculateError::HarmonicCountMismatch.to_string(),
        "The Number of harmonics must be specified for each Base frequency, separated by commas (e.g., 3, 1, 1)!"
    );
    assert_eq!(
        CalculateError::InvalidHarmonicCount("bad".to_owned()).to_string(),
        "Number of harmonics must be an integer number!"
    );
    assert_eq!(
        CalculateError::HarmonicCountNotPositive.to_string(),
        "Number of harmonics must be a positive number!"
    );
    assert_eq!(
        CalculateError::HarmonicCountAboveLimit.to_string(),
        "Number of harmonics exceed a limit (64)"
    );
    assert_eq!(
        CalculateError::Run(HarmonicBalanceRunError::Runtime("run error".to_owned())).to_string(),
        "run error"
    );
}

fn validation_error(base_frequency: &str, harmonic_count: &str) -> CalculateError {
    let mut window = shown_window();
    base_frequency.clone_into(&mut window.base_frequency_text);
    harmonic_count.clone_into(&mut window.number_of_harmonics_text);
    let mut analysis = HarmonicBalanceAnalysis::default();
    let mut runtime = Runtime::default();
    let mut host = CalculationHost::default();

    window
        .calculate(&mut analysis, &[meter()], &mut runtime, &mut host)
        .expect_err("invalid input")
}

#[test]
fn stopped_run_cleans_progress_without_publishing_or_committing() {
    let mut window = shown_window();
    let mut analysis = HarmonicBalanceAnalysis::default();
    let mut runtime = Runtime {
        artifacts: Some(HarmonicBalanceRunArtifacts {
            cancelled: true,
            result: None,
            simulator_log: None,
        }),
        error: None,
    };
    let mut host = CalculationHost::default();

    let outcome = window
        .calculate(&mut analysis, &[meter()], &mut runtime, &mut host)
        .expect("stopped analysis");

    assert_eq!(outcome, CalculateOutcome::Stopped);
    assert!(host.formats.is_empty());
    assert!(host.expanded_widths.is_empty());
    assert_eq!(host.progress_hidden, 1);
    assert_eq!(host.main_window_refreshes, 1);
    assert!(window.accepted_settings().is_none());
}

#[test]
fn failed_run_cleanup_drops_context_progress_and_refreshes_main_window() {
    let mut context = Some("run error".to_owned());
    let mut host = CalculationHost::default();

    super::cleanup_failed_run(&mut context, &mut host);

    assert!(context.is_none());
    assert_eq!(host.progress_hidden, 1);
    assert_eq!(host.main_window_refreshes, 1);
    assert!(host.formats.is_empty());
}

#[test]
fn calculate_reports_runtime_errors_after_cleaning_progress() {
    let mut window = shown_window();
    let mut analysis = HarmonicBalanceAnalysis::default();
    let mut runtime = Runtime {
        artifacts: None,
        error: Some("simulator failed".to_owned()),
    };
    let mut host = CalculationHost::default();

    let error = window
        .calculate(&mut analysis, &[meter()], &mut runtime, &mut host)
        .expect_err("runtime error");

    assert_eq!(
        error,
        CalculateError::Run(HarmonicBalanceRunError::Runtime(
            "simulator failed".to_owned()
        ))
    );
    assert_eq!(host.progress_hidden, 1);
    assert_eq!(host.main_window_refreshes, 1);
}

#[test]
fn draw_builds_plot_before_accepting_the_modal_dialog() {
    let mut window = Window::default();
    let analysis = HarmonicBalanceAnalysis {
        base_frequencies: vec![50.0],
        output: HarmonicBalanceOutput {
            records: vec![FrequencyRecord {
                frequency: 50.0,
                values: vec![ComplexValue::new(3.0, 4.0)],
            }],
            complex_value_count: 1,
        },
        ..HarmonicBalanceAnalysis::default()
    };
    let mut host = DiagramHost::default();

    window.draw_result(&analysis, &mut host);

    assert!(host.0.is_some());
    assert_eq!(window.modal_result(), Some(ModalResult::Accepted));
}

#[test]
fn result_table_formats_polar_values_and_skips_negative_frequencies() {
    let analysis = HarmonicBalanceAnalysis {
        output: HarmonicBalanceOutput {
            records: vec![
                FrequencyRecord {
                    frequency: -1.0,
                    values: vec![ComplexValue::new(9.0, 9.0)],
                },
                FrequencyRecord {
                    frequency: 50.0,
                    values: vec![ComplexValue::new(3.0, 4.0)],
                },
            ],
            complex_value_count: 1,
        },
        ..HarmonicBalanceAnalysis::default()
    };

    let table = super::format_result_table(
        &analysis,
        ResultFormat::AmplitudePhase,
        &ResultLabels::default(),
    );

    assert_eq!(table.grid_row_count, 4);
    assert_eq!(table.rows.len(), 1);
    assert_eq!(table.rows[0][0], "50");
    assert_eq!(table.rows[0][1].trim(), "10");
    assert_eq!(table.rows[0][2].trim(), "53.13");
    assert!(table.clipboard_text.starts_with("\r\n\r\n\r\n\r\n"));
    assert!(table.clipboard_text.contains('\t'));
}

#[test]
fn result_table_formats_cartesian_coefficients() {
    let analysis = HarmonicBalanceAnalysis {
        output: HarmonicBalanceOutput {
            records: vec![FrequencyRecord {
                frequency: 100.0,
                values: vec![ComplexValue::new(1.5, -2.5)],
            }],
            complex_value_count: 1,
        },
        ..HarmonicBalanceAnalysis::default()
    };

    let table = super::format_result_table(
        &analysis,
        ResultFormat::AmplitudeAAmplitudeB,
        &ResultLabels::default(),
    );

    assert_eq!(table.rows[0][1].trim(), "3");
    assert_eq!(table.rows[0][2].trim(), "5");
    assert!(table.headers[1].ends_with("Amplitude (A)"));
    assert!(table.headers[2].ends_with("Amplitude (B)"));
}

#[test]
fn options_editor_commits_complete_text_only_after_ok() {
    let mut window = Window::default();
    window.replace_options_text("previous=1");
    let mut host = OptionsHost {
        replacement: Some("TAHB=2\nraw option".to_owned()),
        result: OptionsModalResult::Ok,
        loaded_text: None,
    };

    window.edit_options(&mut host);

    assert_eq!(host.loaded_text.as_deref(), Some("previous=1"));
    assert_eq!(window.options_text(), "TAHB=2\nraw option");
}

#[test]
fn options_editor_keeps_previous_text_after_cancel() {
    let mut window = Window::default();
    window.replace_options_text("previous=1");
    let mut host = OptionsHost {
        replacement: Some("discarded".to_owned()),
        result: OptionsModalResult::Cancel,
        loaded_text: None,
    };

    window.edit_options(&mut host);

    assert_eq!(window.options_text(), "previous=1");
}
