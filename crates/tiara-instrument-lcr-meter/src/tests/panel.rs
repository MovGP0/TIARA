use super::*;

#[test]
fn keys_and_snapshot_follow_the_measurement_mode() -> Result<(), String> {
    let mut m = meter(1, "a")?;
    assert!(m.press(Control::Model).is_err());
    for function in [
        Function::Impedance,
        Function::Inductance,
        Function::Capacitance,
        Function::Resistance,
        Function::Impedance,
    ] {
        m.press(Control::Function)?;
        assert_eq!(m.settings.function, function);
    }
    m.press(Control::Model)?;
    m.press(Control::Secondary)?;
    m.press(Control::Frequency)?;
    assert_eq!(m.settings.model, Model::Parallel);
    assert_eq!(m.settings.secondary, Secondary::Dissipation);
    assert_eq!(m.settings.frequency, Frequency::Khz10);
    m.press(Control::Dcr)?;
    assert!(m.request().frequency_hz.is_none());
    m.press(Control::Reset)?;
    feed(&mut m, "R1 a 0 100", true)?;
    let snapshot = serde_json::to_value(m.panel()).map_err(|e| e.to_string())?;
    assert_eq!(snapshot["display"]["function"], "resistance");
    assert_eq!(snapshot["display"]["primary"]["value"], 100.0);
    assert_eq!(snapshot["resolution"], 0.01);
    assert!(snapshot["display"].get("range").is_none());
    assert!(snapshot["profile"].get("fixedRange").is_none());
    for key in ["range", "autoRange"] {
        assert!(serde_json::from_value::<Control>(serde_json::json!({"type":key})).is_err());
    }
    Ok(())
}

#[test]
fn automatic_calibration_and_sorting_are_atomic() -> Result<(), String> {
    let mut m = meter(1, "a")?;
    assert!(m.press(Control::Calibrate).is_err());
    feed(&mut m, "R1 a 0 100", true)?;
    m.press(Control::Calibrate)?;
    assert_eq!(m.panel().prompt, Some(Standard::Open));
    m.press(Control::Capture)?;
    assert!(m.press(Control::Frequency).is_err());
    assert_eq!(m.panel().prompt, Some(Standard::Short));
    m.press(Control::Capture)?;
    assert!(m.panel().calibrated);
    feed(&mut m, "R1 a 0 100", true)?;
    m.press(Control::User {
        number: 16,
        limits: Limits {
            low: 9999,
            high: 10000,
        },
    })?;
    assert_eq!(m.panel().verdict, Some(Verdict::Go));
    let before = m.profile();
    assert!(
        m.press(Control::User {
            number: 16,
            limits: Limits { low: 2, high: 1 }
        })
        .is_err()
    );
    assert_eq!(before, m.profile());
    assert_eq!(m.panel().verdict, Some(Verdict::Go));
    m.press(Control::Frequency)?;
    assert!(!m.panel().calibrated);
    assert!(m.panel().resolution.is_none());
    Ok(())
}

#[test]
fn held_and_recorded_snapshots_only_refresh_on_stable_results() -> Result<(), String> {
    let mut m = meter(1, "a")?;
    let first = feed(&mut m, "R1 a 0 100", true)?;
    m.press(Control::Hold)?;
    m.press(Control::Hold)?;
    assert!(m.panel().pending);
    feed(&mut m, "R1 a 0 150", false)?;
    assert_eq!(m.panel().display, Some(first));
    assert!(m.panel().pending);
    feed(&mut m, "R1 a 0 120", true)?;
    assert_eq!(m.panel().hold, "frozen");
    assert!(!m.panel().pending);
    m.press(Control::Release)?;
    m.press(Control::Record)?;
    feed(&mut m, "R1 a 0 120", false)?;
    assert!(m.panel().pending);
    feed(&mut m, "R1 a 0 120", true)?;
    assert!(!m.panel().pending);
    feed(&mut m, "R1 a 0 150", false)?;
    assert_eq!(m.panel().samples, 1);
    m.press(Control::Record)?;
    assert_eq!(m.panel().recording, Some(RecordView::Minimum));
    Ok(())
}
