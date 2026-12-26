use super::*;
use crate::{Manner, Point, Sequence, Sweep};
use tiara_simulation::instrument::{ChannelId, CircuitId, InstrumentId, Port};

const DWELL: u64 = 20_000_000_000;

fn source(scan: Settings, ramp: bool) -> Result<Generator, String> {
    let circuit = CircuitId(7);
    let channel = ChannelId {
        instrument: InstrumentId {
            circuit,
            instance: 1,
        },
        channel: 1,
    };
    let connection = circuit.connect(
        channel,
        Port::Terminals([Some("RF".into()), Some("0".into())]),
    )?;
    let mut device = Generator::new(connection)?;
    let rows = [10_012.5, 20_000., 30_000.].map(|frequency_hz| Point {
        frequency_hz,
        level_dbm: -10.,
        dwell_seconds: 0.02,
    });
    device.configure(
        crate::Settings {
            frequency_hz: 10_000.,
            stop_hz: 20_000.,
            sweep_seconds: 0.00005,
            sweep: true,
            program: (!ramp).then(|| {
                Box::new(Sweep {
                    down: false,
                    triangle: false,
                    manner: Manner::Both,
                    sequence: Sequence::List {
                        rows: rows.to_vec(),
                    },
                })
            }),
            scan,
            ..crate::Settings::default()
        },
        0,
    )?;
    device.set_enabled(true, 0)?;
    Ok(device)
}

fn close(got: f64, expected: f64) {
    assert!((got - expected).abs() < 1e-10, "{got} vs {expected}");
}

fn same_phase(before: f64, after: f64) {
    close((before - after) - (before - after).round(), 0.);
}

#[test]
fn single_sweep_precedes_two_distinct_key_gates_and_latches_the_last_point() -> Result<(), String> {
    let mut d = source(
        Settings {
            mode: Mode::Single,
            sweep: Source::Key,
            point: Source::Key,
            falling: false,
        },
        false,
    )?;
    assert_eq!(d.scan_status(DWELL)?.phase, Phase::Single);
    assert!(d.scan_event(Event::Key, DWELL).is_err());
    d.scan_event(Event::Single, DWELL)?;
    assert_eq!(d.scan_status(2 * DWELL)?.phase, Phase::Sweep);
    d.scan_event(Event::Key, 2 * DWELL)?;
    assert_eq!(d.scan_status(3 * DWELL)?.phase, Phase::Point);
    assert_eq!(d.point(3 * DWELL)?, None);
    for (tick, index, hz) in [
        (3 * DWELL, 1, 10012.5),
        (9 * DWELL, 2, 20000.),
        (11 * DWELL, 3, 30000.),
    ] {
        let turns = d.carrier(tick)?.turns;
        d.scan_event(Event::Key, tick)?;
        same_phase(d.carrier(tick)?.turns, turns);
        assert_eq!(d.point(tick)?, Some(index));
        assert_eq!(d.point(tick + DWELL)?, Some(index));
        close(d.frequency_hz(tick + DWELL)?, hz);
    }
    assert_eq!(d.scan_status(100 * DWELL)?.phase, Phase::Complete);
    assert!(d.scan_event(Event::Key, 100 * DWELL).is_err());
    d.scan_event(Event::Reset, 100 * DWELL)?;
    assert_eq!(d.scan_status(100 * DWELL)?.phase, Phase::Single);
    assert_eq!(d.point(100 * DWELL)?, None);
    close(d.frequency_hz(100 * DWELL)?, 10_012.5);
    Ok(())
}

#[test]
fn bus_starts_one_period_and_external_edges_advance_return_leg_in_order() -> Result<(), String> {
    let mut d = source(
        Settings {
            mode: Mode::Continuous,
            sweep: Source::Bus,
            point: Source::External,
            falling: true,
        },
        false,
    )?;
    let mut s = d.settings().clone();
    let program = s.program.as_mut().ok_or("Missing program")?;
    program.triangle = true;
    program.down = true;
    d.configure(s, 0)?;
    assert!(d.scan_event(Event::Falling, 0).is_err());
    for cycle in 1..=2 {
        d.scan_event(Event::Bus, cycle * DWELL)?;
        assert!(d.scan_event(Event::Bus, cycle * DWELL).is_err());
        for (tick, index) in (cycle * DWELL..).zip([3, 2, 1, 2, 3]) {
            assert!(d.scan_event(Event::Rising, tick).is_err());
            d.scan_event(Event::Falling, tick)?;
            let status = d.scan_status(tick)?;
            assert_eq!(status.point, Some(index));
            assert_eq!(status.cycle, cycle);
        }
        assert_eq!(d.scan_status(cycle * DWELL + 5)?.phase, Phase::Sweep);
    }
    d.scan_event(Event::Reset, 4 * DWELL)?;
    close(d.frequency_hz(4 * DWELL)?, 30000.);
    assert_eq!(d.scan_status(4 * DWELL)?.phase, Phase::Sweep);
    assert!(d.scan_event(Event::Bus, 4 * DWELL - 1).is_err());
    Ok(())
}

