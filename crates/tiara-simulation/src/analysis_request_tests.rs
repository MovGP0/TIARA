use super::*;

#[test]
fn spice_tran_uses_the_rounded_print_count_and_builtin_ceiling() {
    use tiara_circuit::spice_commands::transient::parse;

    for source in ["0 5", "2 5", "10 5"] {
        assert_eq!(
            spice_transient_request(parse(source).unwrap())
                .unwrap()
                .directive(),
            ".TRAN 0 5 0 10000000000"
        );
    }
    let request = spice_transient_request(parse("2 8 1").unwrap()).unwrap();
    // 7 / 2 rounds to four intervals. The original does not retain the 2 s token as spacing.
    assert_eq!(request.directive(), ".TRAN 1.75 8 1 10000000000");
}

#[test]
fn ac_request_keeps_reference_defaults_fallback_and_bounded_sample_counts() {
    let mut settings = AcTransferSettings::default();
    assert_eq!(
        settings.request().unwrap().directive(),
        ".AC DEC 100 10 1meg"
    );
    assert_eq!(settings.diagrams, vec![AcDiagram::Bode]);
    settings.points = "invalid".into();
    assert_eq!(
        settings.request().unwrap().directive(),
        ".AC DEC 100 10 1meg"
    );
    settings.points = "0".into();
    assert!(settings.request().unwrap_err().contains("Number of points"));
    settings.points = "100000".into();
    assert!(
        settings
            .request()
            .unwrap_err()
            .contains("frequency samples")
    );
    settings.sweep_type = Spacing::Linear;
    assert!(settings.request().is_ok());
    settings.points = "3".into();
    settings.loop_gain_only = true;
    assert!(settings.request().unwrap_err().contains("loop-gain probe"));
    settings.loop_gain_only = false;
    for (start, end, field) in [
        ("0", "1meg", "Start frequency"),
        ("10", "1", "End frequency"),
        ("10", "infinity", "End frequency"),
    ] {
        settings.start_frequency = start.into();
        settings.end_frequency = end.into();
        assert!(settings.request().unwrap_err().contains(field));
    }
    settings.start_frequency = "1e-300".into();
    settings.end_frequency = "1e300".into();
    settings.sweep_type = Spacing::Logarithmic;
    assert!(
        settings
            .request()
            .unwrap_err()
            .contains("frequency samples")
    );
}

#[test]
fn dc_transfer_keeps_nested_logarithmic_sampling_and_refuses_unsupported_options() {
    let sources = vec!["V1".into(), "I1".into()];
    let mut settings = DcTransferSettings::default();
    settings.main.input = "v1".into();
    settings.main.start = "-1".into();
    settings.main.end = "1".into();
    settings.main.points = "5".into();
    settings.nested = SweepSettings {
        input: "I1".into(),
        start: "1u".into(),
        end: "100u".into(),
        points: "3".into(),
        sweep_type: Spacing::Logarithmic,
    };
    let request = settings.request(&sources).unwrap();
    assert_eq!(request.main.source, "V1");
    assert!((request.main.step.parse::<f64>().unwrap() - (1.0 - -1.0) / 4.0).abs() < 1e-12);
    assert!(
        matches!(request.nested, Some(crate::dc_sweep::NestedSweep::Logarithmic(ref range)) if range.points == 3)
    );
    settings.hysteresis = true;
    assert!(
        settings
            .request(&sources)
            .unwrap_err()
            .contains("Hysteresis")
    );
    settings.hysteresis = false;
    settings.fine_dc = true;
    assert!(settings.request(&sources).unwrap_err().contains("Fine DC"));
    settings.fine_dc = false;
    settings.main.sweep_type = Spacing::Logarithmic;
    assert!(
        settings
            .request(&sources)
            .unwrap_err()
            .contains("Main sweep")
    );
}

