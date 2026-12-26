use super::*;
use crate::{Load, Settings, State, Trip};
use tiara_circuit::spice_netlist::Netlist;
use tiara_simulation::instrument::{ChannelId, CircuitId, DcCircuit, InstrumentId, Port};

const CIRCUIT: CircuitId = CircuitId(4);
const MS: u64 = 1_000_000_000;
const SECOND: u64 = MS * 1000;

fn instrument(test: Test) -> Result<Load, String> {
    let instrument = InstrumentId {
        circuit: CIRCUIT,
        instance: 1,
    };
    let lead = CIRCUIT.connect(
        ChannelId {
            instrument,
            channel: 1,
        },
        Port::Terminals([Some("in".into()), Some("0".into())]),
    )?;
    let mut device = Load::new([lead])?;
    device.configure(Settings {
        test: Some(test),
        ..Settings::default()
    })?;
    device.set_all(true)?;
    Ok(device)
}

fn solve(load: &mut Load, tick: u64, volts: f64, ohms: f64) -> Result<(), String> {
    let mut circuit = DcCircuit::new(
        CIRCUIT,
        Netlist {
            lines: vec![format!("V1 hi 0 {volts}"), format!("R1 hi in {ohms}")],
            ..Netlist::default()
        },
    );
    for _ in 0..16 {
        let point = circuit.apply(&load.drives(tick)?)?;
        if !load.observe(tick, |id| point.terminal(id))? {
            return Ok(());
        }
    }
    Err("Diagnostic load did not settle".into())
}

fn near(actual: f64, expected: f64) {
    assert!((actual - expected).abs() <= 1e-8, "{actual} vs {expected}");
}

fn factory() -> Factory {
    Factory {
        mode: Mode::Cc,
        value: 1.,
        minimum: 4.,
        maximum: 6.,
        pass_tip: true,
        fail_tip: false,
        pass_sound: false,
        fail_sound: true,
    }
}

#[test]
fn factory_tracks_voltage_or_current_without_stepping_or_latching_a_verdict() -> Result<(), String>
{
    for mode in [Mode::Cc, Mode::Cv] {
        let settings = if mode == Mode::Cc {
            factory()
        } else {
            Factory {
                mode,
                value: 4.,
                minimum: 1.,
                maximum: 2.,
                ..factory()
            }
        };
        let mut load = instrument(Test::Factory(settings))?;
        // Check the two window edges, then a change of verdict and recovery.
        for (i, voltage, expected) in [
            (0, 5., Reason::Below),
            (1, 6., Reason::Pass),
            (2, 8., Reason::Pass),
            (3, 9., Reason::Above),
            (4, 7., Reason::Pass),
        ] {
            solve(&mut load, i * MS, voltage, 2.)?;
            let actual = load.test();
            let response = if mode == Mode::Cc {
                settings.value.mul_add(-2., voltage)
            } else {
                (voltage - settings.value) / 2.
            };
            near(actual.measured.ok_or("Missing factory response")?, response);
            near(
                actual.target.ok_or("Missing working point")?,
                settings.value,
            );
            assert_eq!(actual.reason, Some(expected));
            assert_eq!(actual.phase, Phase::Running);
            assert!(load.enabled()[0]);
            assert_eq!(load.next_event(i * MS + 1), None);
        }
        load.set_all(false)?;
        assert_eq!(load.test().reason, Some(Reason::Interrupted));
    }
    Ok(())
}

#[test]
fn factory_trip_overrides_the_previous_pass_and_profile_preserves_all_switches()
-> Result<(), String> {
    let test = Test::Factory(factory());
    let mut load = instrument(test)?;
    load.set_all(false)?;
    load.configure(Settings {
        test: Some(test),
        ovp_volts: Some(8.),
        ..Settings::default()
    })?;
    load.set_all(true)?;
    solve(&mut load, 0, 7., 2.)?;
    assert_eq!(load.test().reason, Some(Reason::Pass));
    solve(&mut load, MS, 9., 2.)?;
    assert_eq!(load.test().reason, Some(Reason::Protection));
    assert_eq!(load.test().measured, None);
    assert_eq!(load.readings()[0].trip, Some(Trip::Ovp));
    assert!(!load.enabled()[0]);
    let profile = serde_json::to_value(test).map_err(|why| why.to_string())?;
    assert_eq!(profile["passTip"], true);
    assert_eq!(profile["failTip"], false);
    assert_eq!(profile["passSound"], false);
    assert_eq!(profile["failSound"], true);
    for invalid in [
        Factory {
            mode: Mode::Cr,
            ..factory()
        },
        Factory {
            mode: Mode::Cv,
            value: 15.01,
            ..factory()
        },
        Factory {
            mode: Mode::Cv,
            maximum: 41.,
            ..factory()
        },
        Factory {
            value: 4.01,
            ..factory()
        },
        Factory {
            minimum: 7.,
            ..factory()
        },
        Factory {
            maximum: f64::NAN,
            ..factory()
        },
    ] {
        assert!(Test::Factory(invalid).validate(Range::Low).is_err());
    }
    Ok(())
}

