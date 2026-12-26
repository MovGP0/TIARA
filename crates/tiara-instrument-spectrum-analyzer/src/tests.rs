use super::*;
use std::f64::consts::TAU;
use tiara_circuit::spice_netlist::Netlist;
use tiara_simulation::instrument::{ChannelId, CircuitId, Clock, InstrumentId};

mod measurement;
mod traces;
mod zero_span;

const CIRCUIT: CircuitId = CircuitId(4);
fn port(instance: u64, channel: u16, node: &str) -> Result<Connection, String> {
    CIRCUIT.connect(
        ChannelId {
            instrument: InstrumentId {
                circuit: CIRCUIT,
                instance,
            },
            channel,
        },
        Port::Terminals([Some(node.into()), Some("0".into())]),
    )
}

fn tones(receiver: &Analyzer, first: u64, ratio: f64) -> Result<Vec<Frame>, String> {
    let mut clock = Clock::new(CIRCUIT);
    (0..SAMPLES)
        .map(|n| {
            let phase = TAU * f64::from(n) / f64::from(SAMPLES);
            let sample = (64.0 * phase)
                .sin()
                .mul_add(1.0, 0.5 * (128.0 * phase).sin());
            clock.capture(
                first + u64::from(n) * 1_000_000,
                [(receiver.connection(), Sample::Volts(ratio * sample))],
            )
        })
        .collect()
}

fn close(got: f64, want: f64) {
    assert!((got - want).abs() < 1e-8, "{got} vs {want}");
}

#[test]
fn calibrated_tones_and_markers_keep_peak_power_after_attenuation() -> Result<(), String> {
    for impedance_ohms in [50.0, 75.0] {
        let mut receiver = Analyzer::new(port(1, 1, "a")?)?;
        receiver.configure(Settings {
            stop_hz: 200e3,
            rbw_hz: 1e6 / 1024.0,
            vbw_hz: 1000.0,
            markers_hz: [62_500.0, 125_000.0],
            impedance_ohms,
            attenuation_db: 20.0,
            trace: TraceMode::MaxHold,
            ..Settings::default()
        })?;
        let frames = tones(&receiver, 0, 1.0)?;
        receiver.update(&frames)?;
        let trace = receiver.trace().ok_or("Missing spectrum")?.clone();
        close(trace.resolution_hz, 1e6 / 1024.0);
        close(trace.peak.frequency_hz, 62500.0);
        close(
            trace.peak.dbm.ok_or("Missing power")?,
            10.0 * (500.0 / impedance_ohms).log10(),
        );
        close(trace.delta_hz, 62500.0);
        close(
            trace.delta_db.ok_or("Missing delta")?,
            20.0 * 0.5_f64.log10(),
        );
        assert!(receiver.update(&frames).is_err());
        receiver.update(&tones(&receiver, 2_000_000_000, 0.1)?)?;
        assert_eq!(
            receiver.trace().ok_or("Missing held peak")?.peak,
            trace.peak
        );
        receiver.reset();
        assert!(receiver.trace().is_none());
    }
    Ok(())
}

#[test]
fn wrong_sample_rate_cannot_move_a_held_tone_or_change_video_power() -> Result<(), String> {
    let rbw_hz = 1e6 / 1024.0;
    for mode in [TraceMode::MaxHold, TraceMode::Live] {
        let mut receiver = Analyzer::new(port(1, 1, "in")?)?;
        receiver.configure(Settings {
            stop_hz: 200e3,
            rbw_hz,
            vbw_hz: rbw_hz / 2.0,
            trace: mode,
            ..Settings::default()
        })?;
        let tone = |first, interval, cycles: f64| {
            let mut clock = Clock::new(CIRCUIT);
            (0..SAMPLES)
                .map(|n| {
                    let volts = (TAU * cycles * f64::from(n) / f64::from(SAMPLES)).sin();
                    clock.capture(
                        first + u64::from(n) * interval,
                        [(receiver.connection(), Sample::Volts(volts))],
                    )
                })
                .collect::<Result<Vec<_>, _>>()
        };
        let baseline = tone(0, 1_000_000, 64.0)?;
        let shifted = tone(2_000_000_000, 500_000, 63.0)?;
        let silent = tone(2_000_000_000, 1_000_000, 0.0)?;
        receiver.update(&baseline)?;
        let saved = receiver.trace().ok_or("Missing calibrated tone")?.clone();
        let watts = 1.0 / (2.0 * 50.0_f64);
        close(saved.peak.frequency_hz, 64.0 * rbw_hz);
        close(
            saved.peak.dbm.ok_or("Missing tone power")?,
            10.0 * (watts * 1000.0).log10(),
        );
        assert!(
            saved
                .bins
                .windows(2)
                .all(|p| p[0].frequency_hz < p[1].frequency_hz)
        );
        assert!(receiver.update(&shifted).is_err());
        assert_eq!(receiver.trace(), Some(&saved));
        receiver.update(&silent)?;
        let after = receiver.trace().ok_or("Missing filtered tone")?.peak;
        let power = if mode == TraceMode::MaxHold {
            watts
        } else {
            watts / 2.0
        };
        close(after.frequency_hz, saved.peak.frequency_hz);
        close(
            after.dbm.ok_or("Missing power")?,
            10.0 * (power * 1000.0).log10(),
        );
    }
    Ok(())
}

