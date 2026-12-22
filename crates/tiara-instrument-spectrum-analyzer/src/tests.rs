use super::*;
use std::f64::consts::TAU;
use tiara_circuit::spice_netlist::Netlist;
use tiara_simulation::instrument::{ChannelId, CircuitId, Clock, InstrumentId};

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
