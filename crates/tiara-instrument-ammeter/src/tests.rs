use super::*;
use tiara_circuit::spice_netlist::{Netlist, TransientInitialState};
use tiara_simulation::{
    ac_solver,
    instrument::{
        Acquisition, ChannelId, CircuitId, Clock, DcCircuit, InstrumentId, Sample,
        TransientOptions, split_ac_nodal_samples,
    },
};

const CIRCUIT: CircuitId = CircuitId(7);

#[test]
fn recording_counts_complete_conversions_and_pauses_only_this_meter() -> Result<(), String> {
    use tiara_simulation::instrument::Statistic;
    let mut first = Meter::new(connection(1, "Va")?)?;
    let mut other = Meter::new(connection(2, "Vb")?)?;
    let mut clock = Clock::new(CIRCUIT);
    assert!(first.control_statistics(QuickControl::Cycle).is_err());
    for (tick, signed) in [(0, -4.), (1, 7.), (2, 200.), (3, -6.)] {
        let frames = [clock.capture(
            tick,
            [
                (first.connection(), Sample::Amperes(signed)),
                (other.connection(), Sample::Amperes(-signed)),
            ],
        )?];
        first.update(&frames)?;
        other.update(&frames)?;
        if tick == 0 {
            first.control_statistics(QuickControl::Cycle)?;
            other.control_statistics(QuickControl::Cycle)?;
        }
        if tick == 1 {
            first.set_hold(true);
        }
        if tick == 2 {
            first.set_hold(false);
        }
    }
    let record = first.statistics().ok_or("Missing recording")?;
    assert_eq!(record.selected, Statistic::Maximum);
    assert_eq!(record.count, 3);
    assert!((record.minimum + 6.).abs() < 1e-10);
    assert!((record.maximum - 7.).abs() < 1e-10);
    assert!((record.average + 1.).abs() < 1e-10);
    assert!(first.update(&[]).is_err());
    assert_eq!(first.statistics(), Some(record));
    for expected in [
        Statistic::Minimum,
        Statistic::Average,
        Statistic::Present,
        Statistic::Maximum,
    ] {
        first.control_statistics(QuickControl::Cycle)?;
        assert_eq!(
            first.statistics().map(|s| (s.selected, s.count)),
            Some((expected, 3))
        );
    }
    first.configure(AC);
    assert!(first.statistics().is_none());
    for step in [4, 8] {
        let window = (step..step + 4)
            .map(|i| {
                clock.capture(
                    i,
                    [(
                        first.connection(),
                        Sample::Amperes(if i % 2 == 0 { -2. } else { 2. }),
                    )],
                )
            })
            .collect::<Result<Vec<_>, _>>()?;
        first.update(&window)?;
        if step == 4 {
            first.control_statistics(QuickControl::Cycle)?;
        }
    }
    assert_eq!(first.statistics().map(|s| s.count), Some(2));
    first.control_statistics(QuickControl::Clear)?;
    assert!(first.statistics().is_none());
    assert_eq!(other.statistics().map(|s| s.count), Some(4));
    Ok(())
}
const AC: Settings = Settings { mode: Mode::AcRms };

fn connection(instance: u64, branch: &str) -> Result<Connection, String> {
    CIRCUIT.connect(
        ChannelId {
            instrument: InstrumentId {
                circuit: CIRCUIT,
                instance,
            },
            channel: 0,
        },
        Port::Branch(branch.into()),
    )
}

fn circuit(lines: &[&str]) -> Netlist {
    Netlist {
        lines: lines.iter().map(|line| (*line).to_owned()).collect(),
        ..Netlist::default()
    }
}

fn check(reading: Reading, expected: f64) {
    let Reading::Value { amperes } = reading else {
        panic!("Expected {expected} A, got {reading:?}");
    };
    assert!(
        (amperes - expected).abs() < 1e-10,
        "{amperes} vs {expected}"
    );
}

