use super::*;
use crate::analysis_request::AcDiagram;

type Change = fn(&mut AnalysisSettings);

fn dc_changed() -> AnalysisSettings {
    let mut settings = AnalysisSettings::default();
    settings.dc_transfer.main.input = "V1".into();
    settings
}

fn ac_changed() -> AnalysisSettings {
    let mut settings = AnalysisSettings::default();
    settings.ac_transfer.start_frequency = "20".into();
    settings
}

#[test]
fn every_recovered_transient_field_adds_the_transient_bit_to_another_changed_group() {
    assert_eq!(
        analysis_selection(&AnalysisSettings::default(), &AnalysisSettings::default())
            .unwrap()
            .mask(),
        1
    );
    for change in [
        |settings: &mut AnalysisSettings| settings.transient.start_display = "0.1u".into(),
        |settings: &mut AnalysisSettings| settings.transient.end_display = "2u".into(),
        |settings: &mut AnalysisSettings| {
            settings.transient.starting_point = StartingPoint::UseInitialConditions;
        },
        |settings: &mut AnalysisSettings| {
            settings.transient.starting_point = StartingPoint::ZeroInitialValues;
        },
    ] as [Change; 4]
    {
        let mut settings = dc_changed();
        assert_eq!(
            analysis_selection(&settings, &AnalysisSettings::default())
                .unwrap()
                .mask(),
            4
        );
        change(&mut settings);
        assert_eq!(
            analysis_selection(&settings, &AnalysisSettings::default())
                .unwrap()
                .mask(),
            5
        );
    }
}

#[test]
fn every_compared_dc_count_range_and_main_input_adds_only_the_dc_bit() {
    for change in [
        |settings: &mut AnalysisSettings| settings.dc_transfer.main.points = "101".into(),
        |settings: &mut AnalysisSettings| settings.dc_transfer.main.start = "1".into(),
        |settings: &mut AnalysisSettings| settings.dc_transfer.main.end = "6".into(),
        |settings: &mut AnalysisSettings| settings.dc_transfer.nested.points = "101".into(),
        |settings: &mut AnalysisSettings| settings.dc_transfer.nested.start = "1".into(),
        |settings: &mut AnalysisSettings| settings.dc_transfer.nested.end = "6".into(),
        |settings: &mut AnalysisSettings| settings.dc_transfer.main.input = "V1".into(),
    ] as [Change; 7]
    {
        let mut settings = ac_changed();
        change(&mut settings);
        assert_eq!(
            analysis_selection(&settings, &AnalysisSettings::default())
                .unwrap()
                .mask(),
            6
        );
    }
}

#[test]
fn every_compared_ac_count_frequency_and_spacing_adds_only_the_ac_bit() {
    for change in [
        |settings: &mut AnalysisSettings| settings.ac_transfer.points = "101".into(),
        |settings: &mut AnalysisSettings| settings.ac_transfer.start_frequency = "20".into(),
        |settings: &mut AnalysisSettings| settings.ac_transfer.end_frequency = "2meg".into(),
        |settings: &mut AnalysisSettings| settings.ac_transfer.sweep_type = Spacing::Linear,
    ] as [Change; 4]
    {
        let mut settings = dc_changed();
        change(&mut settings);
        assert_eq!(
            analysis_selection(&settings, &AnalysisSettings::default())
                .unwrap()
                .mask(),
            6
        );
    }
}

#[test]
fn omitted_fields_do_not_change_preselection() {
    for change in [
        |settings: &mut AnalysisSettings| settings.transient.draw_excitation = false,
        |settings: &mut AnalysisSettings| settings.transient.use_switch_model = true,
        |settings: &mut AnalysisSettings| {
            settings.dc_transfer.main.sweep_type = Spacing::Logarithmic;
        },
        |settings: &mut AnalysisSettings| {
            settings.dc_transfer.nested.sweep_type = Spacing::Logarithmic;
        },
        |settings: &mut AnalysisSettings| settings.dc_transfer.nested.input = "V2".into(),
        |settings: &mut AnalysisSettings| settings.dc_transfer.hysteresis = true,
        |settings: &mut AnalysisSettings| settings.dc_transfer.fine_dc = true,
    ] as [Change; 7]
    {
        let mut settings = ac_changed();
        change(&mut settings);
        assert_eq!(
            analysis_selection(&settings, &AnalysisSettings::default())
                .unwrap()
                .mask(),
            2
        );
    }
    let mut settings = dc_changed();
    settings.ac_transfer.diagrams = vec![AcDiagram::Phase];
    settings.ac_transfer.loop_gain_only = true;
    assert_eq!(
        analysis_selection(&settings, &AnalysisSettings::default())
            .unwrap()
            .mask(),
        4
    );
}

#[test]
fn accepted_equivalent_numbers_negative_zero_and_ac_integer_fallback_are_not_text_changes() {
    let mut settings = ac_changed();
    settings.transient.start_display = "-0".into();
    settings.transient.end_display = "0.000001".into();
    settings.dc_transfer.main.start = "0.0".into();
    settings.dc_transfer.main.end = "2 + 3".into();
    settings.dc_transfer.main.points = "0100".into();
    settings.dc_transfer.nested.start = "-0".into();
    settings.dc_transfer.nested.end = "5e0".into();
    settings.dc_transfer.nested.points = " 100 ".into();
    settings.ac_transfer.end_frequency = "1000k".into();
    settings.ac_transfer.points = "accepted fallback".into();
    assert_eq!(
        analysis_selection(&settings, &AnalysisSettings::default())
            .unwrap()
            .mask(),
        2
    );
}

#[test]
fn supplied_reference_is_used_and_main_input_is_compared_exactly() {
    let reference = dc_changed();
    let mut settings = reference.clone();
    settings.ac_transfer.start_frequency = "20".into();
    assert_eq!(analysis_selection(&settings, &reference).unwrap().mask(), 2);
    settings.dc_transfer.main.input = "v1".into();
    assert_eq!(analysis_selection(&settings, &reference).unwrap().mask(), 6);
    settings.dc_transfer.main.input = "V1 ".into();
    assert_eq!(analysis_selection(&settings, &reference).unwrap().mask(), 6);
}

#[test]
fn wide_owned_counts_are_not_truncated_and_invalid_numbers_are_named() {
    let mut settings = ac_changed();
    settings.dc_transfer.main.points = (65_536 + 100).to_string();
    assert_eq!(
        analysis_selection(&settings, &AnalysisSettings::default())
            .unwrap()
            .mask(),
        6
    );
    let mut settings = dc_changed();
    settings.ac_transfer.points = (65_536 + 100).to_string();
    assert_eq!(
        analysis_selection(&settings, &AnalysisSettings::default())
            .unwrap()
            .mask(),
        6
    );
    settings.transient.end_display = "1e999".into();
    assert!(
        analysis_selection(&settings, &AnalysisSettings::default())
            .unwrap_err()
            .contains("Transient End display")
    );
    settings.transient.end_display = "1u".into();
    settings.dc_transfer.nested.points = "invalid".into();
    assert!(
        analysis_selection(&settings, &AnalysisSettings::default())
            .unwrap_err()
            .contains("DC Nested count")
    );
}
