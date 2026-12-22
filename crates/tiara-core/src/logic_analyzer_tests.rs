use super::*;

fn channel(name: &str) -> AnalyzerChannel {
    AnalyzerChannel {
        enabled: true,
        name: name.to_owned(),
        color: 0,
        active_index: 0,
    }
}

fn model() -> AnalyzerModel {
    AnalyzerModel::new(
        1,
        vec![channel("baseline")],
        vec![ChannelGroup {
            label: "bus".to_owned(),
            first_channel: 0,
            last_channel: 1,
            enabled: true,
            patterns: vec![
                TriggerPattern::default_for_width(2),
                TriggerPattern::default_for_width(2),
            ],
        }],
        HorizontalBounds {
            left: 0.0,
            right: 1.0,
        },
    )
}

#[test]
fn load_curve_trims_channels_and_combines_bounds() {
    let mut model = model();
    let curve = DigitalCurve {
        curve_type: DIGITAL_CURVE_TYPE,
        traces: vec![
            DigitalTrace {
                active: true,
                name: "a".to_owned(),
                color: 1,
                lower_bound: -2.0,
                upper_bound: 4.0,
            },
            DigitalTrace {
                active: true,
                name: "b".to_owned(),
                color: 2,
                lower_bound: -1.0,
                upper_bound: 8.0,
            },
        ],
    };
    assert!(model.load_compatible_curve(Some(curve)));
    assert_eq!(model.channels().len(), 3);
    assert!((model.bounds().left + 2.0).abs() <= f64::EPSILON);
    assert!((model.bounds().right - 8.0).abs() <= f64::EPSILON);
}

#[test]
fn incompatible_curve_is_a_noop() {
    let mut model = model();
    assert!(!model.load_compatible_curve(Some(DigitalCurve {
        curve_type: 9,
        traces: Vec::new()
    })));
    assert_eq!(model.channels().len(), 1);
}

#[test]
fn pattern_mutations_protect_the_final_row() {
    let mut model = model();
    model.select_pattern_group(Some(0));
    model.select_pattern(Some(0));
    assert_eq!(model.insert_default_pattern().as_deref(), Some("1.[ XX]"));
    assert_eq!(model.delete_selected_pattern().as_deref(), Some("1.[ XX]"));
    model.select_pattern(Some(1));
    assert!(model.delete_selected_pattern().is_none());
}

#[test]
fn axis_window_steps_only_inside_bounds() {
    let mut window = AxisWindow {
        start: 0,
        visible_count: 2,
        active_axis_count: 3,
    };
    assert!(!window.scroll(VerticalDirection::Up));
    assert!(window.scroll(VerticalDirection::Down));
    assert!(!window.scroll(VerticalDirection::Down));
}

#[test]
fn selected_enablement_rejects_missing_or_invalid_selections() {
    let mut model = model();
    assert!(!model.apply_selected_enabled(false));

    model.selected_channel = Some(9);
    assert!(!model.apply_selected_enabled(false));

    model.selected_group = Some(9);
    assert!(!model.apply_selected_enabled(false));

    model.selected_group = Some(0);
    assert!(!model.apply_selected_enabled(false));

    model.groups[0].first_channel = 1;
    model.groups[0].last_channel = 0;
    assert!(!model.apply_selected_enabled(false));
}

#[test]
fn selected_enablement_updates_one_channel_or_the_complete_group() {
    let mut model = model();
    model.channels.push(channel("second"));
    model.selected_channel = Some(1);
    assert!(model.apply_selected_enabled(false));
    assert!(model.channels[0].enabled);
    assert!(!model.channels[1].enabled);

    model.selected_channel = None;
    model.selected_group = Some(0);
    assert!(model.apply_selected_enabled(true));
    assert!(model.groups[0].enabled);
    assert!(model.channels.iter().all(|channel| channel.enabled));
}
