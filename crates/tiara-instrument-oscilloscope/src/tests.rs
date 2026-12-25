use super::*;
mod acquisition;
use std::f64::consts::{FRAC_PI_2, TAU};
use tiara_simulation::instrument::{
    ChannelId, CircuitId, Clock, InstrumentId, LAST_TICK, MAX_BATCH_FRAMES, picoseconds,
};

const CIRCUIT: CircuitId = CircuitId(7);
const DT: f64 = 4e-6;

fn probes(instance: u64) -> Result<[Connection; 4], String> {
    let instrument = InstrumentId {
        circuit: CIRCUIT,
        instance,
    };
    let [a, b, c, d] = [1, 2, 3, 4].map(|channel| {
        CIRCUIT.connect(
            ChannelId {
                instrument,
                channel,
            },
            Port::Terminals([Some(format!("out{channel}")), Some("0".into())]),
        )
    });
    Ok([a?, b?, c?, d?])
}

fn batch(
    probes: &[Connection],
    ticks: &[u64],
    signal: impl Fn(u32) -> [f64; 4],
) -> Result<Vec<Frame>, String> {
    let mut clock = Clock::new(CIRCUIT);
    ticks
        .iter()
        .zip(0_u32..)
        .map(|(&at, i)| clock.capture(at, probes.iter().zip(signal(i).map(Sample::Volts))))
        .collect()
}

fn signals(i: u32) -> [f64; 4] {
    let sine = (TAU * f64::from(i) / 100.0 - FRAC_PI_2).sin();
    let pulse = if i % 125 < 90 { 2.0 } else { 0.0 };
    [sine.mul_add(3.0, 6.0), pulse, -1.5e-9, -sine]
}

fn close(got: f64, expected: f64) {
    assert!(
        (got - expected).abs() <= 1e-12 * expected.abs().max(1.0),
        "{got} vs {expected}"
    );
}

#[test]
fn single_shot_keeps_history_and_first_eligible_falling_edge() -> Result<(), String> {
    let mut scope = Scope::new(probes(1)?)?;
    let settings = Settings {
        position_div: 1.0,
        trigger: Trigger {
            source: 1,
            slope: Slope::Falling,
            level_volts: 1.0,
            auto: true,
            ..Trigger::default()
        },
        ..Settings::default()
    };
    scope.configure(settings)?;
    let frames = batch(scope.connections(), &settings.ticks(None)?, signals)?;
    scope.single();
    scope.update(&frames[..340])?;
    scope.update(&frames[340..341])?;
    scope.update(&frames[341..540])?;
    assert_eq!(scope.mode(), Mode::Single);
    assert!(scope.capture().is_none());
    scope.update(&frames[540..])?;
    assert_eq!(scope.mode(), Mode::Stop);
    let capture = scope.capture().ok_or("missing triggered waveform")?.clone();
    // Two earlier falling edges lacked six divisions of pre-trigger data.
    close(capture.start_seconds, 40.0 * DT);
    close(
        capture.trigger_seconds.ok_or("no trigger")?,
        (f64::from(90 + 2 * 125) - 0.5) * DT,
    );
    close(capture.step_seconds, DT);
    for (i, channel) in capture.channels.iter().enumerate() {
        let trace = channel.as_ref().ok_or("missing channel")?;
        assert_eq!(trace.volts.len(), 501);
        for (sample, t) in trace.volts.iter().zip(40..) {
            close(*sample, signals(t)[i]);
        }
    }
    let sine = capture.channels[0]
        .as_ref()
        .ok_or("missing sine")?
        .measurements;
    close(sine.min_volts, 6.0 - 3.0);
    close(sine.max_volts, 6.0 + 3.0);
    close(sine.mean_volts, 6.0);
    close(sine.rms_volts, 6.0_f64.hypot(3.0 / 2.0_f64.sqrt()));
    close(sine.peak_to_peak_volts, 2.0 * 3.0);
    close(
        sine.frequency_hz.ok_or("missing frequency")?,
        1.0 / (100.0 * DT),
    );
    let pulse = capture.channels[1]
        .as_ref()
        .ok_or("missing pulse")?
        .measurements;
    close(
        pulse.frequency_hz.ok_or("no pulse frequency")?,
        1.0 / (125.0 * DT),
    );
    close(pulse.rms_volts, 2.0 * (90.0_f64 / 125.0).sqrt());
    close(pulse.mean_volts, 2.0 * 90.0 / 125.0);
    scope.update(&batch(
        scope.connections(),
        &settings.ticks(Some(4_000_000_000))?,
        |_| [0.0; 4],
    )?)?;
    assert_eq!(scope.capture(), Some(&capture));
    Ok(())
}

