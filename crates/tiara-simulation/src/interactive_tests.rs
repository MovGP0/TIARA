use super::*;
use crate::spice_netlist::{Sweep, TransientInitialState};

fn divider() -> Netlist {
    Netlist {
        lines: ["V1 1 0 10", "R1 1 2 1k", "R2 2 0 1k"]
            .map(str::to_owned)
            .to_vec(),
        ..Netlist::default()
    }
}

fn rc() -> Netlist {
    Netlist {
        lines: ["V1 1 0 10 AC 2", "R1 1 2 1k", "C1 2 0 1u"]
            .map(str::to_owned)
            .to_vec(),
        ..Netlist::default()
    }
}

fn transient(start: &str, stop: &str) -> Analysis {
    Analysis::TransientConfigured {
        max_step: None,
        integration: None,
        step: "1u".into(),
        start: start.into(),
        stop: stop.into(),
        initial_state: TransientInitialState::Zero,
    }
}

fn value(table: &Table, column: &str) -> f64 {
    let index = table
        .columns
        .iter()
        .position(|name| name == column)
        .unwrap();
    table.rows.last().unwrap()[index]
}

fn solve(netlist: &Netlist) -> Result<Table, String> {
    match netlist.asking.as_ref().unwrap() {
        Analysis::OperatingPoint => crate::dc_solver::operating_point(netlist),
        Analysis::Ac {
            sweep,
            points,
            from,
            to,
        } => crate::ac_solver::ac_sweep(
            netlist,
            *sweep,
            *points,
            from.parse().unwrap(),
            to.parse().unwrap(),
        ),
        other => panic!("Unexpected solver callback: {other:?}"),
    }
    .map_err(|error| error.to_string())
}

#[test]
fn interactive_modes_keep_the_reference_command_order_and_unknown_commands_are_refused() {
    assert_eq!(Mode::default(), Mode::Dc);
    for (mode, command, caption) in [
        (Mode::Dc, "mnIntDC", "DC"),
        (Mode::Ac, "mnIntAC", "AC"),
        (Mode::Transient, "mnIntTransient", "Transient"),
        (
            Mode::TransientSingleShot,
            "mnIntTransientSingleShot",
            "Transient Single Shot",
        ),
        (Mode::Digital, "mnIntDigital", "Digital"),
    ] {
        assert_eq!(Mode::of(command), Some(mode));
        assert_eq!(mode.command(), command);
        assert_eq!(mode.caption(), caption);
        assert_eq!(
            serde_json::from_str::<Mode>(&serde_json::to_string(&mode).unwrap()).unwrap(),
            mode
        );
    }
    assert_eq!(Mode::of("mnStartInteractive"), None);
    assert!(serde_json::from_str::<Mode>("\"unknown\"").is_err());
}

#[test]
fn interactive_dc_keeps_one_sample_and_only_recomputes_after_a_circuit_change() -> Result<(), String>
{
    let mut netlist = divider();
    let mut calls = 0;
    let mut solver = |netlist: &Netlist| {
        calls += 1;
        solve(netlist)
    };
    let mut session = Session::start(
        Mode::Dc,
        Some(Analysis::OperatingPoint),
        &netlist,
        &mut solver,
    )?;
    assert_eq!(session.table().columns[0], "sample");
    assert!((value(session.table(), "V(2)") - 10.0 / 2.0).abs() < 1e-12);
    for _ in 0..100 {
        let (next, changed) = session.refresh(&netlist, false, true, &mut solver)?;
        assert!(!changed);
        session = next;
    }
    netlist.lines[2] = "R2 2 0 2k".into();
    let (session, changed) = session.refresh(&netlist, true, false, &mut solver)?;
    assert!(changed);
    assert!((value(session.table(), "V(2)") - 10.0 * 2000.0 / 3000.0).abs() < 1e-12);
    assert_eq!(session.table().rows.len(), 1);
    assert_eq!(calls, 2);
    assert_eq!(netlist.asking, None);
    Ok(())
}

