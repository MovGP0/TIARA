use super::*;
use tiara_circuit::schematic_file::TransientIntegrationMethod;

fn controls() -> Settings {
    Settings {
        display_start: 0.,
        search_until: 0.01,
        check_until: 0.012,
        accuracy: 0.001,
        iteration_limit: 0,
        initial: TransientInitialState::Zero,
        integration: TransientIntegration {
            method: TransientIntegrationMethod::Trapezoidal,
            order: 2,
        },
        max_step: None,
        draw_excitation: false,
    }
}

fn deck(storage: &str) -> Netlist {
    Netlist {
        lines: vec!["V1 in 0 10".into(), "R1 in out 1k".into(), storage.into()],
        ..Netlist::default()
    }
}

#[test]
fn steady_state_rc_traces_follow_the_selected_startup_energy() -> Result<(), String> {
    for (initial, voltage) in [
        (TransientInitialState::Saved, 2.),
        (TransientInitialState::OperatingPoint, 10.),
        (TransientInitialState::Zero, 0.),
    ] {
        let table = Prepared::new(
            &deck("C1 out 0 1u IC=2"),
            Settings {
                initial,
                ..controls()
            },
        )?
        .solve()?;
        let out = table.column("V(out)").ok_or("missing voltage")?;
        for (row, v) in table.rows.iter().zip(out) {
            let expected = (voltage - 10.0_f64).mul_add((-row[0] / 0.001).exp(), 10.);
            assert!(
                (v - expected).abs() < 0.0006,
                "{}: {v} vs {expected}",
                row[0]
            );
        }
    }
    Ok(())
}

#[test]
fn steady_state_rl_uses_current_and_delays_display_without_delaying_startup() -> Result<(), String>
{
    let s = Settings {
        display_start: 0.0007,
        initial: TransientInitialState::Saved,
        max_step: Some(2e-6),
        ..controls()
    };
    let table = Prepared::new(&deck("L1 out 0 1 IC=0.002"), s)?.solve()?;
    assert_eq!(table.rows[0][0].to_bits(), s.display_start.to_bits());
    let out = table.column("V(out)").ok_or("missing voltage")?;
    for (row, v) in table.rows.iter().zip(out) {
        let expected = 1000.0_f64.mul_add(-0.002, 10.) * (-row[0] / 0.001).exp();
        assert!(
            (v - expected).abs() < 0.0001,
            "{}: {v} vs {expected}",
            row[0]
        );
    }
    Ok(())
}

#[test]
fn steady_state_convergence_limits_apply_to_every_storage_element() -> Result<(), String> {
    let mut net = deck("C1 out 0 1u");
    let low = Settings {
        iteration_limit: 1,
        ..controls()
    };
    assert!(
        Prepared::new(&net, low)?
            .solve()
            .is_err_and(|e| e.contains("iterations"))
    );
    let tight = Settings {
        accuracy: 1e-6,
        ..controls()
    };
    assert!(
        Prepared::new(&net, tight)?
            .solve()
            .is_err_and(|e| e.contains("maximum searching time"))
    );
    // One fast capacitor settles, but the second is barely moving.
    net.lines
        .extend(["R2 in slow 1k".into(), "C2 slow 0 1".into()]);
    assert!(
        Prepared::new(&net, controls())?
            .solve()
            .is_err_and(|e| e.contains("maximum searching time"))
    );
    Ok(())
}

#[test]
fn steady_state_zero_search_time_requires_an_initial_equilibrium() -> Result<(), String> {
    let net = deck("C1 out 0 1u");
    let s = Settings {
        search_until: 0.,
        draw_excitation: true,
        ..controls()
    };
    assert!(
        Prepared::new(&net, s)?
            .solve()
            .is_err_and(|e| e.contains("maximum searching time"))
    );
    let table = Prepared::new(
        &net,
        Settings {
            initial: TransientInitialState::OperatingPoint,
            ..s
        },
    )?
    .solve()?;
    assert!(
        table
            .column("Excitation V(V1)")
            .is_some_and(|v| v.iter().all(|sample| (sample - 10.).abs() < 1e-12))
    );
    Ok(())
}

#[test]
fn steady_state_gear_orders_keep_the_same_history_when_clipping_the_display() -> Result<(), String>
{
    let net = deck("C1 out 0 1u");
    for order in 1..=6 {
        let s = Settings {
            integration: TransientIntegration {
                method: TransientIntegrationMethod::Gear,
                order,
            },
            ..controls()
        };
        let trace = Prepared::new(&net, s)?.solve()?;
        let clipped = Prepared::new(
            &net,
            Settings {
                display_start: 0.0007,
                ..s
            },
        )?
        .solve()?;
        let full = trace.rows.partition_point(|row| row[0] <= 0.0007);
        assert_eq!(trace.rows[full..], clipped.rows[1..]);
        let out = trace.column("V(out)").ok_or("missing voltage")?;
        let last = out.last().ok_or("missing final sample")?;
        assert!(
            (last - 10.).abs() <= 10. * s.accuracy,
            "Order {order}: {last}"
        );
    }
    Ok(())
}

#[test]
fn steady_state_refuses_unavailable_modes_and_bad_limits() {
    let mut ac = deck("C1 out 0 1u");
    ac.lines[0] = "V1 in 0 SIN(0 1 1k)".into();
    assert!(Prepared::new(&ac, controls()).is_err_and(|e| e.contains("Time-varying")));
    for card in ["R2 out 0 1k", "D1 out 0 D", "G1 out 0 in 0 1"] {
        assert!(Prepared::new(&deck(card), controls()).is_err());
    }
    for accuracy in [0., 1., -0.1, f64::NAN] {
        assert!(
            Prepared::new(
                &deck("C1 out 0 1u"),
                Settings {
                    accuracy,
                    ..controls()
                }
            )
            .is_err()
        );
    }
}
