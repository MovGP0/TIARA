use super::{
    AutoRangeOrientation, AutomaticAxisGroup, AutomaticAxisRange, AutomaticRangeHost,
    AutomaticRangeInput, AxisDialogKind, AxisDialogResult, AxisOwnerHandle, AxisProperties,
    AxisPropertiesDialogHost, AxisRange, CoordinateSystemAxes, DiagramAxisEntry,
    DiagramRangeResetHost, SelectedAxisAutoRangeHost, SelectedAxisHandle,
    derive_automatic_axis_range, dialog_kind, edit_selected_axis_properties,
    reset_diagram_axis_ranges, restore_first_selected_axis_automatic_range,
};

struct Host {
    result: AxisDialogResult,
    events: Vec<String>,
    shown: Option<(AxisDialogKind, AxisProperties)>,
}

#[derive(Default)]
struct AutoRangeHost(Vec<String>);

#[derive(Default)]
struct RangeHost(Vec<String>);

#[derive(Default)]
struct RangeResetHost(Vec<String>);

impl AxisPropertiesDialogHost for Host {
    fn show_axis_properties(
        &mut self,
        dialog: AxisDialogKind,
        staged: AxisProperties,
    ) -> AxisDialogResult {
        self.shown = Some((dialog, staged));
        self.result.clone()
    }

    fn store_automatic_axis_adjustment(&mut self, group: AutomaticAxisGroup, enabled: bool) {
        self.events.push(format!("automatic:{group:?}:{enabled}"));
    }

    fn recalculate_diagram_layout(&mut self) {
        self.events.push("layout".to_owned());
    }

    fn render_diagram(&mut self) {
        self.events.push("render".to_owned());
    }

    fn refresh_axis(&mut self) {
        self.events.push("axis-refresh".to_owned());
    }
}

impl SelectedAxisAutoRangeHost for AutoRangeHost {
    fn apply_automatic_range(&mut self, axis: SelectedAxisHandle, reset_stored_options: bool) {
        self.0
            .push(format!("range:{}:{reset_stored_options}", axis.0));
    }

    fn resolve_axis_owner(&mut self, axis: SelectedAxisHandle) -> Option<AxisOwnerHandle> {
        self.0.push(format!("resolve:{}", axis.0));
        (axis.0 != 99).then_some(AxisOwnerHandle(axis.0 + 100))
    }

    fn recalculate_axis_owner(&mut self, owner: AxisOwnerHandle) {
        self.0.push(format!("layout:{}", owner.0));
    }

    fn queue_axis_owner_refresh(&mut self, owner: AxisOwnerHandle) {
        self.0.push(format!("queue:{}", owner.0));
    }

    fn process_refresh_queue(&mut self) {
        self.0.push("process".to_owned());
    }
}

impl AutomaticRangeHost for RangeHost {
    fn remove_stored_division_options(&mut self) {
        self.0.push("reset".to_owned());
    }

    fn normalize_range(
        &mut self,
        orientation: AutoRangeOrientation,
        range: AxisRange,
    ) -> AxisRange {
        self.0.push(format!(
            "normalize:{orientation:?}:{}:{}",
            range.lower, range.upper
        ));
        range
    }
}

impl DiagramRangeResetHost for RangeResetHost {
    fn reset_axis_range(&mut self, axis: SelectedAxisHandle, reset_stored_options: bool) {
        self.0
            .push(format!("axis:{}:{reset_stored_options}", axis.0));
    }

    fn correct_proportional_spans(&mut self, owner: AxisOwnerHandle) {
        self.0.push(format!("proportions:{}", owner.0));
    }

    fn recalculate_diagram_layout(&mut self) {
        self.0.push("layout".to_owned());
    }

    fn repaint_diagram(&mut self) {
        self.0.push("repaint".to_owned());
    }
}

fn axis(axis_type: u8) -> AxisProperties {
    AxisProperties {
        axis_type,
        range: Some(AxisRange {
            lower: -1.0,
            upper: 1.0,
        }),
        scale_mode: 0,
        division_count: 4,
        precision: 3,
        title: "Input".to_owned(),
        axis_font: "Axis".to_owned(),
        number_font: "Number".to_owned(),
        manual_scale: false,
        automatic_adjustment: None,
    }
}

#[test]
fn recovered_axis_types_select_their_specific_dialogs() {
    assert_eq!(dialog_kind(3), AxisDialogKind::Secondary);
    assert_eq!(dialog_kind(4), AxisDialogKind::Signal);
    assert_eq!(dialog_kind(5), AxisDialogKind::Signal);
    assert_eq!(dialog_kind(6), AxisDialogKind::Phase);
    assert_eq!(dialog_kind(7), AxisDialogKind::Phase);
    assert_eq!(dialog_kind(0), AxisDialogKind::Standard);
    assert_eq!(dialog_kind(8), AxisDialogKind::Standard);
}