#[test]
fn interactive_ac_retains_the_requested_frequencies_and_recomputes_the_response()
-> Result<(), String> {
    let mut netlist = rc();
    let asking = Analysis::Ac {
        sweep: Sweep::Linear,
        points: 11,
        from: "10".into(),
        to: "1000".into(),
    };
    let session = Session::start(Mode::Ac, Some(asking.clone()), &netlist, solve)?;
    assert_eq!(session.analysis(), Some(&asking));
    netlist.lines[0] = "V1 1 0 10 AC 4".into();
    let (session, changed) = session.refresh(&netlist, true, true, solve)?;
    assert!(changed);
    assert_eq!(session.table().rows.len(), 11);
    let magnitude = session
        .table()
        .columns
        .iter()
        .position(|name| name == "V(2)")
        .unwrap();
    for row in &session.table().rows {
        let omega_rc = 2.0 * std::f64::consts::PI * row[0] * 1000.0 * 1e-6;
        assert!((row[magnitude] - 4.0 / omega_rc.mul_add(omega_rc, 1.0).sqrt()).abs() < 1e-9);
    }
    Ok(())
}

#[test]
fn interactive_transient_keeps_energy_and_time_across_value_changes() -> Result<(), String> {
    use tiara_circuit::schematic_file::{TransientIntegration, TransientIntegrationMethod};

    let mut netlist = rc();
    let never = |_: &Netlist| -> Result<Table, String> {
        panic!("Continuous Transient must retain its own state")
    };
    let mut analysis = transient("0", "1m");
    let Analysis::TransientConfigured { integration, .. } = &mut analysis else {
        return Err("Expected configured transient".into());
    };
    *integration = Some(TransientIntegration {
        method: TransientIntegrationMethod::Gear,
        order: 7,
    });
    let error =
        Session::start(Mode::Transient, Some(analysis.clone()), &netlist, never).unwrap_err();
    assert!(
        error.contains("Gear integration order must be between 1 and 6"),
        "{error}"
    );
    let Analysis::TransientConfigured {
        integration: Some(integration),
        ..
    } = &mut analysis
    else {
        return Err("Expected explicit integration".into());
    };
    integration.order = 1;
    let session = Session::start(Mode::Transient, Some(analysis), &netlist, never)?;
    let (session, changed) = session.refresh(&netlist, false, true, never)?;
    assert!(changed);
    let time_constant = 1000.0 * 1e-6;
    let ratio = time_constant / (time_constant + 1e-6_f64);
    let expected_voltage = 10.0 * (1.0 - ratio.powi(32));
    assert!((value(session.table(), "V(2)") - expected_voltage).abs() < 1e-10);
    assert!(32.0f64.mul_add(-1e-6, value(session.table(), "time")).abs() < 1e-15);
    netlist.lines[0] = "V1 1 0 0".into();
    let before = session.table().clone();
    let (session, changed) = session.refresh(&netlist, true, false, never)?;
    assert!(!changed);
    assert_eq!(session.table(), &before);
    let (session, _) = session.refresh(&netlist, true, true, never)?;
    assert!(
        expected_voltage
            .mul_add(-ratio.powi(32), value(session.table(), "V(2)"))
            .abs()
            < 1e-10
    );
    assert!(64.0f64.mul_add(-1e-6, value(session.table(), "time")).abs() < 1e-15);
    Ok(())
}

#[test]
fn interactive_transient_uses_the_selected_trapezoidal_order() -> Result<(), String> {
    use tiara_circuit::schematic_file::{TransientIntegration, TransientIntegrationMethod};

    let netlist = rc();
    let mut analysis = transient("0", "1m");
    let Analysis::TransientConfigured { integration, .. } = &mut analysis else {
        return Err("Expected configured transient".into());
    };
    *integration = Some(TransientIntegration {
        method: TransientIntegrationMethod::Trapezoidal,
        order: 2,
    });
    let session = Session::start(Mode::Transient, Some(analysis.clone()), &netlist, solve)?;
    let (session, changed) = session.refresh(&netlist, false, true, solve)?;
    assert!(changed);
    assert_eq!(session.analysis(), Some(&analysis));
    let r: f64 = 1e-6 / (1000.0 * 1e-6);
    let first = 10.0 * r / (1.0 + r);
    let half = 0.5 * r;
    let decay = (1.0 - half) / (1.0 + half);
    let expected = (first - 10.0).mul_add(decay.powi(31), 10.0);
    assert!((value(session.table(), "V(2)") - expected).abs() < 1e-10);
    Ok(())
}

