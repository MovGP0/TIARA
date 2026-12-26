use super::*;

const BIN: f64 = 1e6 / 1024.0;
const ACP: Measure = Measure::Adjacent {
    width_hz: 50e3,
    adjacent_hz: 40e3,
    spacing_hz: 125e3,
};

fn receiver(detector: Detector) -> Result<Analyzer, String> {
    let mut device = Analyzer::new(port(1, 1, "input")?)?;
    device.configure(Settings {
        stop_hz: 500e3,
        rbw_hz: BIN,
        vbw_hz: 5.0,
        detector,
        attenuation_db: 30.0,
        trace: TraceMode::MaxHold,
        ..Settings::default()
    })?;
    Ok(device)
}

fn acquire(device: &mut Analyzer, first: u64, gain: f64) -> Result<(), String> {
    let mut clock = Clock::new(CIRCUIT);
    let samples = (0..SAMPLES)
        .map(|n| {
            let phase = TAU * f64::from(n) / f64::from(SAMPLES);
            let signal: f64 = [(128.0, 0.25), (256.0, 1.0), (257.0, 0.5), (388.0, 0.125)]
                .into_iter()
                .map(|(bin, amplitude)| amplitude * (phase * bin).sin())
                .sum();
            clock.capture(
                first + u64::from(n) * 1_000_000,
                [(device.connection(), Sample::Volts(signal * gain))],
            )
        })
        .collect::<Result<Vec<_>, _>>()?;
    device.update(&samples)
}

#[test]
fn four_tones_measure_linear_input_power_before_detector_video_and_hold() -> Result<(), String> {
    for detector in [
        Detector::Sample,
        Detector::NegativePeak,
        Detector::Peak,
        Detector::Rms,
    ] {
        let mut device = receiver(detector)?;
        device.set_measure(ACP)?;
        assert_eq!(device.measurement(), None);
        acquire(&mut device, 0, 1.0)?;
        let trace = device.trace().cloned();
        // A 1 V peak sine dissipates 10 mW into 50 ohms. The two main tones can
        // share a display bucket but their contributions must both count.
        let main = 10.0 * (10.0_f64 + 2.5).log10();
        let low = 10.0 * 0.625_f64.log10();
        let high = 10.0 * 0.15625_f64.log10();
        let Some(Measurement::Adjacent {
            power_dbm: Some(level),
            lower_dbm: Some(lower),
            upper_dbm: Some(upper),
            lower_dbc: Some(lower_ratio),
            upper_dbc: Some(upper_ratio),
        }) = device.measurement()
        else {
            return Err("Missing adjacent channels".into());
        };
        close(level, main);
        close(lower, low);
        close(upper, high);
        close(lower_ratio, low - main);
        close(upper_ratio, high - main);
        device.set_measure(Measure::Channel { width_hz: 50e3 })?;
        assert_eq!(trace.as_ref(), device.trace());
        for (first, loss) in [(0, 0.0), (2_000_000_000, 20.0)] {
            if first > 0 {
                acquire(&mut device, first, 0.1)?;
            }
            let Some(Measurement::Channel {
                power_dbm: Some(power),
                density_dbm_hz: Some(density),
            }) = device.measurement()
            else {
                return Err("Missing channel level".into());
            };
            close(power, main - loss);
            close(density, (-10.0_f64).mul_add(50e3_f64.log10(), main - loss));
        }
        device.reset();
        assert_eq!(device.measurement(), None);
    }
    Ok(())
}

#[test]
fn occupied_power_integrates_both_tails_and_reports_signed_center_error() -> Result<(), String> {
    let mut device = receiver(Detector::Sample)?;
    acquire(&mut device, 0, 1.0)?;
    for (percent, first, last) in [
        (99.0, 128.0, 388.0),
        (95.0, 128.0, 257.0),
        (90.0, 256.0, 257.0),
    ] {
        device.set_measure(Measure::Occupied { percent })?;
        let Some(Measurement::Occupied {
            lower_hz,
            upper_hz,
            width_hz,
            error_hz,
        }) = device.measurement()
        else {
            return Err("Missing occupied bandwidth".into());
        };
        close(lower_hz, first * BIN);
        close(upper_hz, last * BIN);
        close(width_hz, (last - first) * BIN);
        close(error_hz, (last + first) * BIN / 2.0 - 250e3);
    }
    device.set_measure(Measure::Occupied { percent: 1.0 })?;
    assert!(matches!(
        device.measurement(),
        Some(Measurement::Unresolved { .. })
    ));
    acquire(&mut device, 2_000_000_000, 0.0)?;
    assert!(matches!(
        device.measurement(),
        Some(Measurement::Unresolved { .. })
    ));
    device.set_measure(ACP)?;
    assert!(matches!(
        device.measurement(),
        Some(Measurement::Adjacent {
            power_dbm: None,
            lower_dbc: None,
            upper_dbc: None,
            ..
        })
    ));
    Ok(())
}

#[test]
fn measurement_rejects_unresolved_or_overlapping_bands_without_losing_state() -> Result<(), String>
{
    let mut device = receiver(Detector::Sample)?;
    device.set_measure(ACP)?;
    acquire(&mut device, 0, 1.0)?;
    let reading = device.measurement();
    for invalid in [
        Measure::Channel { width_hz: 1.0 },
        Measure::Channel { width_hz: 600e3 },
        Measure::Occupied { percent: 100.0 },
        Measure::Occupied { percent: 0.0 },
        Measure::Adjacent {
            width_hz: 50e3,
            adjacent_hz: 20e3,
            spacing_hz: 25e3,
        },
        Measure::Adjacent {
            width_hz: 50e3,
            adjacent_hz: 20e3,
            spacing_hz: 249e3,
        },
        Measure::Adjacent {
            width_hz: 50e3,
            adjacent_hz: 500.0,
            spacing_hz: 125e3,
        },
    ] {
        assert!(device.set_measure(invalid).is_err());
        assert_eq!(device.measure(), ACP);
        assert_eq!(device.measurement(), reading);
    }
    let narrow = Settings {
        start_hz: 499e3,
        ..device.settings()
    };
    assert!(device.configure(narrow).is_err());
    assert_eq!(device.measurement(), reading);
    device.set_measure(Measure::Off)?;
    device.configure(narrow)?;
    assert!(
        device
            .set_measure(Measure::Occupied { percent: 99.0 })
            .is_err()
    );
    device.configure(Settings {
        tracking: true,
        ..narrow
    })?;
    assert!(device.set_measure(ACP).is_err());
    assert_eq!(device.measurement(), None);
    Ok(())
}
