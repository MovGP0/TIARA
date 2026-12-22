use super::{
    AxisCreationCurveHandle, AxisCreationPlotHandle, CreatedAxisHandle, CurveRange,
    DiagramXAxisCreationHost, DiagramYAxisCreationHost, XAxisCurveCandidate, YAxisCurveCandidate,
    YAxisSeed, create_x_axis_from_selected_curves, create_y_axis_from_selected_curves,
};

struct Host {
    supports_twin: bool,
    events: Vec<String>,
    seed: Option<YAxisSeed>,
}

#[derive(Default)]
struct XHost {
    events: Vec<String>,
    range: Option<CurveRange>,
}

impl DiagramYAxisCreationHost for Host {
    fn normalize_y_axis_range(&mut self, range: CurveRange) -> CurveRange {
        self.events
            .push(format!("normalize:{}:{}", range.lower, range.upper));
        range
    }

    fn create_y_axis(
        &mut self,
        plot: AxisCreationPlotHandle,
        seed: YAxisSeed,
    ) -> CreatedAxisHandle {
        self.events.push(format!("create:{}", plot.0));
        self.seed = Some(seed);
        CreatedAxisHandle(99)
    }

    fn plot_supports_twin_axis(&mut self, plot: AxisCreationPlotHandle) -> bool {
        self.events.push(format!("supports-twin:{}", plot.0));
        self.supports_twin
    }

    fn attach_y_axis(
        &mut self,
        plot: AxisCreationPlotHandle,
        current_axis: CreatedAxisHandle,
        new_axis: CreatedAxisHandle,
        as_twin: bool,
    ) {
        self.events.push(format!(
            "attach:{}:{}:{}:{as_twin}",
            plot.0, current_axis.0, new_axis.0
        ));
    }

    fn transfer_curve_y_axis(
        &mut self,
        curve: AxisCreationCurveHandle,
        old_axis: CreatedAxisHandle,
        new_axis: CreatedAxisHandle,
    ) {
        self.events.push(format!(
            "transfer:{}:{}:{}",
            curve.0, old_axis.0, new_axis.0
        ));
    }

    fn recalculate_plot(&mut self, plot: AxisCreationPlotHandle) {
        self.events.push(format!("layout:{}", plot.0));
    }

    fn refresh_plot(&mut self, plot: AxisCreationPlotHandle) {
        self.events.push(format!("refresh:{}", plot.0));
    }

    fn redraw_diagram(&mut self) {
        self.events.push("redraw".to_owned());
    }
}

impl DiagramXAxisCreationHost for XHost {
    fn normalize_x_axis_range(&mut self, range: CurveRange) -> CurveRange {
        self.events
            .push(format!("normalize:{}:{}", range.lower, range.upper));
        range
    }

    fn create_linear_x_axis(
        &mut self,
        plot: AxisCreationPlotHandle,
        range: CurveRange,
    ) -> CreatedAxisHandle {
        self.events.push(format!("create:{}", plot.0));
        self.range = Some(range);
        CreatedAxisHandle(199)
    }

    fn attach_x_axis(&mut self, plot: AxisCreationPlotHandle, new_axis: CreatedAxisHandle) {
        self.events
            .push(format!("attach:{}:{}", plot.0, new_axis.0));
    }

    fn transfer_curve_x_axis(
        &mut self,
        curve: AxisCreationCurveHandle,
        old_axis: CreatedAxisHandle,
        new_axis: CreatedAxisHandle,
    ) {
        self.events.push(format!(
            "transfer:{}:{}:{}",
            curve.0, old_axis.0, new_axis.0
        ));
    }

    fn disable_automatic_x_axis_adjustment(&mut self) {
        self.events.push("automatic-x:false".to_owned());
    }

    fn recalculate_plot(&mut self, plot: AxisCreationPlotHandle) {
        self.events.push(format!("layout:{}", plot.0));
    }

    fn refresh_plot(&mut self, plot: AxisCreationPlotHandle) {
        self.events.push(format!("refresh:{}", plot.0));
    }

    fn redraw_diagram(&mut self) {
        self.events.push("redraw".to_owned());
    }

    fn serialize_manual_scale_if_needed(&mut self) {
        self.events.push("manual-scale".to_owned());
    }
}

fn candidate(handle: u64, plot: u64, axis: u64, lower: f64, upper: f64) -> YAxisCurveCandidate {
    YAxisCurveCandidate {
        handle: AxisCreationCurveHandle(handle),
        plot: AxisCreationPlotHandle(plot),
        current_y_axis: CreatedAxisHandle(axis),
        current_y_axis_has_twin: false,
        scale_mode: 2,
        range: CurveRange { lower, upper },
        color: 0x0010_2030,
        caption: "Voltage".to_owned(),
    }
}

