use super::*;

fn delayed(end: DelayEnd) -> Result<Supply, String> {
    let mut device = device(End::Last, None)?;
    let mut s = device.settings();
    s.delays[0] = Some(Delay {
        groups: vec![
            DelayGroup {
                enabled: false,
                seconds: 0.00025,
            },
            DelayGroup {
                enabled: true,
                seconds: 0.0005,
            },
        ],
        cycles: Some(2),
        end,
        condition: None,
    });
    device.configure(s)?;
    Ok(device)
}

#[test]
fn delayer_runs_from_off_and_repeats_at_exact_ticks_without_reprogramming() -> Result<(), String> {
    for (end, finish) in [
        (DelayEnd::On, true),
        (DelayEnd::Off, false),
        (DelayEnd::Last, true),
    ] {
        let mut d = delayed(end)?;
        let original = d.settings();
        let start = 41;
        d.set_delayer(0, true)?;
        for (elapsed, on, cycle, group) in [
            (0, false, 1, 0),
            (250, true, 1, 1),
            (750, false, 2, 0),
            (1000, true, 2, 1),
            (1500, finish, 2, 1),
        ] {
            let tick = start + elapsed * 1_000_000_u64;
            assert_eq!(d.next_event(start), Some(tick));
            let prior = d.delayers();
            assert_eq!(d.drives(tick)?.len(), usize::from(on));
            assert_eq!(d.delayers(), prior);
            settle(&mut d, tick, 10.)?;
            settle(&mut d, tick, 10.)?;
            let cursor = d.delayers()[0];
            assert_eq!((cursor.cycle, cursor.group), (cycle, Some(group)));
            assert_eq!(d.enabled(), [on, false, false]);
            assert_eq!(d.settings(), original);
            if on {
                check(d.readings()[0], State::Cv, 5., 0.5);
            }
        }
        assert_eq!(d.delayers()[0].stop, Some(Stop::Finished));
        assert_eq!(d.next_event(start), None);
    }
    Ok(())
}

#[test]
fn delayer_excludes_armed_timers_and_manual_controls_cancel_the_schedule() -> Result<(), String> {
    let mut d = delayed(DelayEnd::On)?;
    let mut s = d.settings();
    s.delays[2] = s.delays[0].clone();
    d.configure(s.clone())?;
    d.set_timer(0, true)?;
    assert!(d.set_delayer(2, true).is_err());
    d.set_timer(0, false)?;
    d.set_delayer(2, true)?;
    assert!(d.set_timer(0, true).is_err());
    d.set_delayer(0, true)?;
    s.delays[0] = None;
    assert!(d.configure(s).is_err());
    settle(&mut d, 0, 10.)?;
    let prior = d.delayers();
    assert!(d.drives(250_000_001).is_err());
    assert!(d.observe(250_000_000, |_| None).is_err());
    assert_eq!(d.delayers(), prior);
    d.set_enabled(0, true)?;
    assert_eq!(d.delayers()[0].stop, Some(Stop::Interrupted));
    assert!(d.delayers()[2].enabled);
    d.set_all(false)?;
    assert_eq!(d.next_event(1), None);
    assert_eq!(d.enabled(), [false; 3]);
    d.reset();
    assert_eq!(d.delayers(), [DelayCursor::OFF; 3]);
    Ok(())
}

