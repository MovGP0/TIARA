use super::*;

#[test]
fn native_time_dc_and_noise_controls_use_the_same_prefixes() -> Result<(), String> {
    let transient = TransientSettings {
        start_display: "1m".into(),
        end_display: "0.002M".into(),
        max_step: Some("1M / 1e5".into()),
        ..TransientSettings::default()
    };
    let Analysis::TransientConfigured {
        start,
        stop,
        max_step,
        ..
    } = transient.schematic_request(true)?
    else {
        return Err("Missing transient settings".into());
    };
    assert_eq!(start, "0.001");
    assert_eq!(stop, "2000");
    assert_eq!(max_step.as_deref(), Some("10"));
    assert!(transient.request().is_err());
    let sources = vec!["V1".into(), "V2".into()];
    let mut dc = DcTransferSettings::default();
    dc.main.input = "V1".into();
    dc.main.start = "1m".into();
    dc.main.end = "1M".into();
    dc.nested = SweepSettings {
        input: "V2".into(),
        sweep_type: Spacing::Logarithmic,
        ..dc.main.clone()
    };
    let sweep = dc.schematic_request(&sources, true)?;
    assert_eq!(sweep.main.from, "0.001");
    assert_eq!(sweep.main.to, "1000000");
    assert!(matches!(sweep.nested, Some(NestedSweep::Logarithmic(log)) if log.to == "1000000"));
    assert!(dc.request(&sources).is_err());
    let noise = crate::noise::NoiseSettings {
        start_frequency: "10k".into(),
        end_frequency: "1M".into(),
        signal_amplitude: "1M * 1m".into(),
        ..crate::noise::NoiseSettings::default()
    };
    noise.validate_schematic(true)?;
    assert_eq!(noise.schematic_signal(true)?.to_bits(), 1e3f64.to_bits());
    assert!(noise.validate().is_err());
    Ok(())
}

#[test]
fn native_transfer_and_nodal_frequencies_keep_si_scales_through_deck_generation() {
    let fields = AcTransferSettings {
        start_frequency: "1m".into(),
        end_frequency: "2 * 0.5M".into(),
        points: "4".into(),
        ..AcTransferSettings::default()
    };
    let native = fields.native_request().unwrap();
    assert_eq!(native.analysis.directive(), ".AC LIN 4 0.001 1000000");
    let grid = native.logarithmic_grid.unwrap();
    for (actual, expected) in grid.iter().zip([1e-3, 1., 1e3, 1e6]) {
        assert!((actual / expected - 1.).abs() < 1e-12);
    }
    assert!(fields.spice_grid_request().is_err());
    assert!(fields.request().is_err());
    assert_eq!(
        schematic_frequency("1M", true).unwrap().to_bits(),
        1e6f64.to_bits()
    );
    assert_eq!(
        schematic_frequency("1M", false).unwrap().to_bits(),
        1e-3f64.to_bits()
    );
    assert_eq!(
        ac_nodal_request("1M").unwrap().directive(),
        ".AC LIN 1 0.001 0.001"
    );
    let spice = AcTransferSettings {
        start_frequency: "1u".into(),
        end_frequency: "1M".into(),
        ..fields
    };
    assert_eq!(
        spice.spice_grid_request().unwrap().setup.stop.to_bits(),
        1e-3f64.to_bits()
    );
    assert_eq!(spice.request().unwrap().directive(), ".AC DEC 4 1u 1M");
    let directive = tiara_circuit::spice_commands::ac::parse("DEC 4 1M 1MEG").unwrap();
    assert_eq!(directive.start_hz.to_bits(), 1e-3_f64.to_bits());
    assert_eq!(directive.end_hz.to_bits(), 1e6_f64.to_bits());
    assert!(schematic_frequency("1M/0", true).is_err());
}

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

