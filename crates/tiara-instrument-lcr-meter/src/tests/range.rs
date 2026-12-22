use super::*;

fn phasor(angle: f64, magnitude: f64) -> Result<Measurement, String> {
    let (sin, cos) = angle.to_radians().sin_cos();
    Ok(Measurement::from_components(
        cos * magnitude,
        sin * magnitude,
        Some(Frequency::Khz1),
    )?)
}

#[test]
fn identification_includes_both_thresholds_and_sets_the_secondary_function() -> Result<(), String> {
    let mut device = meter(1, "a")?;
    assert_eq!(device.threshold(), 10);
    for angle in [5, 10, 45] {
        device.set_threshold(angle)?;
        for sign in [-1.0, 1.0] {
            for offset in [-0.001, 0.0, 0.001] {
                let display =
                    device.display_measurement(phasor(sign * (f64::from(angle) + offset), 100.0)?);
                let expected = if offset < 0.0 {
                    (Function::Resistance, Secondary::Phase)
                } else if sign > 0.0 {
                    (Function::Inductance, Secondary::Quality)
                } else {
                    (Function::Capacitance, Secondary::Dissipation)
                };
                assert_eq!(
                    (display.function, display.secondary.ok_or("secondary")?.0),
                    expected
                );
            }
        }
    }
    assert!(device.set_threshold(4).is_err());
    assert!(device.set_threshold(46).is_err());
    assert_eq!(device.threshold(), 45);
    Ok(())
}

#[test]
fn auto_model_depends_on_range_direction_and_retains_it_on_a_plateau() -> Result<(), String> {
    let mut device = meter(1, "a")?;
    for (angle, moderate, large, up, down) in [
        (0.0, 100.0, 100_000.0, Model::Series, Model::Parallel),
        (
            90.0,
            TAU * 10.0,
            TAU * 5000.0,
            Model::Series,
            Model::Parallel,
        ),
        (
            -90.0,
            1.0 / (TAU * 1e-4),
            1.0 / (TAU * 0.01),
            Model::Parallel,
            Model::Series,
        ),
    ] {
        let middle = phasor(angle, moderate)?;
        let first = device.display_measurement(middle);
        assert_eq!(first.model, up);
        device.display_measurement(phasor(angle, large)?);
        let back = device.display_measurement(middle);
        assert_eq!(back.range, first.range);
        assert_eq!(back.model, down);
        assert_eq!(device.display_measurement(middle), back);
    }
    Ok(())
}

#[test]
fn frequency_dependent_count_resolution_changes_automatically() -> Result<(), String> {
    let mut device = meter(1, "a")?;
    for (function, counts) in [
        (Function::Resistance, [9, 9, 9, 8, 6]),
        (Function::Dcr, [9; 5]),
        (Function::Capacitance, [8, 8, 8, 8, 7]),
        (Function::Inductance, [7, 7, 8, 8, 7]),
    ] {
        for (freq, count) in Frequency::ALL.into_iter().zip(counts) {
            assert_eq!(Range::available(function, freq).count(), count);
        }
    }
    let pf = Range::available(Function::Capacitance, Frequency::Khz10)
        .next()
        .ok_or("20 pF")?;
    check(pf.resolution(), 1e-15);
    device.configure(Settings {
        function: Function::Capacitance,
        frequency: Frequency::Khz10,
        ..Settings::default()
    });
    let request = device.request();
    for (card, counts) in [("C1 a 0 19.999p", Some(19_999)), ("C1 a 0 20p", Some(2000))] {
        let result =
            solve(std::slice::from_ref(&request), &[card]).map_err(|why| format!("{why:?}"))?;
        let display = device.update(&request, &result)?;
        assert_eq!(display.counts(), counts);
    }
    let high = Range::available(Function::Resistance, Frequency::Khz1)
        .last()
        .ok_or("200 MOhm")?;
    check(high.maximum(), 199_990_000.0);
    device.configure(Settings {
        function: Function::Resistance,
        frequency: Frequency::Khz10,
        ..Settings::default()
    });
    assert!(
        device
            .display_measurement(phasor(0.0, high.maximum())?)
            .range
            .is_none()
    );
    Ok(())
}

#[test]
fn readouts_keep_esr_dcr_open_short_and_unavailable_distinct() -> Result<(), String> {
    let mut device = meter(1, "a")?;
    device.configure(Settings {
        function: Function::Esr,
        model: Model::Parallel,
        ..Settings::default()
    });
    let display = device.display_measurement(phasor(60.0, 200.0)?);
    assert_eq!(display.model, Model::Series);
    let Value::Number(esr) = display.primary else {
        return Err("Missing ESR".into());
    };
    check(esr, 100.0);
    let high_esr = phasor(0.0, 200_000.0)?;
    assert_eq!(
        device.display_measurement(high_esr).primary,
        Value::Number(200_000.0)
    );
    device.configure(Settings {
        function: Function::Inductance,
        ..Settings::default()
    });
    assert_eq!(
        device.display_measurement(phasor(-30.0, 100.0)?).primary,
        Value::Unavailable
    );
    device.configure(Settings {
        function: Function::Dcr,
        ..Settings::default()
    });
    let dc = device.display_measurement(Measurement::DcOhms(1.0));
    assert!(dc.secondary.is_none());
    assert_eq!(
        device.display_measurement(Measurement::Open).primary,
        Value::Open
    );
    assert_eq!(
        device.display_measurement(Measurement::Short).primary,
        Value::Short
    );
    Ok(())
}

#[test]
fn automatic_readings_outside_count_scales_keep_si_values_and_hold() -> Result<(), String> {
    let mut device = meter(1, "a")?;
    for (function, measurement, expected) in [
        (Function::Dcr, Measurement::DcOhms(1e-18), 1e-18),
        (Function::Dcr, Measurement::DcOhms(1e18), 1e18),
        (Function::Resistance, phasor(0.0, 1e-18)?, 1e-18),
        (Function::Impedance, phasor(0.0, 1e18)?, 1e18),
        (Function::Inductance, phasor(90.0, TAU * 1e-12)?, 1e-15),
        (
            Function::Capacitance,
            phasor(-90.0, 1.0 / (TAU * 1e-15))?,
            1e-18,
        ),
    ] {
        device.configure(Settings {
            function,
            ..Settings::default()
        });
        let first = device.display_measurement(measurement);
        let Value::Number(number) = first.primary else {
            return Err(format!("Missing {function:?} reading"));
        };
        check(number / expected, 1.0);
        assert!(first.range.is_none());
        assert!(device.panel().resolution.is_none());
        device.press_hold()?;
        device.display_measurement(Measurement::Short);
        assert_eq!(device.panel().display, Some(first));
        device.press_tolerance()?;
        assert_eq!(device.verdict(), Some(Verdict::Go));
        let resolution = device
            .panel()
            .resolution
            .ok_or("Missing precision reference")?;
        device.display_measurement(measurement);
        assert_eq!(device.panel().resolution, Some(resolution));
        assert_eq!(device.verdict(), Some(Verdict::Go));
    }
    Ok(())
}

#[test]
fn automatic_quality_keeps_finite_ratios_above_the_manual_limit() -> Result<(), String> {
    let mut device = meter(1, "a")?;
    let high_q = Measurement::from_components(1.0, 1e6, Some(Frequency::Khz1))?;
    let reading = device.display_measurement(high_q);
    assert_eq!(
        reading.secondary,
        Some((Secondary::Quality, Value::Number(1e6)))
    );
    Ok(())
}
