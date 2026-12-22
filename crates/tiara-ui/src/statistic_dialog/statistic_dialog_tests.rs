use super::*;

#[derive(Debug, Clone)]
struct Record {
    name: &'static str,
    eligible: bool,
    special: bool,
    base: f64,
}

impl StatisticOutputRecord for Record {
    fn statistic_name(&self) -> &str {
        self.name
    }

    fn is_eligible(&self) -> bool {
        self.eligible
    }

    fn has_special_state(&self) -> bool {
        self.special
    }

    fn statistic_value(&self, option: StatisticOption, cut_input: f64) -> f64 {
        self.base
            + match option {
                StatisticOption::XMaximum => 10.0,
                StatisticOption::YMaximum => 20.0,
                StatisticOption::Cut => cut_input,
                StatisticOption::XMinimum => -10.0,
                StatisticOption::YMinimum => -20.0,
            }
    }
}

#[derive(Debug, Default)]
struct Publisher {
    series: Vec<Option<AnalysisSeries>>,
}

#[derive(Default)]
struct ModalHost {
    selections: Vec<Vec<StatisticCurveHandle>>,
    result: ModalState,
}

impl StatisticModalHost for ModalHost {
    fn show_statistic_dialog(&mut self, selected_curves: &[StatisticCurveHandle]) -> ModalState {
        self.selections.push(selected_curves.to_vec());
        self.result
    }
}

#[derive(Default)]
struct Catalog {
    requests: Vec<u32>,
}

#[derive(Default)]
struct ErrorPresenter {
    messages: Vec<String>,
}

impl StatisticErrorPresenter for ErrorPresenter {
    fn show_validation_error(&mut self, message: &str) {
        self.messages.push(message.to_owned());
    }
}

impl StatisticTextCatalog for Catalog {
    fn text(&mut self, resource_id: u32) -> String {
        self.requests.push(resource_id);
        format!("resource-{resource_id:x}")
    }
}

impl StatisticResultPublisher for Publisher {
    fn publish_statistic_series(&mut self, series: Option<AnalysisSeries>) -> bool {
        let published = series.is_some();
        self.series.push(series);
        published
    }
}

fn assert_near(actual: f64, expected: f64) {
    assert!((actual - expected).abs() < 1.0e-12);
}

fn records() -> Vec<Record> {
    vec![
        Record {
            name: "VOUT",
            eligible: true,
            special: true,
            base: 100.0,
        },
        Record {
            name: "VOUT",
            eligible: true,
            special: false,
            base: 1.0,
        },
        Record {
            name: "VOUT",
            eligible: true,
            special: false,
            base: 3.0,
        },
        Record {
            name: "OTHER",
            eligible: true,
            special: false,
            base: 99.0,
        },
        Record {
            name: "VOUT",
            eligible: false,
            special: false,
            base: 99.0,
        },
    ]
}

#[test]
fn modal_launcher_passes_the_selected_curves_and_ignores_the_result() {
    let selected = [StatisticCurveHandle(17), StatisticCurveHandle(23)];
    let mut host = ModalHost {
        result: ModalState::Accepted,
        ..ModalHost::default()
    };

    show_statistic_dialog_modally(&selected, &mut host);

    assert_eq!(host.selections, [selected]);
}

#[test]
fn create_collects_unique_outputs_and_loads_range_labels() {
    let mut window = Window::default();
    let mut catalog = Catalog::default();

    window.on_create(
        &records(),
        DisplayMode::Range,
        "Tolerance run",
        &mut catalog,
    );

    assert_eq!(window.output_choices(), ["VOUT", "OTHER"]);
    assert_eq!(catalog.requests, [0x305, 0x306, 0x307, 0x308, 0x309, 0x30a]);
    assert_eq!(window.grid_labels().len(), 6);
    assert_eq!(window.source_context_label(), "Tolerance run");
    assert_eq!(window.help_context(), HELP_CONTEXT);
}

#[test]
fn distribution_create_loads_its_three_labels() {
    let mut window = Window::default();
    let mut catalog = Catalog::default();

    window.on_create(&records(), DisplayMode::Distribution, "", &mut catalog);

    assert_eq!(catalog.requests, [0x301, 0x302, 0x300]);
    assert_eq!(window.grid_labels().len(), 3);
}