fn limits() -> Protection {
    Protection {
        delay_seconds: 0.001,
        start: 0.5,
        step: 0.5,
        step_seconds: 0.002,
        trip_volts: 7.5,
        minimum: 1.4,
        maximum: 1.6,
        timeout_seconds: 0.006,
    }
}

#[test]
fn ocp_and_opp_classify_measured_source_trips_and_disable_input() -> Result<(), String> {
    // At 10 V behind 2 ohms, 1.5 A draws the source down to 7 V.
    // 8 W at the high-voltage root of V(10 - V) / 2 = 8 gives 8 V.
    for (power, result) in [(false, 1.5), (true, 8.)] {
        for (lower, upper, expected) in [
            (result + 0.1, result + 1., Reason::Below),
            (result - 0.1, result + 0.1, Reason::Pass),
            (result - 1., result - 0.1, Reason::Above),
        ] {
            let settings = Protection {
                minimum: lower,
                maximum: upper,
                ..limits()
            };
            let test = if power {
                Test::Opp(Protection {
                    start: 4.,
                    step: 2.,
                    trip_volts: 8.2,
                    ..settings
                })
            } else {
                Test::Ocp(settings)
            };
            let mut load = instrument(test)?;
            solve(&mut load, 0, 10., 2.)?;
            assert_eq!(load.test().phase, Phase::Delay);
            near(load.readings()[0].amperes, 0.);
            let mut last = 0;
            for tick in [MS, 3 * MS, 5 * MS] {
                assert_eq!(load.next_event(last + 1), Some(tick));
                assert!(load.enabled()[0]);
                solve(&mut load, tick, 10., 2.)?;
                last = tick;
            }
            assert_eq!(load.test().reason, Some(expected));
            near(load.test().measured.ok_or("Missing trip value")?, result);
            near(load.test().target.ok_or("Missing load step")?, result);
            assert!(load.drives(last)?.is_empty());
            assert_eq!(load.next_event(last + 1), None);
        }
    }
    Ok(())
}

#[test]
fn protection_timeout_has_no_spurious_step_or_measurement() -> Result<(), String> {
    for test in [Test::Ocp(limits()), Test::Opp(limits())] {
        let mut load = instrument(test)?;
        for tick in [0, MS, 3 * MS, 5 * MS] {
            solve(&mut load, tick, 12., 1.)?;
            assert!(load.enabled()[0]);
        }
        assert_eq!(load.next_event(5 * MS + 1), Some(7 * MS));
        solve(&mut load, 7 * MS, 12., 1.)?;
        assert_eq!(load.test().reason, Some(Reason::Timeout));
        assert_eq!(load.test().measured, None);
        assert_eq!(load.test().target, Some(1.5));
        assert!(!load.enabled()[0]);
    }
    Ok(())
}

#[test]
fn limited_source_reports_actual_trip_power_and_load_protection_is_distinct() -> Result<(), String>
{
    let p = Protection {
        start: 10.,
        minimum: 6.,
        maximum: 6.5,
        delay_seconds: 0.,
        trip_volts: 6.,
        ..limits()
    };
    let mut load = instrument(Test::Opp(p))?;
    solve(&mut load, 0, 10., 4.)?;
    assert_eq!(load.test().reason, Some(Reason::Pass));
    near(
        load.test().measured.ok_or("Missing power")?,
        100. / (4. * 4.),
    );
    assert_eq!(load.test().target, Some(10.));
    load.configure(Settings {
        test: Some(Test::Ocp(limits())),
        ocp_amperes: Some(0.3),
        ..Settings::default()
    })?;
    load.set_all(true)?;
    solve(&mut load, 1, 10., 2.)?;
    solve(&mut load, 1 + MS, 10., 2.)?;
    assert_eq!(load.test().reason, Some(Reason::Protection));
    assert_eq!(load.test().measured, None);
    assert_eq!(load.readings()[0].trip, Some(Trip::Ocp));
    Ok(())
}

fn battery(stop_volts: Option<f64>, stop_seconds: Option<f64>, stop_mah: Option<f64>) -> Test {
    Test::Battery {
        amperes: 1.,
        stop_volts,
        stop_seconds,
        stop_mah,
    }
}

