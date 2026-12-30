use super::*;
use crate::spice_netlist::{Netlist, TransientInitialState};
use tiara_circuit::schematic_file::{TransientIntegration, TransientIntegrationMethod};

const MS: u64 = 1_000_000_000;

fn options(initial_state: TransientInitialState) -> TransientOptions {
    TransientOptions {
        initial_state,
        integration: Some(TransientIntegration {
            method: TransientIntegrationMethod::Trapezoidal,
            order: 2,
        }),
        max_step_seconds: Some(1e-6),
    }
}

fn circuit(lines: &[&str]) -> Netlist {
    Netlist {
        lines: lines.iter().map(|line| (*line).to_owned()).collect(),
        ..Netlist::default()
    }
}

fn connection(instance: u64, port: Port) -> Result<Connection, String> {
    CIRCUIT.connect(id(CIRCUIT, instance, 0), port)
}

fn leads(a: &str, b: &str) -> Port {
    Port::Terminals([Some(a.into()), Some(b.into())])
}

fn supply(volts: f64) -> Result<DcDrive, String> {
    Ok(DcDrive {
        connection: connection(1, pair())?,
        element: DcElement::Volts(volts),
    })
}

fn volts(frame: &Frame, instance: u64) -> Result<f64, String> {
    match frame.sample(id(CIRCUIT, instance, 0)) {
        Some(Sample::Volts(v)) => Ok(v),
        other => Err(format!("Expected voltage, got {other:?}")),
    }
}

fn near(value: f64, expected: f64, tolerance: f64) {
    assert!(
        (value - expected).abs() < tolerance,
        "{value} vs {expected}"
    );
}

fn rc() -> Result<Acquisition, String> {
    Acquisition::transient(
        CIRCUIT,
        circuit(&["R1 in out 1k", "C1 out 0 1u"]),
        None,
        options(TransientInitialState::Zero),
    )
}

#[test]
fn batches_continue_rc_history_and_a_failed_tail_cannot_change_charge() -> Result<(), String> {
    let logic = timing::TimingResult {
        end_ps: MS * 2,
        nets: [(
            7,
            vec![Transition {
                at_ps: 0,
                level: PulseLevel::Low,
            }],
        )]
        .into(),
        inputs: BTreeMap::new(),
        lanes: Vec::new(),
        buses: Vec::new(),
        next_ps: None,
    };
    let mut host = Acquisition::transient(
        CIRCUIT,
        circuit(&["R1 in out 1k", "C1 out 0 1u"]),
        Some(logic),
        options(TransientInitialState::Zero),
    )?;
    let probes = vec![
        connection(2, leads("out", "0"))?,
        connection(3, Port::Digital(7))?,
    ];
    let first = host
        .prepare_batch(&[0, MS / 2, MS], vec![supply(5.0)?], probes.clone())?
        .execute();
    let first = host.finish_batch(first)?;
    let charged = 5.0 * (1.0 - (-1.0_f64).exp());
    near(volts(&first[2], 2)?, charged, 1e-5);
    let failed = host
        .prepare_batch(
            &[MS + MS / 2, MS * 2 + 1],
            vec![supply(50.0)?],
            probes.clone(),
        )?
        .execute();
    assert!(host.finish_batch(failed).is_err());
    assert_eq!(host.last().map(Frame::at_ps), Some(MS));
    let next = host
        .prepare_batch(&[MS + MS / 2, MS * 2], vec![supply(0.0)?], probes)?
        .execute();
    let next = host.finish_batch(next)?;
    near(volts(&next[0], 2)?, charged * (-0.5_f64).exp(), 1e-5);
    near(volts(&next[1], 2)?, charged * (-1.0_f64).exp(), 1e-5);
    Ok(())
}