#[test]
fn setup_storage_and_viewport_are_independent_of_raw_data() -> Result<(), String> {
    let mut scope = Scope::new(probes(1)?)?;
    assert!(scope.store().is_err());
    assert!(scope.auto_setup().is_err());
    let ticks = scope.settings().ticks(None)?;
    scope.configure(Settings {
        trigger: Trigger {
            level_volts: 6.0,
            auto: false,
            ..scope.settings().trigger
        },
        ..scope.settings()
    })?;
    scope.update(&batch(scope.connections(), &ticks, signals)?)?;
    scope.store()?;
    let saved = scope.stored().ok_or("no reference")?.clone();
    let edge = saved.trigger_seconds.ok_or("expected rising edge")?;
    close(edge, f64::from(7 * 100 + 25) * DT);
    scope.auto_setup()?;
    let mut settings = scope.settings();
    close(settings.seconds_per_div, 3.0 * 100.0 * DT / 10.0);
    close(settings.trigger.level_volts, 6.0);
    close(settings.channels[0].offset_volts, -6.0);
    close(settings.channels[0].volts_per_div, 2.0 * 3.0 / 6.0);
    assert!(settings.cursor_readings().is_none());
    settings.cursors.enabled = true;
    settings.position_div = -1.0;
    settings.channels[0].volts_per_div = 0.25;
    settings.cursors.voltage_div = [-2.0, 3.0];
    let (times, volts) = settings.cursor_readings().ok_or("missing cursors")?;
    close(times[0], 0.0);
    close(times[1], 2.0 * settings.seconds_per_div);
    close(volts[0], 6.0 - 2.0 / 4.0);
    close(volts[1], 6.0 + 3.0 / 4.0);
    scope.configure(settings)?;
    assert_eq!(scope.capture(), Some(&saved));
    let next = settings.ticks(ticks.last().copied())?;
    scope.update(&batch(scope.connections(), &next, |_| [1e-9; 4])?)?;
    let dc = scope.capture().ok_or("missing auto sweep")?;
    assert!(dc.trigger_seconds.is_none());
    let reading = dc.channels[0]
        .as_ref()
        .ok_or("missing channel")?
        .measurements;
    close(reading.rms_volts, 1e-9);
    assert!(reading.frequency_hz.is_none());
    assert_eq!(scope.stored(), Some(&saved));
    scope.reconnect(probes(1)?)?;
    assert!(scope.capture().is_none());
    assert_eq!(scope.settings(), settings);
    assert_eq!(scope.stored(), Some(&saved));
    scope.clear_storage();
    assert!(scope.stored().is_none());
    Ok(())
}

