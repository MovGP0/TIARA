use super::*;
use crate::{Load, Range, Trip};
use tiara_simulation::instrument::{ChannelId, CircuitId, InstrumentId, Port, TerminalReading};

const MS: u64 = 1_000_000_000;

fn dynamic(kind: Kind, trigger: Trigger) -> Settings {
    Settings {
        dynamic: true,
        slew_amperes_per_second: 2_000.,
        program: Program {
            kind,
            trigger,
            fall_amperes_per_second: Some(1_000.),
            list: None,
        },
        ..Settings::default()
    }
}

fn list(mode: Mode, cycles: Option<u32>, end: End) -> Settings {
    let steps = [1., 2.].map(|value| Step {
        value,
        dwell_seconds: 0.001,
        slew_amperes_per_second: (mode == Mode::Cc).then_some(2_000.),
    });
    Settings {
        mode,
        program: Program {
            list: Some(List {
                steps: steps.to_vec(),
                cycles,
                end,
            }),
            ..Program::default()
        },
        ..Settings::default()
    }
}

fn at(runtime: &mut Runtime, settings: &Settings, tick: u64, expected: f64) -> Result<(), String> {
    let point = runtime.point(settings, tick)?.ok_or("Input turned off")?;
    assert_eq!(point.mode, settings.mode);
    assert!(
        (point.value - expected).abs() < 1e-10,
        "{} vs {expected}",
        point.value
    );
    // A regulator retry cannot consume an event or skip a step.
    assert_eq!(runtime.point(settings, tick)?, Some(point));
    Ok(())
}

#[test]
fn pulse_waits_for_matching_trigger_and_returns_after_full_width() -> Result<(), String> {
    let s = dynamic(Kind::Pulsed, Trigger::Bus);
    s.validate()?;
    let mut r = Runtime::default();
    r.arm(&s);
    assert!(r.trigger(&s, Trigger::Manual).is_err());
    at(&mut r, &s, MS * 50, 1.)?;
    assert_eq!(r.next_event(&s, MS * 50 + 1), None);
    for start in [51 * MS, 55 * MS] {
        r.trigger(&s, Trigger::Bus)?;
        assert!(r.trigger(&s, Trigger::Bus).is_err());
        assert_eq!(r.next_event(&s, start), Some(start));
        at(&mut r, &s, start, 1.)?;
        assert_eq!(r.next_event(&s, start + 1), Some(start + MS / 2));
        at(&mut r, &s, start + MS / 4, 1.5)?;
        at(&mut r, &s, start + MS / 2, 2.)?;
        at(&mut r, &s, start + 3 * MS / 2, 2.)?;
        at(&mut r, &s, start + 2 * MS, 1.5)?;
        at(&mut r, &s, start + 5 * MS / 2, 1.)?;
        assert_eq!(r.state().state, State::Armed);
    }
    Ok(())
}

#[test]
fn toggled_holds_one_level_until_the_next_digital_edge() -> Result<(), String> {
    let s = dynamic(Kind::Toggled, Trigger::Digital);
    let mut r = Runtime::default();
    r.arm(&s);
    at(&mut r, &s, 0, 1.)?;
    for (tick, level, target) in [(MS, Level::A, 2.), (50 * MS, Level::B, 1.)] {
        r.trigger(&s, Trigger::Digital)?;
        at(&mut r, &s, tick, 3. - target)?;
        assert_eq!(r.state().level, Some(level));
        at(&mut r, &s, tick + MS, target)?;
        at(&mut r, &s, tick + 40 * MS, target)?;
    }
    Ok(())
}

#[test]
fn continuous_uses_each_direction_and_legacy_settings_inherit_rise() -> Result<(), String> {
    let mut s = dynamic(Kind::Continuous, Trigger::Manual);
    let mut r = Runtime::default();
    r.arm(&s);
    at(&mut r, &s, 0, 1.)?;
    at(&mut r, &s, MS + MS / 4, 1.5)?;
    at(&mut r, &s, MS * 2 + MS / 4, 1.75)?;
    assert!(r.trigger(&s, Trigger::Manual).is_err());
    s.low_seconds = 0.0005;
    assert!(s.validate().is_err());
    let mut saved = serde_json::to_value(&s).map_err(|why| why.to_string())?;
    saved
        .as_object_mut()
        .ok_or("Settings object")?
        .remove("program");
    let old: Settings = serde_json::from_value(saved).map_err(|why| why.to_string())?;
    old.validate()?;
    r.arm(&old);
    at(&mut r, &old, 0, 1.)?;
    at(&mut r, &old, 7 * MS / 4, 1.5)
}

