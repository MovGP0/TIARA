use super::{
    AnalysisPoint, AnalysisResultKind, AnalysisResultManager, AnalysisSeries,
    ApplicationAnalysisState, AxisLabels, DiagramInsertionAdapter, PlotDestination,
    ResultViewRequest, TargetSettingResultMode,
};

fn series(name: &str) -> AnalysisSeries {
    AnalysisSeries::new(
        name,
        AxisLabels::new("input", "output"),
        [AnalysisPoint::new(1.0, 2.0)],
    )
}

#[test]
fn interactive_plot_updates_preserve_history_and_do_not_add_view_requests() {
    let mut manager = AnalysisResultManager::default();
    manager.publish_matching_plots(&[series("earlier")], 0);
    manager.publish_matching_plots(&[series("live")], 0);
    let generation = manager.refresh_generation();
    for _ in 0..100 {
        assert!(manager.replace_plot(1, &[series("updated")]));
    }
    assert_eq!(manager.results().len(), 2);
    assert_eq!(manager.results()[0].series[0].name, "earlier");
    assert_eq!(manager.active_result().unwrap().series[0].name, "updated");
    assert!(manager.refresh_generation() > generation);
    assert!(manager.view_requests().is_empty());
    assert!(!manager.replace_plot(99, &[series("missing")]));
    assert!(!manager.replace_plot(1, &[]));
}

#[test]
fn matching_plot_publication_filters_type_and_secondary_state() {
    let entries = [
        series("standard").with_routing(4, 0, PlotDestination::Standard),
        series("xy").with_routing(4, 0, PlotDestination::Xy),
        series("other type").with_routing(5, 0, PlotDestination::Standard),
        series("secondary").with_routing(4, 1, PlotDestination::Standard),
    ];
    let mut manager = AnalysisResultManager::default();

    let publication = manager.publish_matching_plots(&entries, 4);

    assert_eq!(publication.standard_series, 1);
    assert_eq!(publication.xy_series, 1);
    assert_eq!(manager.results().len(), 2);
    assert_eq!(manager.view_requests(), [ResultViewRequest::XyPlot]);
    assert_eq!(manager.refresh_generation(), 1);
}

#[test]
fn matching_plot_publication_does_not_request_empty_xy_view() {
    let entries = [series("standard").with_routing(2, 0, PlotDestination::Standard)];
    let mut manager = AnalysisResultManager::default();

    manager.publish_matching_plots(&entries, 2);

    assert!(manager.view_requests().is_empty());
}

#[test]
fn active_plot_entries_refresh_the_manager_even_without_a_match() {
    let entries = [series("different type").with_routing(3, 0, PlotDestination::Standard)];
    let mut manager = AnalysisResultManager::default();

    let publication = manager.publish_matching_plots(&entries, 2);

    assert_eq!(publication.standard_series, 0);
    assert_eq!(publication.xy_series, 0);
    assert!(manager.results().is_empty());
    assert_eq!(manager.refresh_generation(), 1);
}

#[test]
fn transient_null_input_is_a_noop_and_titles_are_unique() {
    let mut manager = AnalysisResultManager::default();
    assert!(!manager.publish_transient(None));
    assert!(manager.publish_transient(Some(series("first"))));
    assert!(manager.publish_transient(Some(series("second"))));

    assert_eq!(manager.results()[0].title, "Transient 1");
    assert_eq!(manager.results()[1].title, "Transient 2");
    assert_eq!(manager.results()[0].series[0].name, "Analysis Result 1");
}

#[test]
fn dc_transfer_restores_state_after_success_and_error() {
    let mut manager = AnalysisResultManager::default();
    manager.set_analysis_state(ApplicationAnalysisState::Other(7));

    let success = manager.publish_dc_transfer(Some(&3_u8), |_| Ok::<_, &str>(series("dc")));
    assert_eq!(success, Ok(true));
    assert_eq!(manager.analysis_state(), ApplicationAnalysisState::Other(7));
    assert_eq!(manager.results()[0].kind, AnalysisResultKind::DcTransfer);

    let failure = manager.publish_dc_transfer(Some(&3_u8), |_| Err::<AnalysisSeries, _>("bad"));
    assert_eq!(failure, Err("bad"));
    assert_eq!(manager.analysis_state(), ApplicationAnalysisState::Other(7));
    assert_eq!(manager.results().len(), 1);
}

