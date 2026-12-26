use super::*;
use crate::{Delay, DelayEnd, DelayGroup, End, Group, Program, Stop, Trip};
use tiara_simulation::instrument::{ChannelId, CircuitId, InstrumentId, Port, TerminalReading};

fn condition(comparison: Comparison, value: f64) -> Condition {
    Condition { comparison, value }
}

fn rule() -> Monitor {
    Monitor {
        enabled: true,
        voltage: condition(Comparison::Above, 4.),
        current: condition(Comparison::Above, 0.3),
        power: condition(Comparison::Below, 3.),
        after_voltage: Join::And,
        after_current: Join::And,
        response: Response {
            output_off: false,
            warning: true,
            beeper: false,
        },
    }
}

fn device(settings: Settings) -> Result<Supply, String> {
    let circuit = CircuitId(1);
    let instrument = InstrumentId {
        circuit,
        instance: 1,
    };
    let [a, b, c] = [1, 2, 3].map(|channel| {
        circuit.connect(
            ChannelId {
                instrument,
                channel,
            },
            Port::Terminals([Some(format!("out{channel}")), Some("0".into())]),
        )
    });
    let mut supply = Supply::new([a?, b?, c?])?;
    supply.configure(settings)?;
    supply.set_all(true)?;
    Ok(supply)
}

// Model three resistors, respecting CV/CC iteration on the common clock.
fn settle(supply: &mut Supply, tick: u64, ohms: [f64; 3]) -> Result<(), String> {
    for _ in 0..8 {
        let readings = supply.readings();
        let applied = supply.applied();
        if !supply.observe(tick, |id| {
            let i = usize::from(id.channel - 1);
            let volts = if readings[i].state == State::Cc {
                applied[i].current_limit * ohms[i]
            } else {
                applied[i].volts
            };
            Some(TerminalReading {
                volts,
                amperes: -volts / ohms[i],
            })
        })? {
            return Ok(());
        }
    }
    Err("DP832 monitor did not settle".into())
}

#[test]
fn separate_actions_use_settled_feedback_and_keep_the_shutdown_sample() -> Result<(), String> {
    let mut settings = Settings::default();
    let mut sound = rule();
    sound.voltage.comparison = Comparison::Off;
    sound.current.comparison = Comparison::Below;
    sound.response = Response {
        output_off: false,
        warning: false,
        beeper: true,
    };
    let mut stop = rule();
    stop.voltage.comparison = Comparison::Below;
    stop.response.output_off = true;
    settings.monitors = Box::new([Some(rule()), Some(sound), Some(stop)]);
    let mut supply = device(settings)?;
    settle(&mut supply, 0, [10., 20., 2.])?;
    let [first, second, third] = supply.monitors();
    assert!(first.warning && !first.beeper);
    assert!(!second.warning && second.beeper);
    assert!(third.warning && third.output_off);
    let limited = third.reading.ok_or("Missing CH3 shutdown sample")?;
    assert_eq!(limited.state, State::Cc);
    assert!((limited.volts - 2.).abs() < 1e-10);
    assert!((limited.watts - 2.).abs() < 1e-10);
    assert_eq!(supply.enabled(), [true, true, false]);
    settle(&mut supply, 1, [20., 10., 10.])?;
    assert_eq!(supply.monitors(), [Status::IDLE, Status::IDLE, third]);
    supply.set_enabled(2, true)?;
    settle(&mut supply, 2, [20., 10., 10.])?;
    assert_eq!(supply.monitors(), [Status::IDLE; 3]);
    Ok(())
}

#[test]
fn delayer_edges_clear_warnings_and_cannot_reenergize_a_monitor_shutdown() -> Result<(), String> {
    let mut settings = Settings::default();
    let delay = Delay {
        groups: vec![
            DelayGroup {
                enabled: true,
                seconds: 0.001,
            },
            DelayGroup {
                enabled: false,
                seconds: 0.001,
            },
        ],
        cycles: None,
        end: DelayEnd::Last,
        condition: None,
    };
    settings.delays[0] = Some(delay.clone());
    settings.delays[1] = Some(delay);
    settings.monitors[0] = Some(rule());
    let mut stop = rule();
    stop.response.output_off = true;
    settings.monitors[1] = Some(stop);
    let mut supply = device(settings)?;
    supply.set_delayer(0, true)?;
    supply.set_delayer(1, true)?;
    settle(&mut supply, 0, [10.; 3])?;
    assert!(supply.monitors()[0].warning);
    assert_eq!(supply.delayers()[1].stop, Some(Stop::Interrupted));
    settle(&mut supply, 1_000_000_000, [10.; 3])?;
    assert_eq!(supply.monitors()[0], Status::IDLE);
    settle(&mut supply, 2_000_000_000, [10.; 3])?;
    assert!(supply.monitors()[0].warning);
    assert!(supply.monitors()[1].output_off);
    assert_eq!(supply.enabled(), [true, false, true]);
    Ok(())
}