#[test]
fn interactive_transient_waits_for_display_start_then_continues_with_a_bounded_window()
-> Result<(), String> {
    let netlist = rc();
    let mut session = Session::start(
        Mode::Transient,
        Some(transient("1m", "2m")),
        &netlist,
        solve,
    )?;
    assert!(session.table().rows.is_empty());
    for _ in 0..31 {
        session = session.refresh(&netlist, false, true, solve)?.0;
    }
    assert!(session.table().rows.is_empty());
    for _ in 0..100 {
        session = session.refresh(&netlist, false, true, solve)?.0;
    }
    assert!(!session.table().rows.is_empty());
    assert!(session.table().rows.len() <= 1001);
    let last = value(session.table(), "time");
    assert!(last > 2e-3);
    for row in &session.table().rows {
        assert!(row[0] >= 1e-3);
        assert!(row[0] >= last - 1e-3);
    }
    Ok(())
}

#[test]
fn interactive_digital_uses_its_host_without_an_analog_directive() -> Result<(), String> {
    let netlist = Netlist::default();
    let session = Session::start(Mode::Digital, None, &netlist, |request| {
        assert!(request.asking.is_none());
        Ok(Table {
            columns: vec!["sample".into(), "Logic(N1)".into()],
            rows: vec![vec![0.0, 0.0]],
        })
    })?;
    let (session, changed) = session.refresh(&netlist, true, false, |_| {
        Ok(Table {
            columns: vec!["sample".into(), "Logic(N1)".into()],
            rows: vec![vec![0.0, 1.0]],
        })
    })?;
    assert!(changed);
    assert!((value(session.table(), "Logic(N1)") - 1.0).abs() < f64::EPSILON);
    Ok(())
}

#[test]
fn interactive_rejects_wrong_mode_requests_incomplete_circuits_and_malformed_results() {
    for mode in Mode::ALL {
        assert!(
            Session::start(
                mode,
                Some(Analysis::DcSweep {
                    source: "TEMP".into(),
                    from: "0".into(),
                    to: "100".into(),
                    step: "10".into()
                }),
                &divider(),
                solve
            )
            .is_err()
        );
    }
    let mut netlist = divider();
    netlist.wanting.push("R3 missing value".into());
    assert!(
        Session::start(Mode::Dc, Some(Analysis::OperatingPoint), &netlist, solve)
            .unwrap_err()
            .contains("R3 missing value")
    );
    for table in [
        Table::default(),
        Table {
            columns: vec!["V(1)".into()],
            rows: vec![vec![f64::NAN]],
        },
        Table {
            columns: vec!["V(1)".into()],
            rows: vec![vec![]],
        },
        Table {
            columns: vec!["V(1)".into(), "V(1)".into()],
            rows: vec![vec![1.0, 1.0]],
        },
    ] {
        assert!(
            Session::start(
                Mode::Dc,
                Some(Analysis::OperatingPoint),
                &divider(),
                |_| Ok(table.clone())
            )
            .is_err()
        );
    }
    assert!(
        Session::start(
            Mode::TransientSingleShot,
            Some(transient("0", "1m")),
            &rc(),
            solve
        )
        .unwrap_err()
        .contains("Single Shot")
    );
}

#[test]
fn interactive_transient_refuses_topology_changes_without_replacing_the_previous_published_table()
-> Result<(), String> {
    let mut netlist = rc();
    let session = Session::start(Mode::Transient, Some(transient("0", "1m")), &netlist, solve)?;
    let session = session.refresh(&netlist, false, true, solve)?.0;
    let published = session.table().clone();
    netlist.lines.push("R2 2 0 1k".into());
    let error = session.refresh(&netlist, true, true, solve).unwrap_err();
    assert!(error.contains("changed circuit topology"));
    assert_eq!(published.rows.len(), 33);
    Ok(())
}

#[test]
fn interactive_continuous_transient_does_not_fall_back_to_a_finite_external_run() {
    let mut netlist = rc();
    netlist.lines.push("X1 2 0 EXTERNAL_ONLY".into());
    let error = Session::start(
        Mode::Transient,
        Some(transient("0", "1m")),
        &netlist,
        |_| -> Result<Table, String> {
            panic!("A finite external run cannot continue stored energy")
        },
    )
    .unwrap_err();
    assert!(error.contains("X1"));
}