#[test]
fn destroy_releases_a_populated_owned_sample_buffer() {
    let mut window = Window::default();
    window.set_selected_output("VOUT");
    assert_eq!(
        window.calculate(&records(), DisplayMode::Distribution),
        CalculationOutcome::Calculated
    );

    window.on_destroy();
}

#[test]
fn show_collapses_results_and_selects_the_initial_inputs() {
    let mut window = Window::default();
    let mut catalog = Catalog::default();
    window.on_create(&records(), DisplayMode::Range, "", &mut catalog);
    window.set_selected_output("OTHER");
    window.set_cut_input(12.5);
    window.select_option(StatisticOption::Cut);
    assert_eq!(
        window.calculate(&records(), DisplayMode::Range),
        CalculationOutcome::Calculated
    );

    window.on_show();

    assert_eq!(window.result_panel(), Visibility::Hidden);
    assert_eq!(window.form_height(), DEFAULT_COLLAPSED_HEIGHT);
    assert_eq!(window.selected_output(), "VOUT");
    assert_eq!(window.option(), StatisticOption::XMaximum);
    assert!(window.cut_input().abs() < f64::EPSILON);
    assert_eq!(window.cut_availability(), Availability::Disabled);
    assert_eq!(window.draw_availability(), Availability::Disabled);
}

#[test]
fn mean_and_population_deviation_use_the_selected_half_open_range() {
    let samples = [100.0, 2.0, 4.0, 6.0];
    let mean = arithmetic_mean(&samples, 1..4);
    let deviation = population_standard_deviation(&samples, 1..4, mean);

    assert_near(mean, 4.0);
    assert_near(deviation, (8.0_f64 / 3.0).sqrt());
}

#[test]
fn sample_collection_reserves_zero_for_a_special_record() {
    let records = records();
    let mut samples = prepare_sample_buffer(&records, "VOUT");

    extract_sample_values(&records, "VOUT", StatisticOption::Cut, 5.0, &mut samples);

    assert_eq!(samples.match_count(), 3);
    assert_eq!(samples.selected_start(), 1);
    assert_near(samples.values()[0], 105.0);
    assert_near(samples.values()[1], 6.0);
    assert_near(samples.values()[2], 8.0);
}

#[test]
fn extrema_include_the_selected_range_and_return_array_element_zero() {
    let extrema = find_extrema(&[90.0, 7.0, 2.0, 11.0], 1..4);

    assert_eq!(
        extrema,
        Some(Extrema {
            minimum: 2.0,
            maximum: 11.0,
            first_value: 90.0,
        })
    );
}

#[test]
fn histogram_clamps_maximum_to_last_bar_and_adds_final_zero_point() {
    let series = build_histogram_series(&[0.0, 1.0, 2.0, 3.0], 0..4, 0.0, 3.0, 3);
    let points = &series.as_ref().unwrap_or_else(|| unreachable!()).points;

    assert_eq!(points.len(), 4);
    assert_near(points[0].independent, 0.0);
    assert_near(points[0].dependent, 1.0);
    assert_near(points[1].dependent, 1.0);
    assert_near(points[2].dependent, 2.0);
    assert_near(points[3].independent, 3.0);
    assert_near(points[3].dependent, 0.0);
}

#[test]
fn option_change_enables_only_cut_and_invalidates_visible_results() {
    let mut window = Window {
        result_panel: Visibility::Visible,
        result_state: ResultState::Active,
        draw_availability: Availability::Enabled,
        form_height: 280,
        ..Window::default()
    };

    window.update(Message::OptionSelected(StatisticOption::Cut));

    assert_eq!(window.cut_availability(), Availability::Enabled);
    assert_eq!(window.result_panel(), Visibility::Hidden);
    assert_eq!(window.draw_availability(), Availability::Disabled);
    assert_eq!(window.form_height(), 168);
}