#[test]
fn list_edges_are_half_open_in_each_mode_and_hold_the_last_value() -> Result<(), String> {
    for mode in [Mode::Cc, Mode::Cv, Mode::Cr, Mode::Cp] {
        let s = list(mode, Some(2), End::Hold);
        s.validate()?;
        let mut r = Runtime::default();
        r.arm(&s);
        at(&mut r, &s, 0, 1.)?;
        at(&mut r, &s, MS - 1, 1.)?;
        assert_eq!(r.state().state, State::Armed);
        r.trigger(&s, Trigger::Manual)?;
        at(&mut r, &s, MS, 1.)?;
        assert_eq!(r.next_event(&s, MS + 1), Some(2 * MS));
        at(&mut r, &s, 2 * MS - 1, 1.)?;
        let cc = mode == Mode::Cc;
        at(&mut r, &s, 2 * MS, if cc { 1. } else { 2. })?;
        assert_eq!(r.state().step, Some(2));
        at(&mut r, &s, 2 * MS + MS / 4, if cc { 1.5 } else { 2. })?;
        at(&mut r, &s, 3 * MS - 1, 2.)?;
        at(&mut r, &s, 3 * MS, if cc { 2. } else { 1. })?;
        assert_eq!((r.state().step, r.state().cycle), (Some(1), Some(2)));
        at(&mut r, &s, 3 * MS + MS / 4, if cc { 1.5 } else { 1. })?;
        at(&mut r, &s, 5 * MS, 2.)?;
        assert_eq!(r.state().state, State::Holding);
        assert_eq!(r.next_event(&s, 5 * MS + 1), None);
        at(&mut r, &s, MS * 50, 2.)?;
    }
    Ok(())
}

fn input(settings: Settings) -> Result<Load, String> {
    let circuit = CircuitId(1);
    let channel = ChannelId {
        instrument: InstrumentId {
            circuit,
            instance: 1,
        },
        channel: 1,
    };
    let connection = circuit.connect(
        channel,
        Port::Terminals([Some("in".into()), Some("0".into())]),
    )?;
    let mut load = Load::new([connection])?;
    load.configure(settings)?;
    Ok(load)
}

fn settle(load: &mut Load, tick: u64) -> Result<(), String> {
    for _ in 0..5 {
        let volts = 5.;
        let amperes = match load.drives(tick)?.first().map(|d| d.element) {
            Some(tiara_simulation::instrument::DcElement::Ohms(r)) => volts / r,
            _ => 0.,
        };
        if !load.observe(tick, |_| Some(TerminalReading { volts, amperes }))? {
            return Ok(());
        }
    }
    Err("Load failed to settle".into())
}

#[test]
fn list_setpoints_regulate_the_current_voltage_resistance_or_power() -> Result<(), String> {
    // A 5 V source with 1 Ω in series can reach either setpoint in all
    // four modes. Solve the divider anew for each proposed shunt.
    for mode in [Mode::Cc, Mode::Cv, Mode::Cr, Mode::Cp] {
        let mut load = input(list(mode, Some(1), End::Hold))?;
        load.trigger(Trigger::Manual)?;
        for (tick, expected) in [(0, 1.), (MS + MS / 2, 2.), (2 * MS, 2.)] {
            for _ in 0..8 {
                let amperes = match load.drives(tick)?.first().map(|d| d.element) {
                    Some(tiara_simulation::instrument::DcElement::Ohms(r)) => 5. / (1. + r),
                    _ => 0.,
                };
                let terminal = TerminalReading {
                    volts: 5. - amperes,
                    amperes,
                };
                if !load.observe(tick, |_| Some(terminal))? {
                    break;
                }
            }
            let reading = load.readings()[0];
            let value = match mode {
                Mode::Cc => reading.amperes,
                Mode::Cv => reading.volts,
                Mode::Cr => reading.ohms.ok_or("Missing resistance")?,
                Mode::Cp => reading.watts,
            };
            assert!(
                (value - expected).abs() < 1e-8,
                "{mode:?} {value} vs {expected}"
            );
        }
    }
    Ok(())
}