#[test]
fn delayer_tests_the_regulated_point_and_never_resurrects_a_tripped_output() -> Result<(), String> {
    for (quantity, value) in [
        (Quantity::Voltage, 1.5),
        (Quantity::Current, 0.7),
        (Quantity::Power, 0.7),
    ] {
        let mut d = delayed(DelayEnd::Off)?;
        let mut s = d.settings();
        s.channels[0].current_limit = 0.5;
        let delay = s.delays[0].as_mut().ok_or("Missing delay")?;
        delay.cycles = None;
        delay.condition = Some(Condition {
            quantity,
            comparison: Comparison::Above,
            value,
        });
        d.configure(s)?;
        d.set_delayer(0, true)?;
        settle(&mut d, 0, 2.)?;
        // The intermediate 5 V solution at 2.5 A must not fire the stop.
        settle(&mut d, 250_000_000, 2.)?;
        check(d.readings()[0], State::Cc, 1., 0.5);
        assert!(d.delayers()[0].enabled);
        settle(&mut d, 250_000_001, 10.)?;
        if quantity == Quantity::Current {
            assert!(d.delayers()[0].enabled);
        } else {
            assert_eq!(d.delayers()[0].stop, Some(Stop::Condition));
            assert_eq!(d.enabled(), [false; 3]);
        }
    }
    let mut d = delayed(DelayEnd::On)?;
    let mut s = d.settings();
    s.channels[0].ocp_amperes = Some(0.25);
    s.tracking.channels = [true, false];
    s.tracking.output = true;
    s.delays[1] = s.delays[0].clone();
    d.configure(s)?;
    assert!(d.set_delayer(1, true).is_err());
    d.set_delayer(0, true)?;
    settle(&mut d, 0, 10.)?;
    settle(&mut d, 250_000_000, 10.)?;
    assert_eq!(d.delayers()[0].stop, Some(Stop::Protection));
    assert_eq!(d.readings()[0].trip, Some(Trip::Ocp));
    assert_eq!(d.enabled(), [false, true, false]);
    assert!(d.set_delayer(0, true).is_err());
    Ok(())
}

#[test]
fn below_threshold_ends_an_infinite_sequence_in_the_requested_state() -> Result<(), String> {
    for (end, on) in [(DelayEnd::On, true), (DelayEnd::Last, false)] {
        let mut d = delayed(end)?;
        let mut s = d.settings();
        let delay = s.delays[0].as_mut().ok_or("Missing delay")?;
        delay.cycles = None;
        delay.condition = Some(Condition {
            quantity: Quantity::Current,
            comparison: Comparison::Below,
            value: 0.1,
        });
        d.configure(s)?;
        d.set_delayer(0, true)?;
        settle(&mut d, 0, 10.)?;
        assert_eq!(d.delayers()[0].stop, Some(Stop::Condition));
        assert_eq!(d.enabled()[0], on);
    }
    Ok(())
}

#[test]
fn delayer_compares_each_measurement_strictly_in_both_directions() -> Result<(), String> {
    for (quantity, at_limit) in [
        (Quantity::Voltage, 5.),
        (Quantity::Current, 0.5),
        (Quantity::Power, 2.5),
    ] {
        for comparison in [Comparison::Above, Comparison::Below] {
            let mut d = delayed(DelayEnd::Last)?;
            let mut settings = d.settings();
            let delay = settings.delays[0].as_mut().ok_or("Missing delay")?;
            delay.groups[0].enabled = true;
            delay.condition = Some(Condition {
                quantity,
                comparison,
                value: at_limit,
            });
            d.configure(settings)?;
            d.set_delayer(0, true)?;
            let mut point = TerminalReading {
                volts: 5.,
                amperes: -0.5,
            };
            d.observe(0, |_| Some(point))?;
            assert!(d.delayers()[0].enabled);
            let factor = if comparison == Comparison::Above {
                1.1
            } else {
                0.9
            };
            point.volts *= factor;
            point.amperes *= factor;
            d.observe(1, |_| Some(point))?;
            assert_eq!(d.delayers()[0].stop, Some(Stop::Condition));
            assert!(d.enabled()[0]);
        }
    }
    Ok(())
}

#[test]
fn maximum_delay_profile_round_trips_without_rearming() -> Result<(), String> {
    let mut d = delayed(DelayEnd::Last)?;
    let mut s = d.settings();
    let group = DelayGroup {
        enabled: true,
        seconds: 0.001,
    };
    s.delays[2] = Some(Delay {
        groups: vec![group; 2048],
        cycles: Some(99_999),
        end: DelayEnd::On,
        condition: None,
    });
    d.configure(s.clone())?;
    d.set_delayer(2, true)?;
    let saved = serde_json::to_string(&d.settings()).map_err(|why| why.to_string())?;
    let profile: Settings = serde_json::from_str(&saved).map_err(|why| why.to_string())?;
    assert_eq!(profile, s);
    let mut other = Supply::new(ports(2)?)?;
    other.configure(profile)?;
    assert_eq!(other.delayers(), [DelayCursor::OFF; 3]);
    for (len, cycles, seconds, limit) in [
        (0, 1, 1., 0.),
        (2049, 1, 1., 0.),
        (2, 0, 1., 0.),
        (2, 100_000, 1., 0.),
        (2, 2, 0., 0.),
        (2, 2, f64::NAN, 0.),
        (2, 2, 1., 15.1),
    ] {
        let mut invalid = s.clone();
        invalid.delays[2] = Some(Delay {
            groups: vec![DelayGroup { seconds, ..group }; len],
            cycles: Some(cycles),
            end: DelayEnd::Off,
            condition: Some(Condition {
                quantity: Quantity::Power,
                comparison: Comparison::Above,
                value: limit,
            }),
        });
        assert!(other.configure(invalid).is_err());
    }
    assert_eq!(other.settings(), s);
    Ok(())
}