#[test]
fn tracking_generator_measures_a_loaded_rc_low_pass() -> Result<(), String> {
    let mut analyzer = Analyzer::new(port(1, 1, "out")?)?;
    let source = port(1, 2, "input")?;
    let settings = Settings {
        tracking: true,
        start_hz: 1000.0,
        stop_hz: 1e6,
        ..Settings::default()
    };
    analyzer.configure(settings)?;
    let mut deck = Netlist {
        lines: vec!["R1 input out 100".into(), "C1 out 0 1u".into()],
        ..Netlist::default()
    };
    analyzer.tracking(&deck, &source)?;
    let trace = analyzer.trace().ok_or("Missing tracking trace")?;
    close(trace.bins[0].frequency_hz, settings.start_hz);
    close(trace.bins[255].frequency_hz, settings.stop_hz);
    for bin in &trace.bins {
        let omega = TAU * bin.frequency_hz;
        let ratio = 2.0 / 4.0_f64.hypot(150.0 * omega * 1e-6);
        close(
            bin.dbm.ok_or("Missing response")?,
            20.0_f64.mul_add(ratio.log10(), settings.tracking_dbm),
        );
    }
    deck.lines.push("Vbad input 0 1".into());
    assert!(analyzer.tracking(&deck, &source).is_err());
    Ok(())
}

#[test]
fn invalid_bandwidth_and_foreign_samples_are_rejected() -> Result<(), String> {
    let mut a = Analyzer::new(port(1, 1, "out")?)?;
    let b = Analyzer::new(port(2, 1, "out")?)?;
    let invalid = Settings {
        rbw_hz: 1.0,
        ..Settings::default()
    };
    assert!(a.configure(invalid).is_err());
    assert_eq!(a.settings(), b.settings());
    let ticks = a.settings().ticks(None)?;
    assert_eq!(ticks.len(), SAMPLES as usize);
    assert!(a.settings().ticks(Some(LAST_TICK)).is_err());
    a.configure(Settings {
        stop_hz: 100e3,
        rbw_hz: 1e6 / 1024.0,
        ..Settings::default()
    })?;
    assert!(a.update(&tones(&b, 0, 1.0)?).is_err());
    assert!(a.trace().is_none());
    let serialized = serde_json::to_value(a.settings()).map_err(|why| why.to_string())?;
    assert_eq!(serialized["trace"], "live");
    Ok(())
}

#[test]
fn tracking_reference_survives_repatch_and_preserves_absolute_power() -> Result<(), String> {
    let source = port(1, 2, "input")?;
    let mut analyzer = Analyzer::new(port(1, 1, "input")?)?;
    let settings = Settings {
        tracking: true,
        start_hz: 1000.0,
        ..Settings::default()
    };
    analyzer.configure(settings)?;
    let through = Netlist {
        lines: vec!["R1 input 0 1e15".into()],
        ..Netlist::default()
    };
    analyzer.tracking(&through, &source)?;
    assert!(analyzer.normalize(true).is_err());
    analyzer.store_reference()?;
    analyzer.normalize(true)?;
    let flat = analyzer.normalized_trace()?;
    for bin in flat.bins {
        close(bin.dbm.ok_or("Missing normalized through")?, 0.0);
    }
    analyzer.reconnect(port(1, 1, "out")?)?;
    assert!(analyzer.has_reference() && analyzer.normalizing());
    assert!(analyzer.trace().is_none());
    let pad = Netlist {
        lines: vec!["R1 input out 100".into()],
        ..Netlist::default()
    };
    analyzer.tracking(&pad, &source)?;
    let raw = analyzer.trace().cloned().ok_or("Missing pad trace")?;
    let loss = 20.0 * (100.0_f64 / (50.0 + 100.0 + 50.0)).log10();
    let normalized = analyzer.normalized_trace()?;
    for marker in normalized.markers {
        close(marker.dbm.ok_or("Missing marker")?, loss);
    }
    close(normalized.peak.dbm.ok_or("Missing peak")?, loss);
    analyzer.normalize(false)?;
    assert_eq!(analyzer.trace(), Some(&raw));
    close(
        raw.peak.dbm.ok_or("Missing raw peak")?,
        settings.tracking_dbm + loss,
    );
    analyzer.configure(Settings {
        start_hz: 2000.0,
        ..settings
    })?;
    analyzer.tracking(&pad, &source)?;
    assert!(analyzer.normalize(true).is_err_and(|e| e.contains("grid")));
    analyzer.store_reference()?;
    analyzer.reference.as_mut().ok_or("Missing through")?[2].dbm = None;
    assert!(
        analyzer
            .normalize(true)
            .is_err_and(|e| e.contains("Missing tracking reference"))
    );
    Ok(())
}