#[test]
fn charging_capacitor_keeps_voltage_across_load_changes() -> Result<(), String> {
    let mut host = rc()?;
    let probe = connection(2, leads("out", "0"))?;
    let load = DcDrive {
        connection: connection(3, leads("out", "0"))?,
        element: DcElement::Ohms(1000.0),
    };
    let charged = 5.0 * (1.0 - (-1.0_f64).exp());
    let loaded = (charged - 2.5).mul_add((-2.0_f64).exp(), 2.5);
    let recovered = (loaded - 5.0).mul_add((-1.0_f64).exp(), 5.0);
    for (tick, expected) in [
        (0, 0.0),
        (MS / 2, 5.0 * (1.0 - (-0.5_f64).exp())),
        (MS, charged),
        (2 * MS, loaded),
        (3 * MS, recovered),
    ] {
        let mut drives = vec![supply(5.0)?];
        if tick == 2 * MS {
            drives.push(load.clone());
        }
        let reply = host.prepare(tick, drives, vec![probe.clone()]).execute();
        let frame = host.finish(reply)?;
        near(volts(frame, 2)?, expected, 1e-5);
        let Some(Sample::Terminal(source)) = frame.sample(id(CIRCUIT, 1, 0)) else {
            return Err("Missing supply current".into());
        };
        near(source.amperes, (expected - 5.0) / 1000.0, 1e-8);
        assert_eq!(
            frame.sample(load.connection.channel()).is_some(),
            tick == 2 * MS
        );
    }
    Ok(())
}

#[test]
fn inductor_current_decays_from_operating_point_through_named_probe() -> Result<(), String> {
    let mut host = Acquisition::transient(
        CIRCUIT,
        circuit(&["R1 in a 10", "Vsense a b 0", "L1 b 0 10m"]),
        None,
        options(TransientInitialState::OperatingPoint),
    )?;
    let probe = connection(2, Port::Branch("vSENSE".into()))?;
    for n in 0..=3_u32 {
        let drive = supply(if n == 0 { 5.0 } else { 0.0 })?;
        let reply = host
            .prepare(u64::from(n) * MS, vec![drive], vec![probe.clone()])
            .execute();
        let frame = host.finish(reply)?;
        let Some(Sample::Amperes(amps)) = frame.sample(probe.channel()) else {
            return Err("Missing series current".into());
        };
        let expected = 5.0 / 10.0 * (-f64::from(n)).exp();
        near(amps, expected, 1e-6);
        let Some(Sample::Terminal(source)) = frame.sample(id(CIRCUIT, 1, 0)) else {
            return Err("Missing drive current".into());
        };
        near(source.amperes, -expected, 1e-6);
    }
    Ok(())
}

#[test]
fn sine_reversed_leads_and_logic_share_the_edge_tick() -> Result<(), String> {
    let trace = timing::TimingResult {
        end_ps: MS,
        nets: [(
            7,
            vec![
                Transition {
                    at_ps: 0,
                    level: PulseLevel::Low,
                },
                Transition {
                    at_ps: MS / 4,
                    level: PulseLevel::High,
                },
            ],
        )]
        .into(),
        inputs: BTreeMap::new(),
        lanes: Vec::new(),
        buses: Vec::new(),
        next_ps: None,
    };
    let mut host = Acquisition::transient(
        CIRCUIT,
        circuit(&["Vwave in 0 SIN(2 3 1k)", "R1 in out 1k", "R2 out 0 1k"]),
        Some(trace),
        options(TransientInitialState::Zero),
    )?;
    let probes = vec![
        connection(1, leads("in", "out"))?,
        connection(2, leads("out", "in"))?,
        connection(3, Port::Digital(7))?,
    ];
    for n in 0..=4_u32 {
        let tick = u64::from(n) * MS / 4;
        let reply = host.prepare(tick, vec![], probes.clone()).execute();
        let frame = host.finish(reply)?;
        assert_eq!(frame.at_ps(), tick);
        let wave = 3.0_f64.mul_add((f64::from(n) * std::f64::consts::FRAC_PI_2).sin(), 2.0);
        let expected = wave / 2.0;
        near(volts(frame, 1)?, expected, 1e-10);
        near(volts(frame, 2)?, -expected, 1e-10);
        let level = if n == 0 {
            PulseLevel::Low
        } else {
            PulseLevel::High
        };
        assert_eq!(
            frame.sample(probes[2].channel()),
            Some(Sample::Digital(level))
        );
    }
    Ok(())
}