#[test]
fn branch_orientation_and_explicit_series_burden_determine_load_current() -> Result<(), String> {
    let mut meter = Meter::new(connection(1, "vSense")?)?;
    assert_eq!(meter.settings(), Settings::default());
    assert_eq!(meter.reading(), Reading::Waiting);
    for (tick, branch, shunt, sign) in [
        (0, "Vsense in load 0", None, 1.0),
        (1, "Vsense load in 0", None, -1.0),
        (2, "Vsense in lead 0", Some(0.25), 1.0),
    ] {
        let mut deck = circuit(&["Vdrive in 0 12", branch, "Rload load 0 4"]);
        if let Some(ohms) = shunt {
            deck.lines.push(format!("Rburden lead load {ohms}"));
        }
        let mut dc = DcCircuit::new(CIRCUIT, deck);
        let point = dc.apply(&[])?.point()?;
        let expected = 12.0 / (4.0 + shunt.unwrap_or_default());
        check(meter.update_point(tick, &point)?, sign * expected);
        let (load_volts, _) = point.voltage("load", "0")?;
        assert!(f64::mul_add(expected, -4.0, load_volts).abs() < 1e-10);
        let (drop, _) = point.voltage("in", if shunt.is_some() { "lead" } else { "load" })?;
        assert!(f64::mul_add(expected, -BURDEN_OHMS, drop).abs() < 1e-10);
    }
    Ok(())
}

#[test]
fn offset_sine_matches_ac_phasor_and_transient_rms() -> Result<(), String> {
    let mut meter = Meter::new(connection(1, "Vsense")?)?;
    let mut deck = circuit(&[
        "Vdrive in 0 SIN(6 8 100)",
        "Vsense in load 0",
        "Rload load 0 4",
    ]);
    let mut host = Acquisition::transient(
        CIRCUIT,
        deck.clone(),
        None,
        TransientOptions {
            initial_state: TransientInitialState::Zero,
            integration: None,
            max_step_seconds: None,
        },
    )?;
    let ticks = (0..64)
        .map(|n| n * 10_000_000_000_u64 / 64)
        .collect::<Vec<_>>();
    let job = host.prepare_batch(&ticks, vec![], vec![meter.connection().clone()])?;
    let frames = host.finish_batch(job.execute())?;
    check(meter.update(&frames)?, 6.0 / 4.0);
    meter.configure(AC);
    assert!(meter.update(&frames).is_err());
    meter.reset();
    assert_eq!(meter.settings(), AC);
    let expected = 8.0 / 4.0 / 2.0_f64.sqrt();
    check(meter.update(&frames)?, expected);

    let frequency = ac_solver::prepare_harmonic_sources(&mut deck)?;
    let table = ac_solver::ac_nodal(&deck, frequency).map_err(|why| why.to_string())?;
    let (voltages, currents) = split_ac_nodal_samples(table)?;
    let point = NodalPoint::new(CIRCUIT, &voltages.columns, &voltages.rows, &currents)?;
    let tick = 10_000_000_000;
    check(meter.update_point(tick, &point)?, expected);
    meter.configure(Settings {
        mode: Mode::TotalRms,
    });
    assert!(
        meter
            .update_point(tick + 1, &point)
            .is_err_and(|e| e.contains("DC offset"))
    );
    meter.configure(AC);
    assert!(meter.update_point(tick, &point).is_err());
    meter.configure(Settings::default());
    assert!(meter.update_point(tick + 1, &point).is_err());
    Ok(())
}