#[test]
fn invalid_controls_and_exhausted_clock_reject_without_changes() -> Result<(), String> {
    let mut scope = Scope::new(probes(1)?)?;
    let original = scope.settings();
    for invalid in [0.0, -0.1, f64::INFINITY, f64::NAN] {
        let mut settings = original;
        settings.channels[3].volts_per_div = invalid;
        assert!(scope.configure(settings).is_err());
        assert!(
            Settings {
                seconds_per_div: invalid,
                ..original
            }
            .ticks(None)
            .is_err()
        );
    }
    let mut controls = original;
    controls.cursors.source = 4;
    assert!(scope.configure(controls).is_err());
    controls = original;
    controls.trigger.source = 4;
    assert!(scope.configure(controls).is_err());
    controls = original;
    controls.trigger.level_volts = f64::NEG_INFINITY;
    assert!(scope.configure(controls).is_err());
    controls = original;
    controls.cursors.time_div = [-5.01, 0.0];
    assert!(scope.configure(controls).is_err());
    assert_eq!(scope.settings(), original);
    let json = serde_json::to_value(original).map_err(|e| e.to_string())?;
    assert_eq!(json["trigger"]["slope"], "rising");
    assert_eq!(json["channels"][0]["voltsPerDiv"], 1.0);
    assert_eq!(
        serde_json::from_value::<Settings>(json).map_err(|e| e.to_string())?,
        original
    );
    assert!(original.ticks(Some(LAST_TICK)).is_err());
    for seconds_per_div in [1e-10, 0.0002, 100.0] {
        let ticks = Settings {
            seconds_per_div,
            ..original
        }
        .ticks(Some(1234))?;
        assert!(ticks.len() <= MAX_BATCH_FRAMES);
        let step = picoseconds(seconds_per_div / 50.0)?;
        assert_eq!(ticks[0], 1234 + step);
        assert!(ticks.windows(2).all(|pair| pair[1] - pair[0] == step));
    }
    Ok(())
}

#[test]
fn disconnected_and_foreign_channels_do_not_share_samples() -> Result<(), String> {
    let mut wires = probes(1)?;
    let other = probes(2)?;
    let mut duplicate = wires.clone();
    duplicate[1] = duplicate[0].clone();
    assert!(Scope::new(duplicate).is_err());
    wires[3] = CIRCUIT.connect(wires[3].channel(), Port::Terminals([None, None]))?;
    let mut scope = Scope::new(wires.clone())?;
    assert!(scope.reconnect(other.clone()).is_err());
    let mut settings = scope.settings();
    settings.channels[2].enabled = false;
    settings.trigger.auto = false;
    scope.configure(settings)?;
    let ticks = settings.ticks(None)?;
    let frames = batch(&wires[..2], &ticks, signals)?;
    let mut second = Scope::new(other)?;
    assert!(second.update(&frames).is_err());
    assert!(scope.update(&frames[..0]).is_err());
    assert!(scope.update(&batch(&wires[..1], &ticks, signals)?).is_err());
    assert!(
        scope
            .update(&batch(&wires[..2], &[0, 2, 5], signals)?)
            .is_err()
    );
    scope.update(&frames)?;
    assert!(scope.capture().is_none());
    assert!(scope.update(&frames).is_err());
    settings.trigger.auto = true;
    scope.configure(settings)?;
    scope.reset();
    scope.update(&frames)?;
    let capture = scope.capture().ok_or("no capture")?;
    assert!(capture.channels[2..].iter().all(Option::is_none));
    assert!(second.capture().is_none());
    Ok(())
}

#[test]
fn fast_shared_clock_bounds_history_across_small_batches() -> Result<(), String> {
    let mut scope = Scope::new(probes(1)?)?;
    let settings = Settings {
        seconds_per_div: 1e-9,
        ..Settings::default()
    };
    scope.configure(settings)?;
    let ticks: Vec<_> = (0..=10_010).collect();
    let frames = batch(scope.connections(), &ticks, |i| [f64::from(i); 4])?;
    for chunk in frames.chunks(101) {
        scope.update(chunk)?;
        assert!(scope.history.len() <= 4096);
    }
    let record = scope.capture().ok_or("no shared-clock capture")?;
    close(record.step_seconds, 3e-12);
    let trace = record.channels[0].as_ref().ok_or("no ramp")?;
    for pair in trace.volts.windows(2) {
        close(pair[1] - pair[0], 3.0);
    }
    Ok(())
}
