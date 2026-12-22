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
    assert!(meter.update_point(tick, &point).is_err());
    meter.configure(Settings::default());
    assert!(meter.update_point(tick + 1, &point).is_err());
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