#[test]
fn cancellation_keeps_the_live_axis_and_skips_refresh() {
    let mut live_axis = axis(4);
    let original = live_axis.clone();
    let mut host = Host {
        result: AxisDialogResult::Cancelled,
        events: Vec::new(),
        shown: None,
    };

    let accepted = edit_selected_axis_properties(&mut live_axis, &mut host);

    assert!(!accepted);
    assert_eq!(live_axis, original);
    assert_eq!(host.shown, Some((AxisDialogKind::Signal, original)));
    assert!(host.events.is_empty());
}

#[test]
fn acceptance_commits_fields_corrects_equal_range_and_refreshes_in_order() {
    let mut live_axis = axis(5);
    let mut edited = axis(5);
    edited.range = Some(AxisRange {
        lower: 2.5,
        upper: 2.5,
    });
    edited.title = "Output".to_owned();
    edited.precision = 6;
    edited.automatic_adjustment = Some(true);
    let mut host = Host {
        result: AxisDialogResult::Accepted(edited),
        events: Vec::new(),
        shown: None,
    };

    let accepted = edit_selected_axis_properties(&mut live_axis, &mut host);

    assert!(accepted);
    assert_eq!(live_axis.title, "Output");
    assert_eq!(live_axis.precision, 6);
    assert_eq!(
        live_axis.range,
        Some(AxisRange {
            lower: 2.5,
            upper: 2.5 + 1e-9,
        })
    );
    assert_eq!(
        host.events,
        ["automatic:X:true", "layout", "render", "axis-refresh"]
    );
}

#[test]
fn non_adjustable_axis_skips_option_storage() {
    let mut live_axis = axis(6);
    let mut edited = live_axis.clone();
    edited.automatic_adjustment = Some(true);
    let mut host = Host {
        result: AxisDialogResult::Accepted(edited),
        events: Vec::new(),
        shown: None,
    };

    edit_selected_axis_properties(&mut live_axis, &mut host);

    assert_eq!(host.events, ["layout", "render", "axis-refresh"]);
}

#[test]
fn selected_axis_auto_range_uses_item_zero_without_reset_and_refreshes_owner() {
    let mut host = AutoRangeHost::default();

    let refreshed = restore_first_selected_axis_automatic_range(
        1,
        &[SelectedAxisHandle(7), SelectedAxisHandle(8)],
        &mut host,
    );

    assert!(refreshed);
    assert_eq!(
        host.0,
        [
            "range:7:false",
            "resolve:7",
            "layout:107",
            "queue:107",
            "process"
        ]
    );
}

#[test]
fn unresolved_axis_keeps_range_change_but_skips_refresh() {
    let mut host = AutoRangeHost::default();

    let refreshed =
        restore_first_selected_axis_automatic_range(1, &[SelectedAxisHandle(99)], &mut host);

    assert!(!refreshed);
    assert_eq!(host.0, ["range:99:false", "resolve:99"]);
}

#[test]
fn non_axis_or_empty_selection_does_not_apply_automatic_range() {
    let mut host = AutoRangeHost::default();

    assert!(!restore_first_selected_axis_automatic_range(
        2,
        &[SelectedAxisHandle(1)],
        &mut host,
    ));
    assert!(!restore_first_selected_axis_automatic_range(
        1,
        &[],
        &mut host,
    ));

    assert!(host.0.is_empty());
}

fn automatic_axis() -> AutomaticAxisRange {
    AutomaticAxisRange {
        current: AxisRange {
            lower: 10.0,
            upper: 20.0,
        },
        allowed: AxisRange {
            lower: 0.0,
            upper: 30.0,
        },
    }
}

#[test]
fn unresolved_owner_preserves_ranges_and_stored_options() {
    let mut axis = automatic_axis();
    let original = axis;
    let input = AutomaticRangeInput {
        owner_type: None,
        orientation: AutoRangeOrientation::X,
        attached_ranges: Vec::new(),
        figure_ranges: Vec::new(),
    };
    let mut host = RangeHost::default();

    assert!(!derive_automatic_axis_range(
        &mut axis, &input, true, &mut host
    ));
    assert_eq!(axis, original);
    assert!(host.0.is_empty());
}

