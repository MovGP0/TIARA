use super::*;
use std::f64::consts::SQRT_2;

#[test]
fn power_intervals_measure_untapered_burst_edges_and_reinterpret_resistance() -> Result<(), String>
{
    let mut device = analyzer(1)?;
    let mut settings = Settings {
        samples: 64,
        fft_size: 16,
        window: Window::Hann,
        impedance_ohms: 100.0,
        ..Settings::default()
    };
    device.configure(settings)?;
    let input = frames(&device, |i| if (16..48).contains(&i) { 2.0 } else { 0.0 })?;
    device.update(&input)?;
    let before = device.csv()?;
    let view = device.inspection();
    assert_eq!(view.power.len(), 7);
    let expected = [0.0, 0.02, 0.04, 0.04, 0.04, 0.02, 0.0];
    for (i, watts) in expected.into_iter().enumerate() {
        let row = &view.history[i];
        let power = &view.power[i];
        assert_eq!(power.at_ps, row.at_ps);
        assert_eq!(row.duration_ps, 16_000_000);
        assert_eq!(power.at_ps, (7 - i as u64) * 8_000_000);
        assert!((power.watts.ok_or("Missing watts")? - watts).abs() < 1e-12);
        let energy = power.joules.ok_or("Missing energy")?;
        assert!(16e-6_f64.mul_add(-watts, energy).abs() < 1e-16);
    }
    assert_eq!(view.power[0].dbm, None);
    device.inspect(Inspect::TimePs(24_000_000))?;
    let selected = device.inspection();
    assert_eq!(selected.selected, 5);
    let expected_dbm = 10.0 * 40_f64.log10();
    assert!((selected.power[4].dbm.ok_or("Missing dBm")? - expected_dbm).abs() < 1e-10);
    for invalid in [0.0, -50.0, f64::INFINITY, f64::NAN] {
        assert!(
            device
                .configure(Settings {
                    impedance_ohms: invalid,
                    ..settings
                })
                .is_err()
        );
    }
    settings.impedance_ohms = 50.0;
    device.configure(settings)?;
    let revised = device.inspection();
    assert_eq!(revised.history, selected.history);
    assert_eq!(revised.selected, selected.selected);
    assert!((revised.power[4].watts.ok_or("Missing revised power")? - 0.08).abs() < 1e-12);
    assert_eq!(device.csv()?, before);
    Ok(())
}

fn tone(bin: f64, n: u32, length: u32) -> f64 {
    SQRT_2 * (TAU * bin * f64::from(n) / f64::from(length)).cos()
}

fn spectrum(window: Window, bins: &[f64]) -> Result<Row, String> {
    let settings = Settings {
        window,
        fft_size: 256,
        ..Settings::default()
    };
    let samples: Vec<_> = (0..256)
        .map(|i| bins.iter().map(|&bin| tone(bin, i, 256)).sum())
        .collect();
    settings.plan()?.row(&samples, 0)
}

#[test]
fn calibrated_windows_preserve_rms_and_distinguish_resolution_from_bin_spacing()
-> Result<(), String> {
    for window in [
        Window::Rectangular,
        Window::Hann,
        Window::Gaussian,
        Window::FlatTop,
        Window::Kaiser,
        Window::BlackmanHarris,
    ] {
        let row = spectrum(window, &[64.0])?;
        assert!((row.rms_volts[64] - 1.0).abs() < 1e-5, "{window:?}");
    }
    let flat = spectrum(Window::FlatTop, &[40.5])?;
    let rect = spectrum(Window::Rectangular, &[40.5])?;
    let blackman = spectrum(Window::BlackmanHarris, &[40.5])?;
    assert!((flat.rms_volts[40] - 1.0).abs() < 0.002);
    assert!(rect.rms_volts[40] < 0.7);
    assert!(blackman.rms_volts[53] < rect.rms_volts[53] / 1000.0);
    let sharp = spectrum(Window::Rectangular, &[40.0, 42.0])?;
    assert!(
        sharp.rms_volts[40] > 0.99 && sharp.rms_volts[42] > 0.99 && sharp.rms_volts[41] < 1e-10
    );
    let wide = spectrum(Window::FlatTop, &[40.0, 42.0])?;
    assert!(wide.rms_volts[41] > 1.0);
    Ok(())
}