#[test]
fn explicit_transient_ceiling_preserves_the_output_grid_and_startup() {
    let mut settings = TransientSettings {
        start_display: "1n".into(),
        end_display: "51n".into(),
        starting_point: StartingPoint::ZeroInitialValues,
        ..TransientSettings::default()
    };
    let original = settings.request().unwrap();
    let json = serde_json::to_value(&settings).unwrap();
    assert!(json.get("maxStep").is_none());
    assert_eq!(
        serde_json::from_value::<TransientSettings>(json).unwrap(),
        settings
    );
    settings.max_step = Some("  ".into());
    assert_eq!(settings.request().unwrap(), original);
    settings.max_step = Some("5p".into());
    assert_eq!(serde_json::to_value(&settings).unwrap()["maxStep"], "5p");
    let requested = settings.request().unwrap();
    let Analysis::TransientConfigured {
        ref step,
        ref start,
        ref stop,
        max_step: Some(ref ceiling),
        initial_state,
        ..
    } = requested
    else {
        panic!("missing explicit ceiling")
    };
    assert_eq!(initial_state, TransientInitialState::Zero);
    let step = step.parse::<f64>().unwrap();
    let limit = ceiling.parse::<f64>().unwrap();
    assert!((step - 50e-12).abs() < 1e-23 && (limit - 5e-12).abs() < 1e-24);
    let deck = crate::spice_netlist::Netlist {
        lines: ["V1 in 0 1", "R1 in out 1k", "C1 out 0 1p"]
            .map(str::to_owned)
            .to_vec(),
        ..Default::default()
    };
    let table = crate::dc_solver::transient_with_ceiling(
        &deck,
        step,
        number("start", start).unwrap(),
        number("stop", stop).unwrap(),
        limit,
        initial_state,
        None,
    )
    .unwrap();
    let time = table.column("time").unwrap();
    let voltage = table.column("V(out)").unwrap();
    assert_eq!(time.len(), 1001);
    // h=5 ps, RC=1 ns. Ten backward Euler updates per displayed
    // interval and 200 updates before the first sample.
    for (index, t) in time.iter().enumerate() {
        let n = i32::try_from(index).unwrap();
        assert!((*t - 50e-12_f64.mul_add(f64::from(n), 1e-9)).abs() < 1e-20);
        let expected = 1. - (1. + limit / 1e-9).powi(-(200 + 10 * n));
        assert!((voltage[index] - expected).abs() < 1e-10);
    }
}

#[test]
fn transient_ceiling_validates_hidden_steps_and_allows_exactly_a_million() {
    let mut settings = TransientSettings {
        end_display: "5u".into(),
        ..TransientSettings::default()
    };
    for bad in ["0", "-1p", "NaN", "inf", "1e400", "4.999p", "1e-320"] {
        settings.max_step = Some(bad.into());
        assert!(
            settings
                .request()
                .unwrap_err()
                .contains("Maximum time step"),
            "{bad}"
        );
    }
    settings.max_step = Some("5p".into());
    assert!(settings.request().is_ok());
    settings.start_display = "1p".into();
    // Even though stop / ceiling still fits, rounding each reporting
    // interval up to an integer step now costs one extra startup step.
    assert!(settings.request().unwrap_err().contains("one million"));
    settings.start_display = "4.999u".into();
    settings.max_step = Some("1u".into());
    assert!(settings.request().unwrap_err().contains("one million"));
}

#[test]
fn temperature_grids_are_distinct_even_across_changes_in_floating_point_spacing() {
    let settings = |start: &str, end: &str, points: &str| super::TemperatureSettings {
        start: start.into(),
        end: end.into(),
        points: points.into(),
    };
    for (start, end, n) in [
        ("-273.15", "27", "3"),
        ("1e16", "10000000000000002", "3"),
        ("0.9999999999999991", "1.0000000000000018", "16"),
    ] {
        let args = settings(start, end, n);
        assert!(
            args.request().is_err() && args.samples().is_err(),
            "{args:?}"
        );
    }
    for (start, end, n) in [
        ("-273.149", "27", "2"),
        ("27", "100", "10"),
        ("0", "1e-12", "100000"),
    ] {
        let values = settings(start, end, n).samples().unwrap();
        assert_eq!(values.len(), n.parse::<usize>().unwrap());
        assert_eq!(values[0].to_bits(), start.parse::<f64>().unwrap().to_bits());
        assert_eq!(
            values.last().unwrap().to_bits(),
            end.parse::<f64>().unwrap().to_bits()
        );
        assert!(values.windows(2).all(|p| p[0] < p[1]));
    }
}

#[test]
fn draft_logarithmic_points_do_not_inherit_the_native_record_limit() -> Result<(), String> {
    let mut fields = AcTransferSettings {
        points: "100000".into(),
        ..AcTransferSettings::default()
    };
    assert_eq!(fields.draft_logarithmic_grid()?.len(), 100_000);
    assert!(fields.native_request().is_err());
    fields.points = "100001".into();
    assert!(fields.draft_logarithmic_grid().is_err());
    fields.points = "1".into();
    assert_eq!(fields.draft_logarithmic_grid()?, [10.0]);
    fields.points = "5".into();
    fields.start_frequency = "1".into();
    fields.end_frequency = "1.0000000000000002".into();
    assert!(fields.draft_logarithmic_grid().is_err());
    Ok(())
}