#[test]
fn curve_ranges_are_aggregated_normalized_and_copied_to_both_pairs() {
    let mut axis = automatic_axis();
    let input = AutomaticRangeInput {
        owner_type: Some(0),
        orientation: AutoRangeOrientation::Y,
        attached_ranges: vec![
            AxisRange {
                lower: -2.0,
                upper: 3.0,
            },
            AxisRange {
                lower: -5.0,
                upper: 4.0,
            },
        ],
        figure_ranges: Vec::new(),
    };
    let mut host = RangeHost::default();

    assert!(derive_automatic_axis_range(
        &mut axis, &input, true, &mut host
    ));
    let expected = AxisRange {
        lower: -5.0,
        upper: 4.0,
    };
    assert_eq!(axis.current, expected);
    assert_eq!(axis.allowed, expected);
    assert_eq!(host.0, ["reset", "normalize:Y:-5:4"]);
}

#[test]
fn fixed_and_symmetric_types_skip_numeric_normalization() {
    let mut fixed = automatic_axis();
    let mut symmetric = automatic_axis();
    let mut host = RangeHost::default();
    let fixed_input = AutomaticRangeInput {
        owner_type: Some(5),
        orientation: AutoRangeOrientation::X,
        attached_ranges: Vec::new(),
        figure_ranges: Vec::new(),
    };
    let symmetric_input = AutomaticRangeInput {
        owner_type: Some(6),
        orientation: AutoRangeOrientation::Y,
        attached_ranges: vec![AxisRange {
            lower: -3.0,
            upper: 7.0,
        }],
        figure_ranges: Vec::new(),
    };

    assert!(derive_automatic_axis_range(
        &mut fixed,
        &fixed_input,
        false,
        &mut host
    ));
    assert!(derive_automatic_axis_range(
        &mut symmetric,
        &symmetric_input,
        false,
        &mut host,
    ));

    assert_eq!(
        fixed.current,
        AxisRange {
            lower: -1.0,
            upper: 1.0
        }
    );
    assert_eq!(
        symmetric.current,
        AxisRange {
            lower: -7.0,
            upper: 7.0
        }
    );
    assert!(host.0.is_empty());
}

#[test]
fn figure_range_adds_ten_percent_padding_before_normalization() {
    let mut axis = automatic_axis();
    let input = AutomaticRangeInput {
        owner_type: Some(7),
        orientation: AutoRangeOrientation::X,
        attached_ranges: Vec::new(),
        figure_ranges: vec![AxisRange {
            lower: 10.0,
            upper: 20.0,
        }],
    };
    let mut host = RangeHost::default();

    assert!(derive_automatic_axis_range(
        &mut axis, &input, false, &mut host
    ));

    assert_eq!(
        axis.current,
        AxisRange {
            lower: 9.0,
            upper: 21.0
        }
    );
    assert_eq!(axis.allowed, axis.current);
    assert_eq!(host.0, ["normalize:X:9:21"]);
}

fn axis_entry(handle: u64, caption: &str, linked_secondary: Option<u64>) -> DiagramAxisEntry {
    DiagramAxisEntry {
        handle: SelectedAxisHandle(handle),
        caption: caption.to_owned(),
        linked_secondary: linked_secondary.map(SelectedAxisHandle),
    }
}

#[test]
fn diagram_range_reset_visits_all_axes_and_linked_y_axes_in_order() {
    let systems = [CoordinateSystemAxes {
        owner: AxisOwnerHandle(1),
        x_axes: vec![axis_entry(10, "Time", None)],
        y_axes: vec![axis_entry(20, "Voltage", Some(21))],
    }];
    let mut host = RangeResetHost::default();

    reset_diagram_axis_ranges(&systems, true, true, None, &mut host);

    assert_eq!(
        host.0,
        [
            "axis:10:true",
            "axis:20:true",
            "axis:21:true",
            "proportions:1",
            "layout",
            "repaint",
        ]
    );
}

#[test]
fn caption_filter_includes_linked_axis_only_when_primary_matches() {
    let systems = [CoordinateSystemAxes {
        owner: AxisOwnerHandle(2),
        x_axes: vec![axis_entry(30, "Input Voltage", None)],
        y_axes: vec![
            axis_entry(40, "Output Voltage", Some(41)),
            axis_entry(50, "Current", Some(51)),
        ],
    }];
    let mut host = RangeResetHost::default();

    reset_diagram_axis_ranges(&systems, false, false, Some("Voltage"), &mut host);

    assert_eq!(
        host.0,
        [
            "axis:30:false",
            "axis:40:false",
            "axis:41:false",
            "proportions:2",
        ]
    );
}

#[test]
fn empty_diagram_can_still_run_requested_final_redraw() {
    let mut host = RangeResetHost::default();

    reset_diagram_axis_ranges(&[], false, true, None, &mut host);

    assert_eq!(host.0, ["layout", "repaint"]);
}