#[test]
fn another_pass_keeps_the_last_carrier_until_the_first_point_trigger() -> Result<(), String> {
    let mut device = source(
        Settings {
            mode: Mode::Continuous,
            sweep: Source::Key,
            point: Source::Bus,
            falling: false,
        },
        false,
    )?;
    device.scan_event(Event::Key, 0)?;
    for at in 1..=3 {
        device.scan_event(Event::Bus, at)?;
    }
    device.scan_event(Event::Key, DWELL)?;
    let next = 2 * DWELL + 1;
    close(device.frequency_hz(next)?, 30_000.);
    assert_eq!(device.point(next)?, None);
    let turns = device.carrier(next)?.turns;
    device.scan_event(Event::Bus, next)?;
    same_phase(device.carrier(next)?.turns, turns);
    close(device.frequency_hz(next)?, 10_012.5);
    assert_eq!(device.scan_status(next)?.cycle, 2);
    assert_eq!(device.point(next)?, Some(1));
    Ok(())
}

#[test]
fn automatic_periods_integrate_unequal_frequency_phases_and_repeat_without_a_jump()
-> Result<(), String> {
    let mut d = source(
        Settings {
            mode: Mode::Continuous,
            ..Settings::default()
        },
        false,
    )?;
    let period = 3 * DWELL;
    for cycle in 0..=4 {
        let tick = period * cycle;
        // First row contributes 200.25 turns. Other rows contribute 400
        // and 600 turns, so every pass advances the phase by one quarter.
        let expected = ticks(cycle) / 4.;
        same_phase(d.carrier(tick)?.turns, expected);
        assert_eq!(d.point(tick)?, Some(1));
        assert_eq!(d.scan_status(tick)?.cycle, cycle + 1);
        assert_eq!(d.point(tick + period - 1)?, Some(3));
    }
    let at = 4 * period + DWELL + 1;
    let before = d.carrier(at)?.turns;
    d.scan_event(Event::Single, at)?;
    assert_eq!(d.settings().scan.mode, Mode::Single);
    same_phase(d.carrier(at)?.turns, before);
    assert_eq!(d.scan_status(at + period - 1)?.phase, Phase::Running);
    assert_eq!(d.scan_status(at + period)?.phase, Phase::Complete);
    assert_eq!(d.point(at + 2 * period)?, Some(3));
    Ok(())
}

#[test]
fn chirp_waits_for_a_sweep_event_and_integrates_the_wait_and_reset() -> Result<(), String> {
    assert!(
        source(
            Settings {
                point: Source::Key,
                ..Settings::default()
            },
            true
        )
        .is_err()
    );
    let mut d = source(
        Settings {
            mode: Mode::Continuous,
            sweep: Source::External,
            ..Settings::default()
        },
        true,
    )?;
    let period = 50_000_000;
    let start = period / 2;
    assert_eq!(d.scan_status(start)?.phase, Phase::Sweep);
    assert!(d.scan_event(Event::Falling, start).is_err());
    d.scan_event(Event::Rising, start)?;
    same_phase(d.carrier(start)?.turns, 0.25);
    close(d.frequency_hz(start + period / 2)?, 15_000.);
    same_phase(d.carrier(start + period)?.turns, 0.25 + 0.75);
    assert_eq!(d.scan_status(start + period)?.phase, Phase::Sweep);
    let later = start + period + period / 4;
    same_phase(d.carrier(later)?.turns, 0.25 + 0.75 + 0.25);
    d.scan_event(Event::Reset, later)?;
    same_phase(d.carrier(later)?.turns, 0.25);
    close(d.frequency_hz(later)?, 10_000.);
    Ok(())
}

#[test]
fn automatic_chirp_accumulates_periods_and_sync_resets_phase() -> Result<(), String> {
    let mut d = source(
        Settings {
            mode: Mode::Continuous,
            ..Settings::default()
        },
        true,
    )?;
    let period = 50_000_000;
    let end = period * 100_000_001;
    same_phase(d.carrier(end)?.turns, 0.75);
    close(d.frequency_hz(end)?, 10_000.);
    d.sync(end)?;
    same_phase(d.carrier(end)?.turns, 0.);
    d.set_enabled(false, end)?;
    assert!(d.scan_event(Event::Single, end).is_err());
    assert_eq!(d.scan_status(end)?.phase, Phase::Idle);
    Ok(())
}

#[test]
fn next_point_event_wraps_after_last_and_later_edits_do_not_restart_the_sweep() -> Result<(), String>
{
    let mut d = source(
        Settings {
            mode: Mode::Continuous,
            point: Source::Bus,
            ..Settings::default()
        },
        false,
    )?;
    for tick in 0..4 {
        d.scan_event(Event::Bus, tick)?;
        assert_eq!(d.scan_status(tick)?.cycle, 1 + tick / 3);
    }
    assert_eq!(d.point(4)?, Some(1));
    let before = d.carrier(DWELL)?.turns;
    let mut settings = d.settings().clone();
    settings.scan.sweep = Source::Key;
    d.configure(settings, DWELL)?;
    same_phase(d.carrier(DWELL)?.turns, before);
    assert_eq!(d.scan_status(DWELL)?.phase, Phase::Sweep);
    d.scan_event(Event::Key, DWELL)?;
    d.scan_event(Event::Bus, DWELL)?;
    d.scan_event(Event::Bus, DWELL)?;
    let mut changed = d.settings().clone();
    changed.pulse.output = true;
    d.configure(changed, DWELL + 1)?;
    assert_eq!(d.point(DWELL + 1)?, Some(2));
    Ok(())
}