#[test]
fn sparse_discharge_uses_integer_intervals_until_the_exact_time_cutoff() -> Result<(), String> {
    let mut load = instrument(battery(None, Some(288_000.), None))?;
    let origin = 17;
    let edge = 1_u64 << 53;
    let span = 288_000 * SECOND;
    for dt in [0, edge - 1, edge, edge + 1, span - 1] {
        solve(&mut load, origin + dt, 5., 1.)?;
        let state = load.test();
        assert_eq!(state.elapsed_ps, dt);
        assert_eq!(state.phase, Phase::Running);
        assert_eq!(load.next_event(origin + dt + 1), Some(origin + span));
        if dt >= edge {
            assert_eq!(serde_json::json!(state)["elapsedPs"], dt.to_string());
        }
    }
    solve(&mut load, origin + span, 5., 1.)?;
    assert_eq!(load.test().reason, Some(Reason::Time));
    near(load.test().mah, 80. * 1000.);
    assert!(instrument(battery(None, Some(1_000_001.), None)).is_err());
    Ok(())
}

#[test]
fn long_protection_delay_preserves_each_short_step() -> Result<(), String> {
    let mut load = instrument(Test::Ocp(Protection {
        delay_seconds: 99_999.,
        step_seconds: 1e-6,
        timeout_seconds: 2e-6,
        ..limits()
    }))?;
    let start = 1;
    let due = start + 99_999 * SECOND;
    solve(&mut load, start, 12., 1.)?;
    assert_eq!(load.next_event(start + 1), Some(due));
    solve(&mut load, due - 1, 12., 1.)?;
    assert_eq!(load.test().phase, Phase::Delay);
    for (offset, level) in [(0, 0.5), (999_999, 0.5), (1_000_000, 1.)] {
        solve(&mut load, due + offset, 12., 1.)?;
        near(load.readings()[0].amperes, level);
    }
    assert_eq!(load.next_event(due + 1_000_001), Some(due + 2_000_000));
    solve(&mut load, due + 2_000_000, 12., 1.)?;
    assert_eq!(load.test().reason, Some(Reason::Timeout));
    Ok(())
}

#[test]
fn sampled_battery_cutoffs_use_actual_current_and_restart_from_zero() -> Result<(), String> {
    // The 10-ohm battery plus 25 milliohms of load compliance limits
    // 5.0125 V to 0.5 A, independent of the requested 1 A.
    for (test, reason, duration) in [
        (battery(Some(0.02), None, None), Reason::Voltage, 0),
        (battery(None, Some(1.8), None), Reason::Time, 1800 * MS),
        (battery(None, None, Some(0.5)), Reason::Capacity, 3600 * MS),
        (
            battery(Some(0.001), Some(8.), Some(0.5)),
            Reason::Capacity,
            3600 * MS,
        ),
    ] {
        let mut load = instrument(test)?;
        let first = 100;
        solve(&mut load, first, 5.0125, 10.)?;
        if duration > 0 {
            near(load.readings()[0].amperes, 0.5);
            assert_eq!(load.next_event(first + 1), Some(first + duration));
            solve(&mut load, first + duration, 5.0125, 10.)?;
        }
        assert_eq!(load.test().reason, Some(reason));
        assert!(!load.enabled()[0]);
        let seconds = count(duration) / 1e12;
        near(load.test().elapsed_seconds, seconds);
        near(load.test().mah, 0.5 * seconds / 3.6);
        load.set_all(true)?;
        solve(&mut load, first + duration + 1, 5., 1.)?;
        assert_eq!(load.test().phase, Phase::Running);
        assert_eq!(load.test().reason, None);
        near(load.test().mah, 0.);
        near(load.test().elapsed_seconds, 0.);
    }
    Ok(())
}

#[test]
fn battery_counts_each_settled_interval_once_and_excludes_gated_time() -> Result<(), String> {
    let test = battery(None, Some(4.), None);
    let mut load = instrument(test)?;
    load.set_all(false)?;
    load.configure(Settings {
        test: Some(test),
        von_volts: 2.,
        ..Settings::default()
    })?;
    load.set_all(true)?;
    for (tick, volts) in [(0, 1.), (1, 5.), (2, 1.), (5, 1.), (6, 5.)] {
        solve(&mut load, tick * SECOND, volts, 1.)?;
        assert!(!load.commit());
    }
    near(load.test().elapsed_seconds, 1.);
    near(load.test().mah, 1. / 3.6);
    assert_eq!(load.next_event(6 * SECOND + 1), Some(9 * SECOND));
    solve(&mut load, 9 * SECOND, 5., 1.)?;
    assert_eq!(load.test().reason, Some(Reason::Time));
    near(load.test().mah, 4. / 3.6);
    Ok(())
}