fn program(end: End, cycles: Option<u32>) -> Program {
    Program {
        end,
        cycles,
        groups: vec![
            Group {
                volts: 3.,
                current_limit: 1.,
                seconds: 1e-6,
            },
            Group {
                volts: 12.,
                current_limit: 0.6,
                seconds: 2e-6,
            },
        ],
    }
}

fn device(end: End, cycles: Option<u32>) -> Result<Supply, String> {
    let mut device = Supply::new(ports(1)?)?;
    let mut settings = device.settings();
    settings.programs[0] = Some(program(end, cycles));
    device.configure(settings)?;
    Ok(device)
}

#[test]
fn one_way_and_two_way_tracking_preserve_current_limits_and_protection() -> Result<(), String> {
    for (mode, channels, leader) in [
        (TrackingMode::Independent, [true, false], 0),
        (TrackingMode::Independent, [false, true], 1),
        (TrackingMode::Synchronous, [true, true], 0),
        (TrackingMode::Synchronous, [true, true], 1),
        (TrackingMode::Independent, [true, true], 1),
    ] {
        let other = 1 - leader;
        let mut device = Supply::new(ports(1)?)?;
        let mut settings = device.settings();
        settings.tracking = Tracking {
            mode,
            channels,
            output: true,
        };
        settings.channels[leader].volts = 12.;
        settings.channels[1].current_limit = 0.4;
        device.configure(settings)?;
        if !channels[other] {
            let mut bad = device.settings();
            bad.channels[other].volts = 1.;
            assert!(device.configure(bad).is_err());
            assert!(device.set_enabled(other, true).is_err());
        }
        device.set_enabled(leader, true)?;
        assert_eq!(device.enabled(), [true, true, false]);
        settle(&mut device, 1, 10.)?;
        let [a, b, _] = device.readings();
        check(a, State::Cc, 10., 1.);
        check(b, State::Cc, 8., 0.4);
        let mut settings = device.settings();
        settings.tracking.output = false;
        settings.channels[leader].volts = 6.;
        settings.channels[1].ocp_amperes = Some(0.25);
        device.configure(settings)?;
        device.set_enabled(other, false)?;
        assert!(device.enabled()[leader]);
        device.set_all(true)?;
        settle(&mut device, 2, 10.)?;
        let [a, b, c] = device.readings();
        check(a, State::Cv, 6., 0.6);
        assert_eq!(b.trip, Some(Trip::Ocp));
        check(c, State::Cv, 5., 0.1);
        assert_eq!(device.enabled(), [true, false, true]);
    }
    Ok(())
}

