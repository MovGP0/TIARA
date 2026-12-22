use super::*;
use std::f64::consts::{SQRT_2, TAU};
use tiara_simulation::instrument::{ChannelId, CircuitId, Clock, InstrumentId};

const CIRCUIT: CircuitId = CircuitId(6);
fn recorder(instance: u64) -> Result<Recorder, String> {
    let instrument = InstrumentId {
        circuit: CIRCUIT,
        instance,
    };
    let bind = |channel, node: &str| {
        CIRCUIT.connect(
            ChannelId {
                instrument,
                channel,
            },
            Port::Terminals([Some(node.into()), Some("0".into())]),
        )
    };
    Recorder::new([bind(1, "a")?, bind(2, "b")?])
}

fn samples(r: &Recorder, quadrature: bool) -> Result<Vec<Frame>, String> {
    let mut clock = Clock::new(CIRCUIT);
    (0..64_u32)
        .map(|i| {
            let phase = TAU * f64::from(i) / 64.0;
            let x = 2.0 * phase.cos();
            let y = if quadrature {
                3.0 * phase.sin()
            } else {
                3.0 * phase.cos()
            };
            clock.capture(
                u64::from(i) * 1_000_000,
                [
                    (&r.connections()[0], Sample::Volts(x)),
                    (&r.connections()[1], Sample::Volts(y)),
                ],
            )
        })
        .collect()
}

fn close(got: f64, want: f64) {
    assert!((got - want).abs() < 1e-12, "{got} vs {want}");
}

#[test]
fn synchronized_signals_draw_an_ellipse_and_a_line() -> Result<(), String> {
    let mut a = recorder(1)?;
    let mut b = recorder(2)?;
    a.update(&samples(&a, true)?)?;
    b.update(&samples(&b, false)?)?;
    for p in a.points() {
        close((p.x / 2.0).hypot(p.y / 3.0), 1.0);
    }
    for p in b.points() {
        close(p.y, 1.5 * p.x);
    }
    let mut settings = a.settings();
    settings.x_per_div = 0.25;
    settings.y_per_div = 2.0;
    settings.x_offset = 2.0;
    settings.y_offset = -3.0;
    settings.cursors.enabled = true;
    a.configure(settings)?;
    let [first, last] = settings.cursor_readings().ok_or("Missing cursors")?;
    close(first.0, -0.25 - 2.0);
    close(last.1, 2.0 + 3.0);
    close(a.points()[0].x, 2.0);
    close(b.settings().x_per_div, 1.0);
    Ok(())
}

#[test]
fn average_and_total_rms_keep_partial_windows_across_batches() -> Result<(), String> {
    for mode in [Mode::Average, Mode::Rms] {
        let mut r = recorder(1)?;
        r.configure(Settings {
            mode,
            window: 64,
            ..Settings::default()
        })?;
        let data = samples(&r, true)?;
        r.update(&data[..30])?;
        assert!(r.points().is_empty());
        r.update(&data[30..])?;
        assert_eq!(r.points().len(), 1);
        let factor = if mode == Mode::Average {
            0.0
        } else {
            SQRT_2.recip()
        };
        close(r.points()[0].x, 2.0 * factor);
        close(r.points()[0].y, 3.0 * factor);
    }
    Ok(())
}

#[test]
fn time_recording_pause_and_clear_do_not_replay_stale_windows() -> Result<(), String> {
    let mut r = recorder(1)?;
    r.configure(Settings {
        axis: Axis::Time,
        ..Settings::default()
    })?;
    let data = samples(&r, false)?;
    r.pause(true);
    r.update(&data)?;
    assert!(r.csv().is_err());
    r.pause(false);
    r.update(&data)?;
    close(r.points()[63].x, 63e-6);
    let csv = r.csv()?;
    assert_eq!(csv.lines().nth(1), Some("0,0,3"));
    assert_eq!(csv.lines().count(), 65);
    r.clear();
    assert!(r.points().is_empty());
    assert!(r.update(&data).is_err());
    r.reset();
    assert!(r.paused());
    r.pause(false);
    r.update(&data)?;
    Ok(())
}

#[test]
fn malformed_settings_and_unmatched_timestamps_are_rejected() -> Result<(), String> {
    let mut r = recorder(1)?;
    let other = recorder(2)?;
    assert!(r.update(&samples(&other, true)?).is_err());
    assert!(
        r.configure(Settings {
            window: 0,
            ..r.settings()
        })
        .is_err()
    );
    assert!(
        r.configure(Settings {
            x_per_div: f64::NAN,
            ..r.settings()
        })
        .is_err()
    );
    assert!(r.settings().ticks(Some(LAST_TICK)).is_err());
    assert_eq!(r.settings().ticks(None)?.len(), 512);
    let json = serde_json::to_value(r.settings()).map_err(|why| why.to_string())?;
    assert_eq!(json["xPerDiv"], 1.0);
    Ok(())
}