#[test]
fn mixed_logic_skips_unused_terms_and_keeps_strict_boundaries() {
    let mut m = rule();
    let sample = Reading {
        volts: 5.,
        amperes: 0.5,
        watts: 2.5,
        ..Reading::idle(State::Cv)
    };
    assert!(m.matches(sample));
    m.power.value = 2.5;
    assert!(!m.matches(sample));
    // V OR (I AND P), with V true and P false.
    m.after_voltage = Join::Or;
    assert!(m.matches(sample));
    m.voltage.value = 5.;
    assert!(!m.matches(sample));
    m.after_current = Join::Or;
    assert!(m.matches(sample));
    m.current.comparison = Comparison::Off;
    assert!(!m.matches(sample));
    m.power.comparison = Comparison::Above;
    m.power.value = 2.;
    assert!(m.matches(sample));
    m.after_voltage = Join::And;
    assert!(!m.matches(sample));
    m.voltage.comparison = Comparison::Off;
    assert!(m.matches(sample));
}

#[test]
fn monitor_does_not_replace_protection_or_rearm_a_timer() -> Result<(), String> {
    let mut settings = Settings::default();
    let mut monitor = rule();
    monitor.response.output_off = true;
    monitor.response.beeper = true;
    settings.monitors = Box::new([Some(monitor); 3]);
    settings.channels[0].ovp_volts = Some(4.5);
    settings.channels[1].ocp_amperes = Some(0.4);
    settings.programs[2] = Some(Program {
        groups: vec![Group {
            volts: 5.,
            current_limit: 1.,
            seconds: 0.1,
        }],
        cycles: None,
        end: End::Last,
    });
    let mut supply = device(settings)?;
    supply.set_timer(2, true)?;
    settle(&mut supply, 0, [10.; 3])?;
    assert_eq!(supply.enabled(), [false; 3]);
    for (i, trip) in [Trip::Ovp, Trip::Ocp].into_iter().enumerate() {
        let status = supply.monitors()[i];
        assert!(!status.output_off && status.warning && status.beeper);
        assert_eq!(status.reading.and_then(|s| s.trip), Some(trip));
        assert_eq!(supply.readings()[i].trip, Some(trip));
        assert!(supply.set_enabled(i, true).is_err());
    }
    assert!(supply.monitors()[2].output_off);
    assert_eq!(supply.timers()[2].stop, Some(Stop::Interrupted));
    assert_eq!(supply.next_event(1), None);
    supply.reset();
    assert_eq!(supply.monitors(), [Status::IDLE; 3]);
    Ok(())
}

#[test]
fn invalid_compound_settings_are_atomic_and_legacy_profiles_have_no_monitors() -> Result<(), String>
{
    let mut settings = Settings::default();
    let mut json = serde_json::to_value(&settings).map_err(|why| why.to_string())?;
    json.as_object_mut()
        .ok_or("Missing settings")?
        .remove("monitors");
    let prior: Settings = serde_json::from_value(json).map_err(|why| why.to_string())?;
    assert_eq!(prior, settings);
    settings.monitors[2] = Some(rule());
    let mut supply = device(settings.clone())?;
    settle(&mut supply, 0, [10.; 3])?;
    let status = supply.monitors();
    let off = condition(Comparison::Off, 0.);
    for invalid in [
        Monitor {
            voltage: condition(Comparison::Above, 5.1),
            ..rule()
        },
        Monitor {
            current: condition(Comparison::Above, 3.1),
            ..rule()
        },
        Monitor {
            power: condition(Comparison::Below, 15.1),
            ..rule()
        },
        Monitor {
            power: condition(Comparison::Above, f64::NAN),
            ..rule()
        },
        Monitor {
            voltage: off,
            current: off,
            power: off,
            ..rule()
        },
        Monitor {
            response: Response {
                output_off: false,
                warning: false,
                beeper: false,
            },
            ..rule()
        },
    ] {
        settings.monitors[2] = Some(invalid);
        assert!(supply.configure(settings.clone()).is_err());
        assert_eq!(supply.monitors(), status);
    }
    settings.monitors[2] = Some(Monitor {
        enabled: false,
        ..rule()
    });
    supply.configure(settings)?;
    assert_eq!(supply.monitors(), [Status::IDLE; 3]);
    Ok(())
}