#[test]
fn long_groups_preserve_one_picosecond_transitions_and_cursor_times() -> Result<(), String> {
    let origin = 123;
    let due = origin + 99_999 * 1_000_000_000_000_u64;
    for delay in [false, true] {
        let mut d = device(End::Off, Some(1))?;
        let mut settings = d.settings();
        if delay {
            settings.delays[0] = Some(Delay {
                groups: vec![
                    DelayGroup {
                        enabled: false,
                        seconds: 99_999.,
                    },
                    DelayGroup {
                        enabled: true,
                        seconds: 1e-12,
                    },
                ],
                cycles: Some(1),
                end: DelayEnd::Off,
                condition: None,
            });
            d.configure(settings)?;
            d.set_delayer(0, true)?;
        } else {
            let timer = settings.programs[0].as_mut().ok_or("Missing timer")?;
            timer.groups[0].seconds = 99_999.;
            timer.groups[1].seconds = 1e-12;
            d.configure(settings)?;
            d.set_timer(0, true)?;
            d.set_enabled(0, true)?;
        }
        let cursor = |s: &Supply| {
            if delay {
                s.delayers()[0]
            } else {
                s.timers()[0]
            }
        };
        settle(&mut d, origin, 10.)?;
        assert_eq!(d.next_event(origin + 1), Some(due));
        assert_eq!(serde_json::json!(cursor(&d))["nextPs"], due.to_string());
        settle(&mut d, due - 1, 10.)?;
        assert_eq!(cursor(&d).group, Some(0));
        assert!(d.drives(due + 1).is_err());
        settle(&mut d, due, 10.)?;
        assert_eq!(cursor(&d).group, Some(1));
        assert_eq!(
            serde_json::json!(cursor(&d))["nextPs"],
            (due + 1).to_string()
        );
        assert!(d.enabled()[0]);
        settle(&mut d, due + 1, 10.)?;
        assert_eq!(cursor(&d).stop, Some(Stop::Finished));
        assert!(serde_json::json!(cursor(&d))["nextPs"].is_null());
        assert!(!d.enabled()[0]);
        assert!(d.drives(due).is_err());
    }
    Ok(())
}

#[test]
fn timer_visits_every_boundary_once_and_never_uses_wall_time() -> Result<(), String> {
    for end in [End::Off, End::Last] {
        let mut device = device(end, Some(2))?;
        device.set_timer(0, true)?;
        assert_eq!(device.next_event(5), None);
        settle(&mut device, 99, 10.)?;
        assert!(device.timers()[0].group.is_none());
        device.set_enabled(0, true)?;
        assert_eq!(device.next_event(100), Some(100));
        assert!(device.observe(100, |_| None).is_err());
        assert!(device.timers()[0].group.is_none());
        for cycle in 0..2 {
            let start = 100 + cycle * 3_000_000;
            settle(&mut device, start, 10.)?;
            assert_eq!(device.timers()[0].cycle, cycle + 1);
            assert_eq!(device.timers()[0].group, Some(0));
            assert_eq!(device.next_event(0), Some(start + 1_000_000));
            assert!(device.drives(start + 1_000_001).is_err());
            settle(&mut device, start + 999_999, 10.)?;
            check(device.readings()[0], State::Cv, 3., 0.3);
            // The CV→CC retry at this tick cannot advance to another group.
            settle(&mut device, start + 1_000_000, 10.)?;
            check(device.readings()[0], State::Cc, 6., 0.6);
            assert_eq!(device.timers()[0].group, Some(1));
            assert_eq!(device.next_event(0), Some(start + 3_000_000));
        }
        settle(&mut device, 6_000_100, 10.)?;
        assert_eq!(device.timers()[0].stop, Some(Stop::Finished));
        assert_eq!(device.enabled()[0], end == End::Last);
        if end == End::Last {
            check(device.readings()[0], State::Cc, 6., 0.6);
        }
        assert!(device.next_event(0).is_none());
    }
    Ok(())
}

#[test]
fn continuous_timing_interruption_locking_and_rearming() -> Result<(), String> {
    let mut d = device(End::Off, None)?;
    d.set_enabled(0, true)?;
    d.set_timer(0, true)?;
    let mut bad = d.settings();
    bad.channels[0].current_limit = 2.;
    assert!(d.configure(bad).is_err());
    let mut bad = d.settings();
    bad.programs[0] = None;
    assert!(d.configure(bad).is_err());
    let mut valid = d.settings();
    valid.channels[1].current_limit = 2.;
    d.configure(valid)?;
    for tick in [0, 1_000_000, 3_000_000, 4_000_000] {
        settle(&mut d, tick, 10.)?;
    }
    assert_eq!(d.timers()[0].cycle, 2);
    d.set_timer(0, false)?;
    assert_eq!(d.timers()[0].stop, Some(Stop::Interrupted));
    settle(&mut d, 9_000_000, 10.)?;
    check(d.readings()[0], State::Cc, 6., 0.6);
    d.set_timer(0, true)?;
    settle(&mut d, 9_000_001, 10.)?;
    check(d.readings()[0], State::Cv, 3., 0.3);
    d.set_enabled(0, false)?;
    assert!(!d.timers()[0].enabled);
    d.set_enabled(0, true)?;
    d.set_timer(0, true)?;
    let mut pins = ports(1)?;
    pins[0] = CIRCUIT.connect(pins[0].channel(), Port::Terminals([None, None]))?;
    d.reconnect(pins)?;
    assert!(!d.enabled()[0] && !d.timers()[0].enabled);
    Ok(())
}

