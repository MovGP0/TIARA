use super::*;

fn read(display: &TraceDisplay, i: usize) -> Result<f64, String> {
    display.traces[i]
        .as_ref()
        .and_then(|t| t.peak.dbm)
        .ok_or_else(|| "Trace absent".into())
}

fn sample(analyzer: &mut Analyzer, milliwatts: f64) -> Result<TraceDisplay, String> {
    let rms = (milliwatts * 0.001 * analyzer.settings().impedance_ohms).sqrt();
    analyzer.publish(&[(100.0, rms)], 1.0)?;
    analyzer.trace_display()
}

#[test]
fn independent_windows_distinguish_log_and_power_averages_and_drop_the_oldest() -> Result<(), String>
{
    let mut device = Analyzer::new(port(1, 1, "r")?)?;
    device.configure(Settings {
        trace: TraceMode::MinHold,
        secondary: [TraceMode::VideoAverage, TraceMode::PowerAverage],
        averages: [100, 2, 3],
        math: TraceMath::Difference { a: 3, b: 2 },
        ..Settings::default()
    })?;
    let first = sample(&mut device, 100.0)?;
    assert_eq!(first.counts, [0, 1, 1]);
    let pair = sample(&mut device, 1.0)?;
    close(read(&pair, 0)?, 0.0);
    close(read(&pair, 1)?, 10.0);
    let mean = 10.0 * 50.5_f64.log10();
    close(read(&pair, 2)?, mean);
    close(
        pair.math.and_then(|m| m.peak.dbm).ok_or("No delta")?,
        mean - 10.0,
    );
    let third = sample(&mut device, 100.0)?;
    close(read(&third, 0)?, 0.0);
    close(read(&third, 2)?, 10.0 * 67.0_f64.log10());
    let fourth = sample(&mut device, 1.0)?;
    assert_eq!(fourth.counts, [0, 2, 3]);
    close(read(&fourth, 2)?, 10.0 * 34.0_f64.log10());
    let silent = sample(&mut device, 0.0)?;
    assert!(read(&silent, 0).is_err());
    assert!(read(&silent, 1).is_err());
    close(read(&silent, 2)?, 10.0 * (101.0_f64 / 3.0).log10());
    assert!(silent.math.and_then(|m| m.peak.dbm).is_none());
    Ok(())
}

#[test]
fn frozen_bins_survive_other_trace_changes_and_clear_with_grid_or_reference_reset()
-> Result<(), String> {
    let mut device = Analyzer::new(port(1, 1, "r")?)?;
    device.configure(Settings {
        secondary: [TraceMode::Live, TraceMode::MaxHold],
        ..Settings::default()
    })?;
    let original = sample(&mut device, 10.0)?;
    device.configure(Settings {
        secondary: [TraceMode::Freeze, TraceMode::MaxHold],
        math: TraceMath::Offset { a: 2, db: -6.0 },
        ..device.settings()
    })?;
    let low = sample(&mut device, 1.0)?;
    assert_eq!(low.traces[1], original.traces[1]);
    close(read(&low, 0)?, 0.0);
    close(read(&low, 2)?, 10.0);
    close(
        low.math.and_then(|m| m.peak.dbm).ok_or("Missing offset")?,
        4.0,
    );
    device.configure(Settings {
        trace: TraceMode::Blank,
        reference_dbm: 40.0,
        math: TraceMath::Difference { a: 2, b: 1 },
        ..device.settings()
    })?;
    let high = sample(&mut device, 100.0)?;
    assert!(device.trace().is_none());
    assert!(high.math.is_none());
    close(read(&high, 2)?, 20.0);
    assert_eq!(high.traces[1], original.traces[1]);
    device.configure(Settings {
        stop_hz: 1.5e6,
        ..device.settings()
    })?;
    let cleared = device.trace_display()?;
    assert!(cleared.traces.iter().all(Option::is_none));
    assert!(sample(&mut device, 1.0)?.traces[1].is_none());
    device.reset();
    assert!(device.trace_display()?.traces.iter().all(Option::is_none));
    Ok(())
}

#[test]
fn trace_configuration_rejects_bad_inputs_and_restores_legacy_settings() -> Result<(), String> {
    let mut device = Analyzer::new(port(1, 1, "r")?)?;
    for math in [
        TraceMath::Difference { a: 0, b: 1 },
        TraceMath::Offset { a: 1, db: 301.0 },
    ] {
        assert!(
            device
                .configure(Settings {
                    math,
                    ..device.settings()
                })
                .is_err()
        );
    }
    for count in [0, 1001] {
        assert!(
            device
                .configure(Settings {
                    averages: [1, count, 3],
                    ..device.settings()
                })
                .is_err()
        );
    }
    let mut legacy = serde_json::to_value(device.settings()).map_err(|why| why.to_string())?;
    for field in ["secondary", "averages", "math"] {
        legacy
            .as_object_mut()
            .ok_or("Missing settings")?
            .remove(field);
    }
    let restored: Settings = serde_json::from_value(legacy).map_err(|why| why.to_string())?;
    assert_eq!(restored, Settings::default());
    Ok(())
}