fn x_candidate(handle: u64, plot: u64, axis: u64, lower: f64, upper: f64) -> XAxisCurveCandidate {
    XAxisCurveCandidate {
        handle: AxisCreationCurveHandle(handle),
        plot: AxisCreationPlotHandle(plot),
        current_x_axis: CreatedAxisHandle(axis),
        range: CurveRange { lower, upper },
    }
}

fn host() -> Host {
    Host {
        supports_twin: true,
        events: Vec::new(),
        seed: None,
    }
}

#[test]
fn rejected_category_and_mixed_plots_create_no_axis() {
    let curves = [
        candidate(1, 10, 20, -1.0, 2.0),
        candidate(2, 11, 21, -2.0, 3.0),
    ];
    let mut category_host = host();
    let mut plot_host = host();

    assert_eq!(
        create_y_axis_from_selected_curves(1, &curves, true, false, &mut category_host),
        None
    );
    assert_eq!(
        create_y_axis_from_selected_curves(2, &curves, true, false, &mut plot_host),
        None
    );
    assert!(category_host.events.is_empty());
    assert!(plot_host.events.is_empty());
}

#[test]
fn occupied_twin_rejects_creation_silently() {
    let mut curve = candidate(1, 10, 20, -1.0, 2.0);
    curve.current_y_axis_has_twin = true;
    let mut host = host();

    assert_eq!(
        create_y_axis_from_selected_curves(2, &[curve], true, true, &mut host),
        None
    );
    assert!(host.events.is_empty());
}

#[test]
fn creation_aggregates_ranges_transfers_all_curves_and_refreshes() {
    let curves = [
        candidate(1, 10, 20, -1.0, 2.0),
        candidate(2, 10, 21, -3.0, 5.0),
    ];
    let mut host = host();

    let created = create_y_axis_from_selected_curves(2, &curves, true, true, &mut host);

    assert_eq!(created, Some(CreatedAxisHandle(99)));
    assert_eq!(
        host.seed,
        Some(YAxisSeed {
            scale_mode: 2,
            range: CurveRange {
                lower: -3.0,
                upper: 5.0,
            },
            color: 0x0010_2030,
            caption: "Voltage".to_owned(),
        })
    );
    assert_eq!(
        host.events,
        [
            "normalize:-3:5",
            "create:10",
            "supports-twin:10",
            "attach:10:20:99:true",
            "transfer:1:20:99",
            "transfer:2:21:99",
            "layout:10",
            "refresh:10",
            "redraw",
        ]
    );
}

#[test]
fn disabled_refresh_stops_after_curve_transfer() {
    let curves = [candidate(1, 10, 20, -1.0, 2.0)];
    let mut host = host();

    create_y_axis_from_selected_curves(2, &curves, false, false, &mut host);

    assert_eq!(
        host.events.last().map(String::as_str),
        Some("transfer:1:20:99")
    );
}

#[test]
fn x_axis_rejects_non_curve_and_mixed_plot_selections() {
    let curves = [
        x_candidate(1, 10, 20, -1.0, 2.0),
        x_candidate(2, 11, 21, -2.0, 3.0),
    ];
    let mut category_host = XHost::default();
    let mut plot_host = XHost::default();

    assert_eq!(
        create_x_axis_from_selected_curves(1, &curves, true, &mut category_host),
        None
    );
    assert_eq!(
        create_x_axis_from_selected_curves(2, &curves, true, &mut plot_host),
        None
    );
    assert!(category_host.events.is_empty());
    assert!(plot_host.events.is_empty());
}

#[test]
fn x_axis_aggregates_range_transfers_curves_and_runs_all_final_steps() {
    let curves = [
        x_candidate(1, 10, 20, -1.0, 2.0),
        x_candidate(2, 10, 21, -3.0, 5.0),
    ];
    let mut host = XHost::default();

    let created = create_x_axis_from_selected_curves(2, &curves, true, &mut host);

    assert_eq!(created, Some(CreatedAxisHandle(199)));
    assert_eq!(
        host.range,
        Some(CurveRange {
            lower: -3.0,
            upper: 5.0,
        })
    );
    assert_eq!(
        host.events,
        [
            "normalize:-3:5",
            "create:10",
            "attach:10:199",
            "transfer:1:20:199",
            "transfer:2:21:199",
            "automatic-x:false",
            "layout:10",
            "refresh:10",
            "redraw",
            "manual-scale",
        ]
    );
}

#[test]
fn x_axis_without_refresh_still_serializes_manual_scale() {
    let curves = [x_candidate(1, 10, 20, -1.0, 2.0)];
    let mut host = XHost::default();

    create_x_axis_from_selected_curves(2, &curves, false, &mut host);

    assert!(
        host.events
            .ends_with(&["automatic-x:false".to_owned(), "manual-scale".to_owned(),])
    );
    assert!(!host.events.iter().any(|event| event == "redraw"));
}
