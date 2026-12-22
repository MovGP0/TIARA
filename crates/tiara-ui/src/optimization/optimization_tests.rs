use super::{
    DcMessage, DcMode, DcWindow, FrequencyMessage, FrequencyWindow, InputSource, InputUnitCategory,
    SearchMethod, input_unit_category,
};
use iced::Element;
use tiara_core::optimization::{
    OptimizationParameter, OptimizationSettings, OrderedRange, ParameterScale,
};

fn model() -> OptimizationSettings {
    OptimizationSettings {
        parameters: vec![OptimizationParameter {
            name: "R".to_owned(),
            lower_bound: 1.0,
            upper_bound: 10.0,
            value: 20.0,
        }],
        ..OptimizationSettings::default()
    }
}

fn range() -> OrderedRange {
    OrderedRange {
        points: 10,
        start: 1.0,
        end: 10.0,
    }
}

#[test]
fn frequency_create_selects_simple_search_and_records_mode_visibility() {
    let window = FrequencyWindow::new(model(), range(), 7);

    assert_eq!(window.active_page, Some(SearchMethod::Simple));
    assert_eq!(window.help_context, 0x481);
    assert!(!window.frequency_controls_visible);
}

#[test]
fn frequency_method_invalid_index_clears_active_page() {
    let mut window = FrequencyWindow::new(model(), range(), 8);

    window.select_method_page(1);
    assert_eq!(window.active_page, Some(SearchMethod::Pattern));
    window.select_method_page(2);
    assert_eq!(window.active_page, None);
}

#[test]
fn frequency_commit_clamps_before_final_range_error_and_close_rejects_once() {
    let mut window = FrequencyWindow::new(model(), range(), 8);
    window.select_method_page(1);
    window.edits.start = "10".to_owned();
    window.edits.end = "1".to_owned();

    assert!(!window.apply_settings());
    assert!((window.model().parameters[0].value - 10.0).abs() <= f64::EPSILON);
    assert!(!window.query_close());
    assert!(window.query_close());
}

#[test]
fn frequency_update_routes_every_message_and_builds_each_method_view() {
    let mut window = FrequencyWindow::new(model(), range(), 8);

    window.update(FrequencyMessage::MethodSelected(SearchMethod::Pattern));
    let _: Element<'_, FrequencyMessage> = window.view();
    window.update(FrequencyMessage::ScaleSelected(ParameterScale::Logarithmic));
    window.update(FrequencyMessage::RelativeErrorChanged("0.01".to_owned()));
    window.update(FrequencyMessage::MaximumIterationsChanged("20".to_owned()));
    window.update(FrequencyMessage::SimpleSubdivisionsChanged("4".to_owned()));
    window.update(FrequencyMessage::PatternSubdivisionsChanged("5".to_owned()));
    window.update(FrequencyMessage::PointsChanged("12".to_owned()));
    window.update(FrequencyMessage::StartChanged("2".to_owned()));
    window.update(FrequencyMessage::EndChanged("20".to_owned()));
    window.update(FrequencyMessage::Ok);
    window.update(FrequencyMessage::MethodSelected(SearchMethod::Simple));
    let _: Element<'_, FrequencyMessage> = window.view();

    assert_eq!(window.model.parameter_scale, ParameterScale::Logarithmic);
    assert_eq!(window.model.maximum_iterations, 20);
    assert_eq!(
        window.range,
        OrderedRange {
            points: 12,
            start: 2.0,
            end: 20.0
        }
    );
}

#[test]
fn notebook_handlers_apply_the_recovered_height() {
    let mut frequency = FrequencyWindow::new(model(), range(), 8);
    frequency.resize_notebook_page();
    assert_eq!(frequency.notebook_height, 150);

    let mut dc = DcWindow::new(model(), range(), DcMode::AlternateRange, vec![], None);
    dc.resize_notebook_page();
    assert_eq!(dc.notebook_height, 150);
}

#[test]
fn dc_input_types_map_to_the_seven_recovered_unit_categories() {
    let inputs = vec![
        InputSource {
            name: "source".to_owned(),
            type_code: 0x24,
        },
        InputSource {
            name: "other".to_owned(),
            type_code: 0xffff,
        },
    ];
    let mut window = DcWindow::new(
        model(),
        range(),
        DcMode::InputSweep,
        inputs,
        Some("source".to_owned()),
    );
    assert_eq!(window.input_unit(), InputUnitCategory::Category1);

    window.selected_input = Some("other".to_owned());
    window.refresh_input_units();
    assert_eq!(window.input_unit(), InputUnitCategory::Category7);

    let categories = [
        (0x24, InputUnitCategory::Category1, "[unit category 1]"),
        (9, InputUnitCategory::Category2, "[unit category 2]"),
        (0x10, InputUnitCategory::Category3, "[unit category 3]"),
        (0x0e, InputUnitCategory::Category4, "[unit category 4]"),
        (0x0f, InputUnitCategory::Category5, "[unit category 5]"),
        (0x0d, InputUnitCategory::Category6, "[unit category 6]"),
        (0xffff, InputUnitCategory::Category7, "[unit category 7]"),
    ];
    for (type_code, category, label) in categories {
        assert_eq!(input_unit_category(type_code), category);
        assert_eq!(category.label(), label);
    }
}

#[test]
fn dc_commit_requires_ordered_range_and_available_input() {
    let mut window = DcWindow::new(
        model(),
        range(),
        DcMode::InputSweep,
        vec![InputSource {
            name: "source".to_owned(),
            type_code: 9,
        }],
        Some("missing".to_owned()),
    );

    assert!(!window.apply_settings());
    assert!(!window.query_close());
    assert!(window.query_close());
}

#[test]
fn dc_update_routes_every_message_and_builds_each_mode_view() {
    let inputs = vec![InputSource {
        name: "source".to_owned(),
        type_code: 9,
    }];
    let mut window = DcWindow::new(
        model(),
        range(),
        DcMode::InputSweep,
        inputs,
        Some("source".to_owned()),
    );

    window.update(DcMessage::MethodSelected(SearchMethod::Pattern));
    window.update(DcMessage::ScaleSelected(ParameterScale::Logarithmic));
    window.update(DcMessage::RelativeErrorChanged("0.01".to_owned()));
    window.update(DcMessage::MaximumIterationsChanged("20".to_owned()));
    window.update(DcMessage::SimpleSubdivisionsChanged("4".to_owned()));
    window.update(DcMessage::PatternSubdivisionsChanged("5".to_owned()));
    window.update(DcMessage::PointsChanged("12".to_owned()));
    window.update(DcMessage::StartChanged("2".to_owned()));
    window.update(DcMessage::EndChanged("20".to_owned()));
    window.update(DcMessage::InputSelected("source".to_owned()));
    window.update(DcMessage::Ok);
    let _: Element<'_, DcMessage> = window.view();

    let alternate = DcWindow::new(model(), range(), DcMode::AlternateRange, vec![], None);
    let _: Element<'_, DcMessage> = alternate.view();

    assert_eq!(window.model.parameter_scale, ParameterScale::Logarithmic);
    assert_eq!(window.model.maximum_iterations, 20);
    assert_eq!(
        window.range,
        OrderedRange {
            points: 12,
            start: 2.0,
            end: 20.0
        }
    );
    assert_eq!(window.selected_input.as_deref(), Some("source"));
}