#[test]
fn dc_transfer_null_input_does_not_run_calculation() {
    let mut manager = AnalysisResultManager::default();
    let result = manager.publish_dc_transfer(None::<&u8>, |_| {
        panic!("calculation must not run");
        #[allow(unreachable_code)]
        Ok::<_, ()>(series("unused"))
    });

    assert_eq!(result, Ok(false));
}

#[test]
fn statistic_sets_recovered_axis_labels() {
    let mut manager = AnalysisResultManager::default();
    assert!(manager.publish_statistic(Some(series("histogram"))));

    let result = manager.active_result().expect("published statistic");
    assert_eq!(result.title, "STATISTIC 1");
    assert_eq!(result.series[0].axes, AxisLabels::new("Values", "Samples"));
}

#[test]
fn target_setting_selects_mode_labels_and_unique_titles() {
    let mut manager = AnalysisResultManager::default();
    manager.publish_target_setting(Some(series("dc")), TargetSettingResultMode::Cartesian);
    manager.publish_target_setting(
        Some(series("ac")),
        TargetSettingResultMode::FrequencyMagnitude,
    );

    assert_eq!(manager.results()[0].title, "Target setting result 1");
    assert_eq!(
        manager.results()[0].series[0].axes,
        AxisLabels::new("X", "Y")
    );
    assert_eq!(manager.results()[1].title, "Target setting result 2");
    assert_eq!(
        manager.results()[1].series[0].axes,
        AxisLabels::new("Frequency", "Magnitude")
    );
}

#[test]
fn mixed_transient_marks_all_records_when_secondary_exists() {
    let mut manager = AnalysisResultManager::default();
    assert!(manager.publish_mixed_transient(Some(series("primary")), Some(series("secondary"))));

    let result = manager.active_result().expect("published mixed result");
    assert_eq!(result.title, "Mixed Transient 1");
    assert!(result.comparison_enabled);
    assert_eq!(result.series.len(), 2);
    assert!(
        result
            .series
            .iter()
            .all(|item| item.presentation_code == Some(8))
    );
    assert!(!manager.publish_mixed_transient(None, None));
}

#[derive(Debug, Default)]
struct DiagramAdapter {
    stored_accepts: bool,
    coordinate_accepts: bool,
    stored_calls: usize,
    coordinate_calls: usize,
}

impl DiagramInsertionAdapter for DiagramAdapter {
    fn add_to_stored_diagram(&mut self, _target_id: u64, _curve_ids: &[u64]) -> bool {
        self.stored_calls += 1;
        self.stored_accepts
    }

    fn add_to_coordinate_system(&mut self, _target_id: u64, _curve_ids: &[u64]) -> bool {
        self.coordinate_calls += 1;
        self.coordinate_accepts
    }
}

#[test]
fn diagram_insertion_prefers_stored_path_then_uses_direct_fallback() {
    assert!(!AnalysisResultManager::add_curves_to_diagram(
        None,
        5,
        &[1, 2]
    ));

    let mut stored = DiagramAdapter {
        stored_accepts: true,
        ..DiagramAdapter::default()
    };
    assert!(AnalysisResultManager::add_curves_to_diagram(
        Some(&mut stored),
        5,
        &[1, 2]
    ));
    assert_eq!(stored.stored_calls, 1);
    assert_eq!(stored.coordinate_calls, 0);

    let mut fallback = DiagramAdapter {
        coordinate_accepts: false,
        ..DiagramAdapter::default()
    };
    assert!(!AnalysisResultManager::add_curves_to_diagram(
        Some(&mut fallback),
        5,
        &[1, 2]
    ));
    assert_eq!(fallback.stored_calls, 1);
    assert_eq!(fallback.coordinate_calls, 1);
}