#[test]
fn stopped_marker_bank_inspects_asymmetric_crossings_and_ranks_eligible_peaks() -> Result<(), String>
{
    let mut analyzer = Analyzer::new(port(1, 1, "input")?)?;
    let levels = [
        -80.0, -6.0, -42.0, -4.0, 0.0, -2.0, -8.0, -40.0, -9.0, -40.0, -1.0, -50.0,
    ];
    let bins = (1..)
        .zip(levels)
        .map(|(i, dbm)| Bin {
            frequency_hz: f64::from(i) * 1000.0,
            dbm: Some(dbm),
        })
        .collect();
    analyzer.configure(Settings {
        markers_hz: [5000.0, 6000.0],
        ..Settings::default()
    })?;
    analyzer.traces.slots[0] = Some(Trace::from_bins(
        bins,
        1000.0,
        analyzer.settings.markers_hz,
    )?);
    let sweep = analyzer.trace().cloned().ok_or("Missing trace")?;
    let width = sweep.bandwidth(-3.0).ok_or("Expected two crossings")?;
    close(width.left_hz, 4250.0);
    close(width.right_hz, 6000.0 + 1000.0 / 6.0);
    close(width.width_hz, width.right_hz - width.left_hz);
    assert!(sweep.bandwidth(-60.0).is_none());
    assert!(sweep.bandwidth(3.0).is_none());
    for (pair, search, expected) in [
        (2, Search::Left, 2000.0),
        (3, Search::Right, 9000.0),
        (4, Search::Next, 11000.0),
    ] {
        analyzer.select_pair(1)?;
        analyzer.select_pair(pair)?;
        analyzer.search_peak(search)?;
        close(analyzer.settings.markers_hz[0], expected);
    }
    for (pair, expected) in [(1, 5000.0), (2, 2000.0), (3, 9000.0), (4, 11000.0)] {
        analyzer.select_pair(pair)?;
        close(analyzer.settings.markers_hz[0], expected);
    }
    assert!(analyzer.select_pair(5).is_err());
    assert!(analyzer.search_peak(Search::Right).is_err());
    analyzer.set_limits(Limits {
        threshold: -5.0,
        ..Limits::default()
    })?;
    analyzer.search_peak(Search::Left)?;
    close(analyzer.settings.markers_hz[0], 5000.0);
    analyzer.set_limits(Limits {
        excursion_db: 50.0,
        ..Limits::default()
    })?;
    assert!(analyzer.search_peak(Search::Right).is_err());
    assert_eq!(analyzer.trace(), Some(&sweep));
    assert!(analyzer.last_ps.is_none());
    Ok(())
}

#[test]
fn tracking_power_ramp_is_calibrated_and_display_offset_does_not_drive_the_source()
-> Result<(), String> {
    let source = port(1, 2, "input")?;
    let mut analyzer = Analyzer::new(port(1, 1, "input")?)?;
    let settings = Settings {
        tracking: true,
        start_hz: 1000.0,
        tracking_dbm: -20.0,
        power_sweep: true,
        power_range_db: 20.0,
        ..Settings::default()
    };
    let through = Netlist {
        lines: vec!["R1 input 0 1e15".into()],
        ..Netlist::default()
    };
    analyzer.configure(settings)?;
    analyzer.tracking(&through, &source)?;
    let raw = analyzer.trace().cloned().ok_or("Missing ramp")?;
    for (index, bin) in (0..).zip(&raw.bins) {
        close(
            bin.dbm.ok_or("Missing ramp bin")?,
            -20.0 + f64::from(index) * 20.0 / 255.0,
        );
    }
    let offset = Settings {
        tracking_offset_db: 12.0,
        ..settings
    };
    analyzer.configure(offset)?;
    assert_eq!(analyzer.trace(), Some(&raw));
    analyzer.tracking(&through, &source)?;
    assert_eq!(analyzer.trace(), Some(&raw));
    assert!(
        analyzer
            .configure(Settings {
                tracking_dbm: -19.0,
                ..settings
            })
            .is_err()
    );
    assert!(
        analyzer
            .configure(Settings {
                tracking_offset_db: -201.0,
                ..settings
            })
            .is_err()
    );
    analyzer.configure(Settings {
        power_sweep: false,
        ..offset
    })?;
    analyzer.tracking(&through, &source)?;
    for bin in &analyzer.trace().ok_or("Missing flat sweep")?.bins {
        close(bin.dbm.ok_or("Missing level")?, -20.0);
    }
    Ok(())
}