#[test]
fn rejected_ticks_leave_time_and_stored_energy_untouched() -> Result<(), String> {
    let mut host = rc()?;
    let probe = connection(2, leads("out", "0"))?;
    let job = |host: &mut Acquisition, tick, v| -> Result<AcquisitionJob, String> {
        Ok(host.prepare(tick, vec![supply(v)?], vec![probe.clone()]))
    };
    let first = job(&mut host, MS / 2, 5.0)?.execute();
    host.finish(first)?;
    for tick in [0, MS / 2, timing::LAST_TICK + 1] {
        let invalid = job(&mut host, tick, 50.0)?.execute();
        assert!(host.finish(invalid).is_err());
    }
    let missing = connection(3, Port::Branch("Vabsent".into()))?;
    let bad = host
        .prepare(MS, vec![supply(50.0)?], vec![missing])
        .execute();
    assert!(host.finish(bad).is_err_and(|e| e.contains("Vabsent")));
    let cancelled = job(&mut host, MS, 50.0)?.execute();
    host.cancel();
    assert!(host.finish(cancelled).is_err());
    let stale = job(&mut host, MS, 50.0)?.execute();
    let replacement = job(&mut host, MS, 5.0)?;
    assert!(host.finish(stale).is_err());
    assert_eq!(host.last().map(Frame::at_ps), Some(MS / 2));
    near(
        volts(host.finish(replacement.execute())?, 2)?,
        5.0 * (1.0 - (-1.0_f64).exp()),
        1e-5,
    );
    let late = job(&mut host, MS * 2, 50.0)?.execute();
    host.reset();
    assert!(host.finish(late).is_err());
    let zero = job(&mut host, 0, 2.0)?.execute();
    near(volts(host.finish(zero)?, 2)?, 0.0, 1e-12);
    let next = job(&mut host, MS, 2.0)?.execute();
    near(
        volts(host.finish(next)?, 2)?,
        2.0 * (1.0 - (-1.0_f64).exp()),
        1e-5,
    );
    Ok(())
}

#[test]
fn interruption_between_substeps_preserves_saved_charge_for_retry() -> Result<(), String> {
    use crate::dc_solver::{Error, TransientState};
    use std::cell::Cell;

    let netlist = circuit(&["R1 out 0 1k", "C1 out 0 1u IC=3"]);
    let settings = options(TransientInitialState::Saved);
    let mut state = TransientState::with_step_limit(
        &netlist,
        settings.initial_state,
        settings.integration,
        settings.max_step_seconds,
    )
    .map_err(|why| why.to_string())?;
    let initial = state.sample().rows.clone();
    let count = Cell::new(0);
    let stopped = state.advance_to(&netlist, 1e-3, vec![], None, || {
        count.set(count.get() + 1);
        count.get() == 5
    });
    assert!(matches!(stopped, Err(Error::Cancelled)));
    assert_eq!(state.sample().rows, initial);
    let sample = state
        .advance(&netlist, 1e-3)
        .map_err(|why| why.to_string())?;
    let voltage = sample.column("V(out)").ok_or("Missing capacitor voltage")?;
    near(voltage[0], 3.0 * (-1.0_f64).exp(), 1e-5);
    Ok(())
}

#[test]
fn counter_uses_fastest_periodic_drive_independent_of_meter_window() -> Result<(), String> {
    let mut deck = circuit(&["Vdc a 0 1"]);
    assert_eq!(counter_interval_ps(&deck)?, None);
    deck.lines.push("Vsin b 0 SIN(0 1 1k 1u)".into());
    assert_eq!(counter_interval_ps(&deck)?, Some(MS / 128));
    deck.lines.push("Vp c 0 PULSE(0 1 1u 0 0 2u 8u)".into());
    assert_eq!(counter_interval_ps(&deck)?, Some(8_000_000 / 128));
    Ok(())
}