#[test]
fn total_current_rms_includes_bias_and_preserves_ac_only_profiles() -> Result<(), String> {
    let probe = connection(1, "Vsense")?;
    let mut device = Meter::new(probe.clone())?;
    let mut clock = Clock::new(CIRCUIT);
    let total = Settings {
        mode: Mode::TotalRms,
    };
    let legacy: Settings =
        serde_json::from_str(r#"{"mode":"acRms","range":"a6"}"#).map_err(|why| why.to_string())?;
    assert_eq!(legacy, AC);
    for sign in [1., -1.] {
        let frames = (0_u32..128)
            .map(|i| {
                let phase = std::f64::consts::TAU * f64::from(i) / 128.;
                let amperes = (4. * std::f64::consts::SQRT_2).mul_add(phase.sin(), 3.);
                clock.capture(u64::from(i), [(&probe, Sample::Amperes(sign * amperes))])
            })
            .collect::<Result<Vec<_>, _>>()?;
        for (settings, expected) in [(Settings::default(), sign * 3.), (legacy, 4.), (total, 5.)] {
            device.reset();
            device.configure(settings);
            check(device.update(&frames)?, expected);
        }
        device.set_hold(true);
        let constant = [128_u64, 129]
            .map(|i| clock.capture(i, [(&probe, Sample::Amperes(-2.))]))
            .into_iter()
            .collect::<Result<Vec<_>, _>>()?;
        check(device.update(&constant)?, 5.);
        device.set_hold(false);
        check(device.reading(), 2.);
        clock = Clock::new(CIRCUIT);
    }
    Ok(())
}

#[test]
fn current_counter_uses_real_branch_crossings_and_keeps_each_hold_local() -> Result<(), String> {
    let left = connection(1, "Va")?;
    let right = connection(2, "Vb")?;
    let mut a = Meter::new(left.clone())?;
    let mut b = Meter::new(right.clone())?;
    let frequency = Settings {
        mode: Mode::Frequency,
    };
    a.configure(frequency);
    b.configure(frequency);
    let mut clock = Clock::new(CIRCUIT);
    for window in 0..5_u32 {
        let frames = (window * 128..(window + 1) * 128)
            .map(|i| {
                let x = std::f64::consts::TAU * f64::from(i) / 128.;
                let y = if window < 2 { x.sin() } else { (2. * x).sin() };
                let bias = if window < 2 { 2. } else { 0. };
                clock.capture(
                    u64::from(i) * 156_250_000,
                    [
                        (&left, Sample::Amperes(y)),
                        (&right, Sample::Amperes(x.sin() + bias)),
                    ],
                )
            })
            .collect::<Result<Vec<_>, _>>()?;
        let first = a.update(&frames)?;
        let second = b.update(&frames)?;
        if window == 0 {
            assert_eq!(first, Reading::Waiting);
        }
        if window < 2 {
            assert_eq!(second, Reading::Waiting);
        }
        if window >= 1 {
            assert!(matches!(first, Reading::Frequency { hertz } if (hertz - 50.).abs() < 1e-8));
            a.set_hold(true);
        }
        if window == 4 {
            assert!(matches!(second, Reading::Frequency { hertz } if (hertz - 50.).abs() < 1e-8));
            a.set_hold(false);
            assert!(
                matches!(a.reading(), Reading::Frequency { hertz } if (hertz - 100.).abs() < 1e-8)
            );
            a.configure(AC);
            a.reset();
            check(a.update(&frames)?, std::f64::consts::FRAC_1_SQRT_2);
        }
    }
    Ok(())
}

#[test]
fn signed_measurements_cross_legacy_limits() -> Result<(), String> {
    let probe = connection(1, "Vsense")?;
    let mut meter = Meter::new(probe.clone())?;
    let mut clock = Clock::new(CIRCUIT);
    for (tick, current) in [(0, 0.0), (1, -6.0), (2, 6.001), (3, -1e15), (4, 1e-24)] {
        let frame = clock.capture(tick, [(&probe, Sample::Amperes(current))])?;
        assert_eq!(meter.update(&[frame])?, Reading::Value { amperes: current });
    }
    Ok(())
}

#[test]
fn independent_branches_hold_and_release_without_pausing_acquisition() -> Result<(), String> {
    let a = connection(1, "Vleft")?;
    let b = connection(2, "Vright")?;
    let mut left = Meter::new(a.clone())?;
    let mut right = Meter::new(b.clone())?;
    let mut clock = Clock::new(CIRCUIT);
    for (tick, drive) in [(0, 6.0), (1, 0.0), (2, 12.0)] {
        let frames = [clock.capture(
            tick,
            [
                (&a, Sample::Amperes(drive / 4.0)),
                (&b, Sample::Amperes(-drive / 3.0)),
            ],
        )?];
        check(left.update(&frames)?, 6.0 / 4.0);
        left.set_hold(true);
        assert!(left.is_held());
        check(right.update(&frames)?, -drive / 3.0);
        assert!(!right.is_held());
    }
    left.set_hold(false);
    check(left.reading(), 12.0 / 4.0);
    left.set_hold(true);
    left.configure(AC);
    assert!(!left.is_held());
    assert_eq!(left.reading(), Reading::Waiting);
    check(right.reading(), -12.0 / 3.0);
    Ok(())
}

#[test]
fn refuses_parallel_digital_foreign_and_missing_branches() -> Result<(), String> {
    let branch = connection(1, "Vsense")?;
    for port in [
        Port::Terminals([Some("in".into()), Some("0".into())]),
        Port::Terminals([Some("in".into()), None]),
        Port::Digital(1),
    ] {
        assert!(Meter::new(CIRCUIT.connect(branch.channel(), port)?).is_err());
    }
    assert!(connection(1, "").is_err());
    let mut meter = Meter::new(branch)?;
    let deck = circuit(&["Vdrive in 0 5", "Vsense in load 0", "R1 load 0 2"]);
    let mut foreign = DcCircuit::new(CircuitId(8), deck.clone());
    assert!(
        meter
            .update_point(0, &foreign.apply(&[])?.point()?)
            .is_err()
    );
    let mut dc = DcCircuit::new(CIRCUIT, deck);
    let point = dc.apply(&[])?.point()?;
    let mut missing = Meter::new(connection(2, "Vabsent")?)?;
    assert!(
        missing
            .update_point(0, &point)
            .is_err_and(|e| e.contains("Vabsent"))
    );
    assert!(meter.update_point(LAST_TICK + 1, &point).is_err());
    check(meter.update_point(0, &point)?, 5.0 / 2.0);
    Ok(())
}

#[test]
fn bad_batches_leave_display_and_time_available_for_retry() -> Result<(), String> {
    let probe = connection(1, "Vsense")?;
    let other = connection(2, "Vother")?;
    let mut meter = Meter::new(probe.clone())?;
    meter.configure(AC);
    let sample = |tick, p: &Connection, value| {
        Clock::new(CIRCUIT).capture(tick, [(p, Sample::Amperes(value))])
    };
    let first = meter.update(&[sample(0, &probe, 1.0)?, sample(1, &probe, -1.0)?])?;
    assert!(meter.update(&[]).is_err());
    assert!(meter.update(&[sample(2, &probe, 3.0)?]).is_err());
    assert!(
        meter
            .update(&[sample(2, &probe, 3.0)?, sample(3, &other, -3.0)?])
            .is_err()
    );
    assert!(
        meter
            .update(&[sample(1, &probe, 3.0)?, sample(2, &probe, -3.0)?])
            .is_err()
    );
    assert!(sample(2, &probe, f64::NAN).is_err());
    assert_eq!(meter.reading(), first);
    check(
        meter.update(&[sample(2, &probe, 3.0)?, sample(3, &probe, -3.0)?])?,
        3.0,
    );
    Ok(())
}

#[test]
fn persisted_controls_exclude_session_state_and_invalid_values() -> Result<(), serde_json::Error> {
    for settings in [Settings::default(), AC] {
        let encoded = serde_json::to_string(&settings)?;
        assert_eq!(serde_json::from_str::<Settings>(&encoded)?, settings);
    }
    for range in ["a6", "a10"] {
        let saved = serde_json::json!({"mode":"acRms", "range":range});
        assert_eq!(serde_json::from_value::<Settings>(saved)?, AC);
    }
    assert_eq!(
        serde_json::from_str::<Settings>(r#"{"mode":"dc"}"#)?,
        Settings::default()
    );
    for invalid in [
        r#"{"mode":"dc","range":"a20"}"#,
        r#"{"mode":"volts"}"#,
        r#"{"mode":"acRms","held":true}"#,
        r#"{"mode":"dc","branch":"Vleft"}"#,
    ] {
        assert!(serde_json::from_str::<Settings>(invalid).is_err());
    }
    Ok(())
}
