use super::*;

#[test]
fn recording_and_limits_share_one_precision_beyond_nominal_scales() -> Result<(), String> {
    for scale in [1e-12, 1e12] {
        let mut device = meter(1, "a")?;
        device.press(Control::Dcr)?;
        let card = |factor: f64| format!("R1 a 0 {:e}", factor * scale);
        feed(&mut device, &card(1.25), true)?;
        assert!(device.panel().resolution.is_none());
        device.start_recording()?;
        let resolution = device.panel().resolution.ok_or("missing precision")?;
        check(resolution / scale, 1e-3);
        feed(&mut device, &card(0.75), true)?;
        feed(&mut device, &card(3.0), false)?;
        feed(&mut device, &card(1.25), true)?;
        assert_eq!(device.panel().samples, 2);
        for expected in [1.25, 0.75, 1.0, 1.25] {
            let Value::Number(value) = device.display().ok_or("no display")?.primary else {
                return Err("Missing recording statistic".into());
            };
            check(value / scale, expected);
            assert_eq!(device.panel().resolution, Some(resolution));
            device.cycle_recording();
        }
        device.start_limits(LimitSet::Factory(1))?;
        for (factor, expected) in [
            (0.899, Verdict::Low),
            (0.9, Verdict::Go),
            (1.0, Verdict::Go),
            (1.001, Verdict::High),
        ] {
            feed(&mut device, &card(factor), true)?;
            assert_eq!(device.verdict(), Some(expected));
        }
    }
    Ok(())
}

#[test]
fn hold_waits_for_one_stable_update_and_tracks_live_input_on_release() -> Result<(), String> {
    let mut device = meter(1, "a")?;
    let mut other = meter(2, "a")?;
    assert!(device.press_hold().is_err());
    let first = feed(&mut device, "R1 a 0 100", true)?;
    device.press_hold()?;
    assert_eq!(feed(&mut device, "R1 a 0 110", true)?, first);
    device.press_hold()?;
    assert_eq!(feed(&mut device, "R1 a 0 120", false)?, first);
    assert_eq!(device.hold(), Hold::Waiting(first));
    let second = feed(&mut device, "R1 a 0 130", true)?;
    assert_eq!(second.primary, Value::Number(130.0));
    assert_eq!(device.hold(), Hold::Frozen(second));
    assert_eq!(feed(&mut device, "R1 a 0 140", true)?, second);
    assert_eq!(
        feed(&mut other, "R1 a 0 150", true)?.primary,
        Value::Number(150.0)
    );
    device.release_hold();
    assert_eq!(
        device.display().ok_or("display")?.primary,
        Value::Number(140.0)
    );
    Ok(())
}

#[test]
fn recording_locks_the_scale_and_excludes_unstable_or_overloaded_readings() -> Result<(), String> {
    let mut device = meter(1, "a")?;
    let previous = feed(&mut device, "R1 a 0 100", true)?;
    device.start_recording()?;
    assert_eq!(device.fixed, previous.range);
    for (card, stable) in [
        ("R1 a 0 120", true),
        ("R1 a 0 199", false),
        ("R1 a 0 300", true),
        ("R1 a 0 90", true),
        ("R1 a 0 105", true),
    ] {
        feed(&mut device, card, stable)?;
    }
    assert_eq!(device.recording().ok_or("rec")?.samples(), 3);
    for value in [120.0, 90.0, 105.0, 105.0, 120.0] {
        let Value::Number(actual) = device.display().ok_or("display")?.primary else {
            return Err("Missing recording value".into());
        };
        // Present retains the raw solver value, unlike count-based statistics.
        check(actual, value);
        device.cycle_recording();
    }
    device.stop_recording();
    assert!(device.recording().is_none());
    device.start_recording()?;
    assert_eq!(device.recording().ok_or("rec")?.samples(), 0);
    assert_eq!(
        device.display().ok_or("display")?.primary,
        Value::Unavailable
    );
    Ok(())
}

#[test]
fn capacitor_recording_accepts_exactly_fifty_counts() -> Result<(), String> {
    let mut device = meter(1, "a")?;
    device.configure(Settings {
        function: Function::Capacitance,
        ..Settings::default()
    });
    feed(&mut device, "C1 a 0 1p", true)?;
    device.start_recording()?;
    let low = feed(&mut device, "C1 a 0 0.49p", true)?;
    assert_eq!(low.primary, Value::Unavailable);
    let at = feed(&mut device, "C1 a 0 0.5p", true)?;
    assert_eq!(at.counts(), Some(50));
    assert_eq!(device.recording().ok_or("rec")?.samples(), 1);
    Ok(())
}
