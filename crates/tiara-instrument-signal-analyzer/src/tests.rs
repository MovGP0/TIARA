use super::*;
mod receiver;
use std::f64::consts::TAU;
use tiara_simulation::instrument::{ChannelId, CircuitId, Clock, InstrumentId};

const CIRCUIT: CircuitId = CircuitId(5);
fn analyzer(instance: u64) -> Result<Analyzer, String> {
    let id = ChannelId {
        instrument: InstrumentId {
            circuit: CIRCUIT,
            instance,
        },
        channel: 1,
    };
    Analyzer::new(CIRCUIT.connect(id, Port::Terminals([Some("in".into()), Some("0".into())]))?)
}

fn frames(analyzer: &Analyzer, signal: impl Fn(u32) -> f64) -> Result<Vec<Frame>, String> {
    let mut clock = Clock::new(CIRCUIT);
    analyzer
        .settings()
        .ticks(None)?
        .into_iter()
        .zip(0_u32..)
        .map(|(at, i)| clock.capture(at, [(analyzer.connection(), Sample::Volts(signal(i)))]))
        .collect()
}

#[test]
fn burst_trigger_preserves_history_and_exports_exact_samples() -> Result<(), String> {
    let mut device = analyzer(1)?;
    device.configure(Settings {
        trigger: Trigger::Rising,
        level_volts: 1.0,
        samples: 64,
        fft_size: 16,
        ..Settings::default()
    })?;
    assert!(device.csv().is_err());
    let samples = frames(&device, |i| if (16..32).contains(&i) { 2.0 } else { 0.0 })?;
    device.update(&samples[..17])?;
    assert!(device.capture().is_none());
    device.update(&samples[17..])?;
    let capture = device.capture().ok_or("Missing burst")?;
    assert_eq!(capture.trigger_ps, Some(16_000_000));
    assert_eq!(capture.start_ps, 0);
    assert_eq!(capture.step_ps, 1_000_000);
    assert!((capture.mean_volts - 2.0 / 4.0).abs() < 1e-12);
    assert!((capture.rms_volts - 2.0 / 2.0).abs() < 1e-12);
    let csv = device.csv()?;
    assert_eq!(csv.lines().count(), 65);
    assert_eq!(csv.lines().nth(17), Some("16000000,2"));
    assert_eq!(csv.lines().last(), Some("63000000,0"));
    Ok(())
}

#[test]
fn chirp_energy_follows_the_instantaneous_frequency() -> Result<(), String> {
    let mut device = analyzer(1)?;
    let samples = frames(&device, |i| {
        let n = f64::from(i);
        (TAU * n * (1.0 / 32.0 + n / 8192.0)).sin()
    })?;
    device.update(&samples)?;
    let capture = device.capture().ok_or("No spectrogram")?;
    assert_eq!(capture.spectrogram.len(), 15);
    for (i, row) in capture.spectrogram.iter().enumerate() {
        let center = (i + 1) * 64;
        assert_eq!(row.at_ps, center as u64 * capture.step_ps);
        let (peak, _) = row
            .rms_volts
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .ok_or("No bins")?;
        // Phase in cycles is n/32 + n²/8192. Its derivative times the FFT
        // length is the expected instantaneous bin at the window center.
        let expected = 4 + center / 32;
        assert!(peak.abs_diff(expected) <= 2, "{peak} vs {expected}");
    }
    assert!(device.update(&samples).is_err());
    Ok(())
}

#[test]
fn invalid_rates_and_foreign_input_leave_state_unchanged() -> Result<(), String> {
    let mut device = analyzer(1)?;
    let other = analyzer(2)?;
    assert!(device.update(&frames(&other, |_| 1.0)?).is_err());
    assert!(device.reconnect(other.connection().clone()).is_err());
    for invalid in [
        Settings {
            sample_rate_hz: f64::NAN,
            ..Settings::default()
        },
        Settings {
            fft_size: 31,
            ..Settings::default()
        },
        Settings {
            samples: 2048,
            ..Settings::default()
        },
    ] {
        assert!(device.configure(invalid).is_err());
    }
    assert!(device.settings().ticks(Some(LAST_TICK)).is_err());
    assert!(device.capture().is_none());
    let json = serde_json::to_value(device.settings()).map_err(|why| why.to_string())?;
    assert_eq!(json["fftSize"], 128);
    Ok(())
}