#[test]
fn bandwidth_presets_use_actual_clock_and_refuse_out_of_range_bands() -> Result<(), String> {
    let mut device = analyzer(1)?;
    let mut settings = Settings {
        center_hz: Some(125e3),
        span_hz: Some(62.5e3),
        rbw: Some(3),
        window: Window::Hann,
        ..Settings::default()
    };
    device.configure(settings)?;
    let band = device.band();
    assert_eq!(band.fft_size, 256);
    assert!((band.bin_hz - 1e6 / 256.0).abs() < 1e-10);
    assert!(1.5_f64.mul_add(-band.bin_hz, band.rbw_hz).abs() < 1e-9);
    assert!((band.first_hz - 93_750.0).abs() < 1e-10);
    let input = frames(&device, |n| tone(32.0, n, 256))?;
    device.update(&input)?;
    let snapshot = device.inspection();
    assert_eq!(snapshot.history[0].rms_volts.len(), 17);
    assert!((snapshot.history[0].rms_volts[8] - 1.0).abs() < 1e-10);
    for invalid in [
        Settings {
            center_hz: Some(499e3),
            ..settings
        },
        Settings {
            center_hz: Some(0.0),
            ..settings
        },
        Settings {
            window: Window::Rectangular,
            ..settings
        },
        Settings {
            span_hz: Some(0.0),
            ..settings
        },
        Settings {
            rbw: Some(7),
            ..settings
        },
    ] {
        assert!(device.configure(invalid).is_err());
    }
    assert_eq!(device.inspection().history, snapshot.history);
    settings.sample_rate_hz = 400e9; // 2.5 ps rounds up to 3 ps per sample.
    settings.span_hz = None;
    settings.center_hz = None;
    device.configure(settings)?;
    let actual = 1e12 / 3.0 / 256.0;
    assert!((device.band().bin_hz - actual).abs() < 1e-5);
    assert!(device.inspection().history.is_empty());
    Ok(())
}

fn stream(
    device: &Analyzer,
    count: u32,
    signal: impl Fn(u32) -> f64,
) -> Result<Vec<Frame>, String> {
    let mut clock = Clock::new(CIRCUIT);
    (0..count)
        .map(|i| {
            clock.capture(
                u64::from(i) * 1_000_000,
                [(device.connection(), Sample::Volts(signal(i)))],
            )
        })
        .collect()
}

#[test]
fn history_is_newest_first_and_selection_and_marker_have_independent_ownership()
-> Result<(), String> {
    let mut device = analyzer(1)?;
    let other = analyzer(2)?;
    device.configure(Settings {
        samples: 64,
        fft_size: 32,
        ..Settings::default()
    })?;
    let input = stream(&device, 64 * 24, |i| tone(4.0, i, 32))?;
    device.update(&input[..64])?;
    let latest = device.inspection();
    assert_eq!(latest.history[0].at_ps, 48_000_000);
    device.inspect(Inspect::TimePs(31_999_998))?;
    device.inspect(Inspect::MarkerBin(4))?;
    assert_eq!(device.inspection().marker_trace, 2);
    device.inspect(Inspect::Couple(false))?;
    device.inspect(Inspect::Trace(1))?;
    device.update(&input[64..128])?;
    let pinned = device.inspection();
    assert_eq!(pinned.selected, 1);
    assert_eq!(pinned.history[pinned.marker_trace - 1].at_ps, 32_000_000);
    assert!(device.inspect(Inspect::Trace(0)).is_err());
    assert!(device.inspect(Inspect::MarkerBin(17)).is_err());
    for block in input[128..].chunks(64) {
        device.update(block)?;
    }
    assert_eq!(device.inspection().history.len(), 64);
    assert_eq!(device.inspection().marker_trace, 64);
    device.inspect(Inspect::MarkerTrace(2))?;
    device.inspect(Inspect::Couple(true))?;
    assert_eq!(device.inspection().marker_trace, 1);
    assert!(other.inspection().history.is_empty() && other.inspection().density.is_empty());
    device.reset();
    assert!(device.inspection().history.is_empty());
    Ok(())
}