#[test]
fn active_battery_checks_voltage_cutoff_before_rearming_von() -> Result<(), String> {
    let test = battery(Some(3.), None, None);
    let mut load = instrument(test)?;
    load.set_all(false)?;
    load.configure(Settings {
        test: Some(test),
        von_volts: 2.,
        ..Settings::default()
    })?;
    load.set_all(true)?;
    // A flat battery cannot start a discharge while the input is armed.
    solve(&mut load, 0, 1., 1.)?;
    assert_eq!(load.test().phase, Phase::Waiting);
    solve(&mut load, SECOND, 5., 1.)?;
    assert_eq!(load.test().phase, Phase::Running);
    // Now the source falls past both thresholds between acquisitions.
    solve(&mut load, 2 * SECOND, 1., 1.)?;
    assert_eq!(load.test().reason, Some(Reason::Voltage));
    assert!(!load.enabled()[0]);
    near(load.test().elapsed_seconds, 1.);
    near(load.test().mah, 1. / 3.6);
    Ok(())
}

#[test]
fn capacity_event_uses_the_first_tick_at_or_above_the_requested_charge() -> Result<(), String> {
    let mut load = instrument(battery(None, None, Some(100.2 / 3.6e12)))?;
    solve(&mut load, 0, 5., 1.)?;
    assert_eq!(load.next_event(1), Some(101));
    solve(&mut load, 100, 5., 1.)?;
    assert!(load.enabled()[0]);
    solve(&mut load, 101, 5., 1.)?;
    assert_eq!(load.test().reason, Some(Reason::Capacity));
    Ok(())
}

#[test]
fn charger_latches_cv_only_on_settled_readback_then_restarts_in_cc() -> Result<(), String> {
    let mut load = instrument(Test::Charger {
        amperes: 1.,
        volts: 4.,
    })?;
    // Open voltage exceeds the preset, yet 1 A through 2 ohms leaves
    // only 3 V, so a tentative solver reading must not latch CV.
    solve(&mut load, 0, 5., 2.)?;
    assert_eq!(load.test().phase, Phase::Cc);
    near(load.readings()[0].volts, 3.);
    solve(&mut load, MS, 7., 2.)?;
    assert_eq!(load.test().phase, Phase::Cv);
    near(load.readings()[0].volts, 4.);
    near(load.readings()[0].amperes, (7. - 4.) / 2.);
    assert!(!load.commit());
    solve(&mut load, 2 * MS, 3., 2.)?;
    assert_eq!(load.test().phase, Phase::Cv);
    assert_eq!(load.readings()[0].state, State::Limited);
    load.set_all(false)?;
    assert_eq!(load.test().reason, Some(Reason::Interrupted));
    load.set_all(true)?;
    solve(&mut load, 3 * MS, 5., 2.)?;
    assert_eq!(load.test().phase, Phase::Cc);
    near(load.test().elapsed_seconds, 0.);
    Ok(())
}

#[test]
fn invalid_tests_are_rejected_and_low_range_bounds_the_applied_step() -> Result<(), String> {
    for invalid in [
        Test::Ocp(Protection {
            step: 0.,
            ..limits()
        }),
        Test::Ocp(Protection {
            start: 4.1,
            ..limits()
        }),
        Test::Opp(Protection {
            minimum: 2.,
            ..limits()
        }),
        Test::Opp(Protection {
            timeout_seconds: f64::NAN,
            ..limits()
        }),
        battery(None, Some(0.), None),
        battery(None, None, Some(f64::INFINITY)),
        battery(Some(-1.), None, None),
        Test::Charger {
            amperes: 4.1,
            volts: 5.,
        },
    ] {
        assert!(invalid.validate(Range::Low).is_err());
    }
    let test = Test::Ocp(Protection {
        start: 3.9,
        ..limits()
    });
    test.validate(Range::Low)?;
    let value = test.point(&TestState::new(), 0, Range::Low);
    assert!(value.is_none());
    let mut state = TestState::new();
    state.advance(0);
    let step = test
        .point(&state, 3 * MS, Range::Low)
        .ok_or("Missing step")?;
    near(step.value, 4.);
    let json = serde_json::to_value(test).map_err(|why| why.to_string())?;
    assert_eq!(json["kind"], "ocp");
    assert_eq!(json["stepSeconds"], 0.002);
    assert_eq!(
        serde_json::from_value::<Test>(json).map_err(|e| e.to_string())?,
        test
    );
    Ok(())
}