#[test]
fn output_or_cut_input_change_invalidates_visible_results() {
    let mut window = Window {
        result_panel: Visibility::Visible,
        result_state: ResultState::Active,
        draw_availability: Availability::Enabled,
        form_height: 280,
        ..Window::default()
    };

    window.update(Message::InputChanged);

    assert_eq!(window.result_panel(), Visibility::Hidden);
    assert_eq!(window.draw_availability(), Availability::Disabled);
    assert_eq!(window.form_height(), DEFAULT_COLLAPSED_HEIGHT);
}

#[test]
fn cut_error_is_presented_once_and_suppresses_one_calculation() {
    let mut window = Window::default();
    let mut presenter = ErrorPresenter::default();

    assert!(window.report_cut_error("Invalid cut value", &mut presenter));
    assert!(!window.report_cut_error("Second error", &mut presenter));
    assert_eq!(presenter.messages, ["Invalid cut value"]);
    assert_eq!(
        window.calculate(&records(), DisplayMode::Distribution),
        CalculationOutcome::Suppressed
    );
    assert_eq!(window.guard, CalculationGuard::Clear);
}

#[test]
fn calculation_guard_suppresses_once_without_showing_results() {
    let mut window = Window::default();
    window.set_selected_output("VOUT");
    window.set_guard(CalculationGuard::SuppressOnce);

    let outcome = window.calculate(&records(), DisplayMode::Distribution);

    assert_eq!(outcome, CalculationOutcome::Suppressed);
    assert_eq!(window.result_panel(), Visibility::Hidden);
    assert_eq!(window.guard, CalculationGuard::Clear);
}

#[test]
fn no_matches_show_the_panel_without_calculating_or_enabling_draw() {
    let mut window = Window::default();
    window.set_selected_output("MISSING");

    let outcome = window.calculate(&records(), DisplayMode::Distribution);

    assert_eq!(outcome, CalculationOutcome::NoMatchingSamples);
    assert_eq!(window.result_panel(), Visibility::Visible);
    assert_eq!(window.form_height(), 280);
    assert_eq!(window.summary(), None);
    assert_eq!(window.draw_availability(), Availability::Disabled);
}

#[test]
fn distribution_and_range_modes_preserve_special_value_semantics() {
    let mut window = Window::default();
    window.set_selected_output("VOUT");
    window.set_cut_input(5.0);
    window.select_option(StatisticOption::Cut);

    assert_eq!(
        window.calculate(&records(), DisplayMode::Distribution),
        CalculationOutcome::Calculated
    );
    let Some(StatisticSummary::Distribution(distribution)) = window.summary() else {
        unreachable!();
    };
    assert_near(distribution.mean, 7.0);
    assert_near(distribution.population_deviation.unwrap_or(f64::NAN), 1.0);
    assert_near(distribution.special_value.unwrap_or(f64::NAN), 105.0);

    assert_eq!(
        window.calculate(&records(), DisplayMode::Range),
        CalculationOutcome::Calculated
    );
    let Some(StatisticSummary::Range(range)) = window.summary() else {
        unreachable!();
    };
    assert_near(range.minimum, 6.0);
    assert_near(range.maximum, 8.0);
    assert_near(range.range, 2.0);
    assert_eq!(window.draw_availability(), Availability::Enabled);
}

#[test]
fn draw_publishes_typed_series_and_always_accepts_the_dialog() {
    let mut window = Window::default();
    window.set_selected_output("VOUT");
    window.calculate(&records(), DisplayMode::Distribution);
    let mut publisher = Publisher::default();

    let publish_succeeded = window.draw_histogram(2, &mut publisher);

    assert!(publish_succeeded);
    assert_eq!(window.modal_state(), ModalState::Accepted);
    let Some(series) = publisher.series[0].as_ref() else {
        unreachable!();
    };
    assert_eq!(series.axes, AxisLabels::new("Values", "Samples"));
    assert_eq!(series.points.len(), 3);

    let mut uninitialized_dialog = Window::default();
    let publish_succeeded = uninitialized_dialog.draw_histogram(0, &mut publisher);
    assert!(!publish_succeeded);
    assert_eq!(uninitialized_dialog.modal_state(), ModalState::Accepted);
    assert_eq!(publisher.series.last(), Some(&None));
}