#[test]
fn density_tracks_bursts_fades_by_sample_time_and_clears_without_losing_traces()
-> Result<(), String> {
    let mut device = analyzer(1)?;
    let mut settings = Settings {
        samples: 32,
        fft_size: 32,
        ..Settings::default()
    };
    device.configure(settings)?;
    let input = stream(&device, 32 * 8, |n| {
        let continuous = 1.1 * tone(4.0, n, 32);
        if n / 32 % 4 == 0 {
            1.1_f64.mul_add(tone(8.0, n, 32), continuous)
        } else {
            continuous
        }
    })?;
    for block in input[..128].chunks(32) {
        device.update(block)?;
    }
    let state = device.inspection();
    let hits = |bin| {
        state
            .density
            .iter()
            .find(|c| c.bin == bin && c.bucket == 60)
            .map(|cell| cell.hits)
    };
    assert_eq!((hits(4), hits(8)), (Some(4), Some(1)));
    settings.persistence_seconds = Some(64e-6);
    device.configure(settings)?;
    assert!(device.inspection().density.is_empty());
    assert_eq!(device.inspection().history, state.history);
    device.update(&input[128..160])?;
    device.update(&input[160..192])?;
    let fading = device.inspection();
    let burst = |state: &Inspection| {
        state
            .density
            .iter()
            .find(|c| c.bin == 8 && c.bucket == 60)
            .map(|c| c.opacity)
    };
    assert!((burst(&fading).ok_or("missing burst")? - 0.5).abs() < 1e-10);
    device.update(&input[192..224])?;
    assert_eq!(burst(&device.inspection()), None);
    device.clear_density();
    assert!(device.inspection().density.is_empty());
    assert_eq!(device.inspection().history.len(), 7);
    device.configure(Settings {
        fft_size: 16,
        ..settings
    })?;
    assert!(device.inspection().history.is_empty());
    Ok(())
}

fn masked(criterion: Criterion) -> Settings {
    Settings {
        samples: 128,
        fft_size: 32,
        trigger: Trigger::Mask,
        mask: Some(Mask {
            start_hz: 125e3,
            stop_hz: 125e3,
            upper: Some([0.75; 2]),
            lower: None,
            criterion,
        }),
        ..Settings::default()
    }
}

#[test]
fn mask_waits_across_arbitrary_chunks_and_retains_only_the_matching_frame() -> Result<(), String> {
    for (criterion, expected) in [
        (Criterion::Outside, 0),
        (Criterion::Inside, 32),
        (Criterion::Enter, 32),
        (Criterion::Leave, 80),
        (Criterion::EnterLeave, 80),
        (Criterion::LeaveEnter, 128),
    ] {
        let mut device = analyzer(1)?;
        device.configure(masked(criterion))?;
        let input = stream(&device, 192, |n| {
            if (32..96).contains(&n) || n >= 128 {
                tone(4.0, n, 32)
            } else {
                tone(9.0, n, 32)
            }
        })?;
        for chunk in input.chunks(13) {
            device.update(chunk)?;
            if device.capture().is_some() {
                break;
            }
        }
        let capture = device.capture().ok_or("Missing spectral event")?;
        assert_eq!(capture.start_ps, expected * 1_000_000, "{criterion:?}");
        assert_eq!(capture.trigger_ps, Some((expected + 16) * 1_000_000));
        assert_eq!(capture.volts.len(), 32);
        assert_eq!(device.inspection().history.len(), 1);
    }
    Ok(())
}

#[test]
fn mask_gap_resets_edges_and_equality_counts_as_contact_for_either_limit() -> Result<(), String> {
    let mut device = analyzer(1)?;
    device.configure(masked(Criterion::Enter))?;
    let input = stream(&device, 160, |n| {
        if n < 64 {
            tone(9.0, n, 32)
        } else {
            tone(4.0, n, 32)
        }
    })?;
    device.update(&input[..64])?;
    assert!(device.capture().is_none());
    device.update(&input[80..])?;
    assert!(device.capture().is_none());
    for lower in [true, false] {
        let mut settings = masked(Criterion::Inside);
        let mask = settings.mask.as_mut().ok_or("missing mask")?;
        mask.upper = (!lower).then_some([0.0; 2]);
        mask.lower = lower.then_some([0.0; 2]);
        device.reset();
        device.configure(settings)?;
        device.update(&frames(&device, |_| 0.0)?)?;
        assert_eq!(device.capture().map(|capture| capture.start_ps), Some(0));
    }
    Ok(())
}
