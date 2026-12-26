use super::*;
use std::ops::Range;

const SETUP: ZeroSpan = ZeroSpan {
    center_hz: 1e6,
    sweep_seconds: 64e-6,
    detector: Detector::Peak,
    markers_seconds: [0.0, 20e-6],
    video_dbm: None,
};

fn capture(
    envelope: &mut Envelope,
    last: &mut Option<u64>,
    burst: Range<u64>,
    hz: f64,
) -> Result<bool, String> {
    let mut clock = Clock::new(CIRCUIT);
    let input = port(1, 1, "rf")?;
    let frames = envelope
        .ticks(*last)?
        .into_iter()
        .map(|tick| {
            let amplitude = if burst.contains(&tick) { 0.1 } else { 0.0 };
            #[allow(clippy::cast_precision_loss)]
            let volts = amplitude * (TAU * hz * (tick as f64 / 1e12)).sin();
            clock.capture(tick, [(&input, Sample::Volts(volts))])
        })
        .collect::<Result<Vec<_>, _>>()?;
    *last = frames.last().map(Frame::at_ps);
    envelope.update(&frames, &input, 50.0)
}

#[test]
fn free_run_resolves_carrier_burst_and_time_markers_without_advancing_clock() -> Result<(), String>
{
    let mut envelope = Envelope::new(SETUP)?;
    let mut last = None;
    assert!(capture(
        &mut envelope,
        &mut last,
        10_000_000..23_000_000,
        1e6
    )?);
    let sweep = envelope.sweep().ok_or("Missing burst")?;
    assert_eq!(sweep.points.len(), 64);
    for (index, point) in sweep.points.iter().enumerate() {
        if (10..23).contains(&index) {
            close(point.dbm.ok_or("Missing tone")?, -10.0);
        } else {
            assert_eq!(point.dbm, None);
        }
    }
    let original = sweep.points.clone();
    envelope.configure(ZeroSpan {
        markers_seconds: [10e-6, 23e-6],
        ..SETUP
    })?;
    let edited = envelope.sweep().ok_or("Lost sweep")?;
    assert_eq!(edited.points, original);
    assert_eq!(edited.markers, [original[10], original[23]]);
    Ok(())
}

#[test]
fn video_waits_for_selected_level_then_collects_the_full_post_trigger_sweep() -> Result<(), String>
{
    let mut envelope = Envelope::new(ZeroSpan {
        video_dbm: Some(-20.0),
        ..SETUP
    })?;
    let mut last = None;
    assert!(!capture(&mut envelope, &mut last, 0..64_000_000, 2e6)?);
    assert!(envelope.waiting());
    assert!(envelope.sweep().is_none());
    let gate = 80_000_000..90_000_000;
    assert!(!capture(&mut envelope, &mut last, gate.clone(), 1e6)?);
    assert!(!envelope.waiting());
    assert!(envelope.sweep().is_none());
    assert!(capture(&mut envelope, &mut last, gate, 1e6)?);
    let sweep = envelope.sweep().ok_or("Missing triggered capture")?;
    assert_eq!(sweep.start_ps, 80_000_000);
    assert_eq!(sweep.points.len(), 64);
    close(sweep.duration_seconds, SETUP.sweep_seconds);
    assert!(sweep.points[..10].iter().all(|p| p.dbm.is_some()));
    assert!(sweep.points[10..].iter().all(|p| p.dbm.is_none()));
    Ok(())
}

#[test]
fn zero_span_rejects_bad_video_controls_and_limits_long_captures() -> Result<(), String> {
    for detector in [Detector::VoltageAverage, Detector::Rms] {
        let mut env = Envelope::new(ZeroSpan {
            detector,
            sweep_seconds: 512e-6,
            ..SETUP
        })?;
        assert!(
            env.configure(ZeroSpan {
                detector,
                video_dbm: Some(-30.0),
                ..SETUP
            })
            .is_err()
        );
        let mut last = None;
        for i in 1..=4 {
            assert_eq!(capture(&mut env, &mut last, 0..512_000_000, 1e6)?, i == 4);
        }
        assert_eq!(
            env.sweep().ok_or("Missing long sweep")?.points.len(),
            POINTS
        );
        env.clear();
        assert!(env.sweep().is_none());
    }
    for invalid in [
        ZeroSpan {
            center_hz: 0.0,
            ..SETUP
        },
        ZeroSpan {
            sweep_seconds: 1.0,
            ..SETUP
        },
        ZeroSpan {
            markers_seconds: [0.0, 1.0],
            ..SETUP
        },
        ZeroSpan {
            video_dbm: Some(51.0),
            ..SETUP
        },
    ] {
        assert!(Envelope::new(invalid).is_err());
    }
    Ok(())
}