#[test]
fn protection_terminates_only_the_tripped_timer_and_reset_disarms_all() -> Result<(), String> {
    let mut d = device(End::Last, None)?;
    let mut settings = d.settings();
    settings.programs[1] = Some(program(End::Off, None));
    settings.channels[0].ocp_amperes = Some(0.5);
    d.configure(settings)?;
    d.set_all(true)?;
    d.set_timer(0, true)?;
    d.set_timer(1, true)?;
    for tick in [0, 1_000_000] {
        settle(&mut d, tick, 10.)?;
    }
    assert_eq!(d.timers()[0].stop, Some(Stop::Protection));
    assert_eq!(d.readings()[0].trip, Some(Trip::Ocp));
    assert!(d.timers()[1].enabled);
    assert!(d.set_timer(0, true).is_err());
    d.reset();
    assert!(!d.timers().iter().any(|t| t.enabled));
    Ok(())
}

#[test]
fn tracking_leader_can_drive_a_timer_without_copying_current_limit() -> Result<(), String> {
    let mut d = device(End::Off, Some(1))?;
    let mut settings = d.settings();
    settings.tracking = Tracking {
        mode: TrackingMode::Synchronous,
        channels: [true, true],
        output: true,
    };
    settings.programs[1] = Some(program(End::Last, None));
    d.configure(settings)?;
    d.set_timer(0, true)?;
    assert!(d.set_timer(1, true).is_err());
    d.set_enabled(0, true)?;
    for tick in [0, 1_000_000] {
        settle(&mut d, tick, 10.)?;
    }
    check(d.readings()[0], State::Cc, 6., 0.6);
    check(d.readings()[1], State::Cv, 12., 0.6);
    settle(&mut d, 3_000_000, 10.)?;
    assert_eq!(d.enabled(), [false; 3]);
    Ok(())
}

#[test]
fn profiles_round_trip_both_extremes_without_rearming_outputs() -> Result<(), String> {
    let mut d = device(End::Off, None)?;
    let mut s = d.settings();
    let group = Group {
        volts: 5.,
        current_limit: 3.,
        seconds: 0.001,
    };
    s.programs[2] = Some(Program {
        groups: vec![group; 2048],
        cycles: Some(99_999),
        end: End::Last,
    });
    d.configure(s.clone())?;
    d.set_all(true)?;
    d.set_timer(2, true)?;
    let stored = serde_json::to_value(d.settings()).map_err(|why| why.to_string())?;
    let profile: Settings =
        serde_json::from_value(stored.clone()).map_err(|why| why.to_string())?;
    assert_eq!(profile, s);
    let mut other = Supply::new(ports(2)?)?;
    other.configure(profile)?;
    assert_eq!(other.enabled(), [false; 3]);
    assert_eq!(other.timers(), [Cursor::OFF; 3]);
    let legacy: Settings =
        serde_json::from_value(serde_json::json!({"channels":stored["channels"]}))
            .map_err(|why| why.to_string())?;
    assert_eq!(legacy, Settings::default());
    for (len, cycles, volts, seconds) in [
        (0, 1, 5., 1.),
        (2049, 1, 5., 1.),
        (1, 0, 5., 1.),
        (1, 100_000, 5., 1.),
        (1, 1, 5.1, 1.),
        (1, 1, 5., 0.),
        (1, 1, 5., f64::NAN),
    ] {
        let mut invalid = s.clone();
        invalid.programs[2] = Some(Program {
            groups: vec![
                Group {
                    volts,
                    seconds,
                    ..group
                };
                len
            ],
            cycles: Some(cycles),
            end: End::Off,
        });
        assert!(other.configure(invalid).is_err());
    }
    assert_eq!(other.settings(), s);
    Ok(())
}