#[test]
fn detectors_distinguish_alternating_extrema_mean_voltage_and_power() -> Result<(), String> {
    let points = (0..512)
        .map(|i| (f64::from(i), if i % 2 == 0 { 0.01 } else { 0.07 }))
        .collect::<Vec<_>>();
    let mut analyzer = Analyzer::new(port(1, 1, "input")?)?;
    for (detector, expected) in [
        (Detector::NegativePeak, [0.01; 2]),
        (Detector::Normal, [0.07, 0.01]),
        (Detector::VoltageAverage, [0.04; 2]),
        (Detector::Rms, [0.05; 2]),
    ] {
        analyzer.configure(Settings {
            detector,
            ..Settings::default()
        })?;
        analyzer.publish(&points, 1.0)?;
        let bins = &analyzer.trace().ok_or("Missing detector trace")?.bins;
        for (index, bin) in bins.iter().enumerate() {
            let volts: f64 = expected[index % 2];
            close(
                bin.dbm.ok_or("Missing detector bin")?,
                10.0 * (1000.0 * volts * volts / 50.0).log10(),
            );
        }
    }
    Ok(())
}

#[test]
fn sweep_limits_interpolate_fail_closed_and_count_only_acquisitions_per_device()
-> Result<(), String> {
    let mut analyzer = Analyzer::new(port(1, 1, "input")?)?;
    let mask = Mask {
        upper: Boundary {
            enabled: true,
            points: vec![[100.0, -10.0], [300.0, -20.0]],
        },
        lower: Boundary {
            enabled: true,
            points: vec![[100.0, -25.0]],
        },
    };
    analyzer.set_mask(mask.clone())?;
    let mut other = analyzer.clone();
    let sweep = |a: &mut Analyzer, level: f64| {
        let rms = (50.0 * 10.0_f64.powf((level - 30.0) / 10.0)).sqrt();
        a.publish(&[(200.0, rms)], 1.0)
    };
    sweep(&mut analyzer, -19.0)?;
    sweep(&mut analyzer, -14.0)?;
    assert!(
        analyzer
            .statistics()
            .failure
            .as_ref()
            .is_some_and(|s| s.contains("Above upper"))
    );
    sweep(&mut analyzer, -26.0)?;
    assert!(
        analyzer
            .statistics()
            .failure
            .as_ref()
            .is_some_and(|s| s.contains("Below lower"))
    );
    analyzer.publish(&[(200.0, 0.0)], 1.0)?;
    assert!(
        analyzer
            .statistics()
            .failure
            .as_ref()
            .is_some_and(|s| s.contains("No finite"))
    );
    analyzer.select_pair(2)?;
    assert_eq!(
        (analyzer.statistics().passed, analyzer.statistics().sweeps),
        (1, 4)
    );
    let mut invalid = mask.clone();
    invalid.upper.points.reverse();
    assert!(analyzer.set_mask(invalid).is_err());
    assert_eq!(analyzer.mask(), &mask);
    sweep(&mut other, -19.0)?;
    analyzer.clear_statistics();
    assert_eq!(analyzer.statistics().sweeps, 0);
    assert_eq!(other.statistics().passed, 1);
    let mut lower_only = mask.clone();
    lower_only.upper.enabled = false;
    analyzer.set_mask(lower_only)?;
    sweep(&mut analyzer, 0.0)?;
    assert_eq!(analyzer.statistics().passed, 1);
    let mut upper_only = mask;
    upper_only.lower.enabled = false;
    analyzer.set_mask(upper_only)?;
    sweep(&mut analyzer, -60.0)?;
    assert_eq!(analyzer.statistics().passed, 1);
    Ok(())
}