#[test]
fn transient_uses_the_reference_window_step_and_explicit_initial_state() {
    let mut settings = TransientSettings {
        start_display: "1m".into(),
        end_display: "3m".into(),
        ..TransientSettings::default()
    };
    let analysis = settings.request().unwrap();
    assert!(
        matches!(analysis, crate::spice_netlist::Analysis::TransientConfigured { ref step, initial_state: crate::spice_netlist::TransientInitialState::OperatingPoint, .. } if (step.parse::<f64>().unwrap() - (3e-3 - 1e-3) / 1000.0).abs() < 1e-16)
    );
    settings.starting_point = StartingPoint::ZeroInitialValues;
    assert!(matches!(
        settings.request().unwrap(),
        crate::spice_netlist::Analysis::TransientConfigured {
            initial_state: crate::spice_netlist::TransientInitialState::Zero,
            ..
        }
    ));
    settings.starting_point = StartingPoint::UseInitialConditions;
    assert!(matches!(
        settings.request().unwrap(),
        crate::spice_netlist::Analysis::TransientConfigured {
            initial_state: crate::spice_netlist::TransientInitialState::Saved,
            ..
        }
    ));
    settings.starting_point = StartingPoint::CalculateOperatingPoint;
    settings.end_display = "-1".into();
    assert!(settings.request().is_err());
}

#[test]
fn invalid_sources_nested_ranges_and_combined_limits_are_named_before_a_solve() {
    let sources = vec!["V1".into(), "I1".into()];
    let mut settings = DcTransferSettings::default();
    assert!(settings.request(&sources).unwrap_err().contains("input"));
    settings.main.input = "V1".into();
    settings.nested.input = "V1".into();
    assert!(
        settings
            .request(&sources)
            .unwrap_err()
            .contains("different sources")
    );
    settings.nested.input = "I1".into();
    settings.main.points = "100000".into();
    settings.nested.points = "2".into();
    assert!(
        settings
            .request(&sources)
            .unwrap_err()
            .contains("combined sweep")
    );
    settings.main.points = "3".into();
    settings.nested.sweep_type = Spacing::Logarithmic;
    assert!(settings.request(&sources).unwrap_err().contains("positive"));
}
#[test]
fn retained_groups_round_trip_independently_and_missing_groups_use_defaults() {
    let mut settings = super::AnalysisSettings::default();
    settings.dc_transfer.main.input = "V3".into();
    settings.transient.end_display = "5u".into();
    settings.ac_transfer.points = "7".into();
    let encoded = serde_json::to_value(&settings).unwrap();
    assert_eq!(encoded["dcTransfer"]["main"]["input"], "V3");
    assert_eq!(encoded["transient"]["endDisplay"], "5u");
    assert_eq!(encoded["acTransfer"]["points"], "7");
    assert_eq!(
        serde_json::from_value::<super::AnalysisSettings>(encoded).unwrap(),
        settings
    );
    assert_eq!(
        serde_json::from_str::<super::AnalysisSettings>("{}").unwrap(),
        super::AnalysisSettings::default()
    );
    assert!(serde_json::from_str::<super::AnalysisSettings>(r#"{"invented":true}"#).is_err());
}

#[test]
fn temperature_sweep_uses_celsius_and_the_requested_endpoint_count() {
    let settings = super::TemperatureSettings {
        start: "-40".into(),
        end: "125".into(),
        points: "12".into(),
    };
    assert_eq!(
        settings.request().unwrap().directive(),
        ".DC TEMP -40 125 15"
    );
    let defaults = super::TemperatureSettings::default();
    assert_eq!(
        (&*defaults.start, &*defaults.end, &*defaults.points),
        ("27", "100", "10")
    );
    let old: super::AnalysisSettings = serde_json::from_str("{}").unwrap();
    assert_eq!(old.temperature, defaults);
}

#[test]
fn temperature_sweep_rejects_invalid_ranges_counts_and_directive_injection() {
    for (start, end, points) in [
        ("NaN", "100", "11"),
        ("0", "inf", "11"),
        ("0\n.END", "100", "11"),
        ("100", "0", "11"),
        ("27", "27", "11"),
        ("0", "100", "1"),
        ("0", "100", "2.5"),
        ("0", "100", "100001"),
        ("-1e308", "1e308", "11"),
    ] {
        assert!(
            super::TemperatureSettings {
                start: start.into(),
                end: end.into(),
                points: points.into(),
            }
            .request()
            .is_err(),
            "{start}, {end}, {points}"
        );
    }
}

#[test]
fn temperature_sweep_normalizes_numeric_expressions_before_netlist_output() {
    let settings = super::TemperatureSettings {
        start: "10-10".into(),
        end: "50*2".into(),
        points: "11".into(),
    };
    assert_eq!(settings.request().unwrap().directive(), ".DC TEMP 0 100 10");
}