#[test]
fn list_end_trip_and_cancellation_stop_all_scheduled_events() -> Result<(), String> {
    let mut load = input(list(Mode::Cc, Some(1), End::Off))?;
    assert!(load.trigger(Trigger::Digital).is_err());
    assert_eq!(load.enabled(), [false]);
    load.trigger(Trigger::Manual)?;
    for tick in [0, MS, MS + MS / 2, 2 * MS] {
        settle(&mut load, tick)?;
    }
    assert_eq!(load.enabled(), [false]);
    assert_eq!(load.program(), IDLE);
    let mut s = list(Mode::Cc, None, End::Off);
    load.configure(s.clone())?;
    load.trigger(Trigger::Manual)?;
    settle(&mut load, 3 * MS)?;
    settle(&mut load, 103 * MS)?;
    assert_eq!(load.program().cycle, Some(51));
    load.set_all(false)?;
    assert_eq!(load.next_event(103 * MS + 1), None);
    s.ocp_amperes = Some(1.5);
    load.configure(s)?;
    load.trigger(Trigger::Manual)?;
    settle(&mut load, 104 * MS)?;
    settle(&mut load, 105 * MS + MS / 2)?;
    assert_eq!(load.readings()[0].trip, Some(Trip::Ocp));
    assert_eq!(load.program(), IDLE);
    assert_eq!(load.next_event(106 * MS), None);
    assert!(load.trigger(Trigger::Manual).is_err());
    Ok(())
}

#[test]
fn largest_list_does_not_multiply_period_by_cycles_or_wrap_the_clock() -> Result<(), String> {
    let mut s = list(Mode::Cr, Some(99_999), End::Hold);
    let sequence = s.program.list.as_mut().ok_or("Missing list")?;
    sequence.steps[0].dwell_seconds = 3600.;
    sequence.steps = vec![sequence.steps[0]; 512];
    s.validate()?;
    let mut r = Runtime::default();
    r.arm(&s);
    r.trigger(&s, Trigger::Manual)?;
    let hour = picoseconds(3600.)?;
    at(&mut r, &s, 0, 1.)?;
    assert_eq!(r.next_event(&s, 1), Some(hour));
    assert_eq!(r.next_event(&s, hour + 1), Some(2 * hour));
    at(&mut r, &s, hour, 1.)?;
    at(&mut r, &s, 80 * hour - 1, 1.)?;
    assert_eq!(r.state().step, Some(80));
    assert_eq!(r.next_event(&s, 80 * hour), Some(80 * hour));
    at(&mut r, &s, 80 * hour, 1.)?;
    assert_eq!(r.state().step, Some(81));
    assert!(r.point(&s, LAST_TICK).is_err());
    Ok(())
}

#[test]
fn rejects_invalid_range_dwell_slew_count_and_wraparound() -> Result<(), String> {
    let mut s = list(Mode::Cc, Some(1), End::Off);
    let mut sequence = s.program.list.take().ok_or("Missing list")?;
    let valid = |sequence: &List| sequence.validate(&s).is_ok();
    sequence.steps[0].dwell_seconds = 0.00005;
    sequence.steps[1].dwell_seconds = 3600.;
    assert!(valid(&sequence));
    sequence.cycles = None;
    assert!(!valid(&sequence));
    sequence.steps[0].slew_amperes_per_second = Some(20_000.);
    assert!(valid(&sequence));
    sequence.steps[0].dwell_seconds = 0.000_049;
    assert!(!valid(&sequence));
    sequence.steps[0].dwell_seconds = 0.001;
    sequence.steps[0].slew_amperes_per_second = None;
    assert!(!valid(&sequence));
    sequence.steps[0].slew_amperes_per_second = Some(20_000.);
    let first = sequence.steps[0];
    for (count, cycles, expected) in [
        (1, 1, false),
        (2, 0, false),
        (2, 100_000, false),
        (512, 99_999, true),
        (513, 1, false),
    ] {
        sequence.steps.resize(count, first);
        sequence.cycles = Some(cycles);
        assert_eq!(valid(&sequence), expected);
    }
    sequence.steps.truncate(2);
    sequence.steps[1].value = 5.;
    s.range = Range::Low;
    assert!(sequence.validate(&s).is_err());
    s.mode = Mode::Cv;
    assert!(sequence.validate(&s).is_err());
    s.program.list = Some(sequence);
    s.dynamic = true;
    assert!(s.validate().is_err());
    Ok(())
}
