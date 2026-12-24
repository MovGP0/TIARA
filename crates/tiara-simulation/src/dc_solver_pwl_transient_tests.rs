use super::{
    Error, TransientState, transient, transient_output_columns, transient_with_ceiling,
    transient_with_integration,
};
use crate::spice_netlist::{
    Netlist,
    TransientInitialState::{OperatingPoint, Saved, Zero},
};
use tiara_circuit::schematic_file::{TransientIntegration, TransientIntegrationMethod};

const H: f64 = 1e-9;

fn receiver(drive: &str, rail: &str) -> Netlist {
    Netlist {
        lines: vec![
            format!("Vsig pin 0 {drive}"),
            "Cpin pin lo 2p".into(),
            "Bground die lo I=pwl(v(die,lo),-3.4,-0.242,-1,-0.05,-0.5,-0.01,0,0,6.8,0)".into(),
            "Rpin pin mid 2".into(),
            format!("Vlo lo 0 {rail}"),
            "Lpin mid die 4n".into(),
            "Cdie die lo 4p".into(),
        ],
        ..Default::default()
    }
}

fn close(got: f64, expected: f64) {
    assert!((got - expected).abs() < 1e-11, "{got} vs {expected}");
}

#[test]
fn pwl_crosses_segments_with_moving_reference_and_keeps_history() {
    // Backward Euler with h=1 ns. Express everything relative to LO.
    for rail in ["0", "PWL(0 0 1n 5 2n 3)"] {
        let signal = if rail == "0" {
            "PWL(0 0 1n -1.2 2n -1.2)"
        } else {
            "PWL(0 0 1n 3.8 2n 1.8)"
        };
        let deck = receiver(signal, rail);
        let table = transient(&deck, H, 2. * H).unwrap();
        assert_eq!(table.columns, transient_output_columns(&deck).unwrap());
        let mut last_die = 0.;
        let mut last_i = 0.;
        for n in 1..=2 {
            // KVL: I = (Vpin - Vdie + L/h * Iprev)/(R + L/h).
            // KCL: I = 0.004*(Vdie - Vprev) + 0.080*Vdie + 0.030.
            let die = 6.0_f64.mul_add(
                0.004_f64.mul_add(last_die, -0.03),
                4.0_f64.mul_add(last_i, -1.2),
            ) / 6.0_f64.mul_add(0.084, 1.);
            let current = 4.0_f64.mul_add(last_i, -1.2 - die) / 6.;
            assert!(if n == 1 {
                (-1.0..-0.5).contains(&die)
            } else {
                (-3.4..-1.).contains(&die)
            });
            let col = |key| table.column(key).unwrap()[n];
            close(col("V(die)") - col("V(lo)"), die);
            close((col("V(pin)") - col("V(mid)")) / 2., current);
            let source = -current + if n == 1 { 0.002 * 1.2 } else { 0. };
            close(col("I(V1)"), source);
            close(col("I(V2)"), -source);
            last_die = die;
            last_i = current;
        }
    }
}

#[test]
fn pwl_bias_seeds_coil_for_every_method_and_adaptive_steps() {
    let deck = receiver("-0.61", "0.2");
    let current = (-0.61 - 0.2 + 0.03 / 0.08) / (2. + 1. / 0.08);
    for method in [
        None,
        Some(TransientIntegration {
            method: TransientIntegrationMethod::Trapezoidal,
            order: 2,
        }),
        Some(TransientIntegration {
            method: TransientIntegrationMethod::Gear,
            order: 3,
        }),
    ] {
        for table in [
            transient_with_integration(&deck, H, 6. * H, OperatingPoint, method).unwrap(),
            transient_with_ceiling(&deck, 0., 0., 6. * H, H, OperatingPoint, method).unwrap(),
        ] {
            assert!(table.rows.len() > 2);
            for v in table.column("V(die)").unwrap() {
                close(v, 2.0_f64.mul_add(-current, -0.61));
            }
            for i in table.column("I(V1)").unwrap() {
                close(i, -current);
            }
        }
    }
}

#[test]
fn pwl_failed_hidden_step_rolls_back_before_continuous_retry() {
    let deck = receiver("0", "0");
    let mut state = TransientState::with_step_limit(&deck, Zero, None, Some(H)).unwrap();
    let valid = receiver("-1.2", "0");
    state.advance(&valid, H).unwrap();
    let mut control = state.clone();
    let bad = receiver("PWL(0 -1.2 2n -1.2 3n -50)", "0");
    let err = state.advance(&bad, 2. * H).unwrap_err();
    assert!(
        matches!(err,Error::PwlDomain(ref msg) if msg.contains("Bground") && msg.contains("t=")),
        "{err}"
    );
    assert_eq!(state.sample(), control.sample());
    assert_eq!(state.advance(&valid, H), control.advance(&valid, H));
    assert_ne!(state.sample().column("I(V1)").unwrap()[0], 0.);
}

#[test]
fn pwl_jump_and_saved_capacitor_keep_the_die_voltage() {
    let mut deck = receiver("TIARA_PWL(0 0 1n 0 1n -1 3n -1)", "0");
    // Omit Cpin to allow an ideal source discontinuity with finite currents.
    deck.lines.remove(1);
    let table = transient(&deck, H, 2. * H).unwrap();
    close(table.column("V(pin)").unwrap()[1], -1.);
    close(table.column("V(die)").unwrap()[1], 0.);
    close(table.column("I(V1)").unwrap()[1], 0.);
    assert!(table.column("V(die)").unwrap()[2] < -0.5);
    deck.lines.pop();
    deck.lines.push("Cdie die lo 4p IC=-0.75".into());
    let saved = transient_with_integration(&deck, H, 2. * H, Saved, None).unwrap();
    close(saved.column("V(die)").unwrap()[0], -0.75);
}

#[test]
fn pwl_only_node_is_visible_and_foreign_behavior_is_refused() {
    let mut deck = Netlist {
        lines: vec![
            "V1 pin 0 1".into(),
            "B1 die pin I=pwl(v(die,pin),-1,-1,1,1)".into(),
        ],
        ..Default::default()
    };
    let table = transient(&deck, H, H).unwrap();
    assert_eq!(table.column("V(die)").unwrap(), vec![1., 1.]);
    deck.lines[1] = "B1 die pin I=sin(time)".into();
    assert_eq!(transient(&deck, H, H), Err(Error::Beyond("B1".into())));
}

#[test]
fn transient_grid_has_one_exact_endpoint_without_a_roundoff_step() {
    let deck = Netlist {
        lines: vec!["V1 pin 0 1".into()],
        ..Default::default()
    };
    let t = transient(&deck, 5e-12, 50e-9)
        .unwrap()
        .column("time")
        .unwrap();
    assert_eq!(t.len(), 10_001);
    assert_eq!(t.last(), Some(&50e-9));
    let t = transient(&deck, 2e-9, 5e-9)
        .unwrap()
        .column("time")
        .unwrap();
    assert_eq!(t, vec![0., 2e-9, 4e-9, 5e-9]);
}

#[test]
fn pwl_continues_from_the_last_solution_when_multiple_segments_fit() {
    // At 2.5 A only the last segment, I = V - 2, can conduct.
    // At 0.5 A there are three roots. Continuation stays on this segment.
    let deck = Netlist {
        lines: vec![
            "I1 0 die PWL(0 2.5 1n 0.5)".into(),
            "B1 die 0 I=pwl(v(die,0),-2,-2,1,1,2,0,6,4)".into(),
        ],
        ..Default::default()
    };
    let table = transient_with_integration(&deck, H, 2. * H, OperatingPoint, None).unwrap();
    assert_eq!(table.column("V(die)").unwrap(), vec![4.5, 2.5, 2.5]);
    let mut state = TransientState::new(&deck, OperatingPoint).unwrap();
    close(
        state.advance(&deck, H).unwrap().column("V(die)").unwrap()[0],
        2.5,
    );
}

#[test]
fn trapezoidal_pin_current_follows_the_imposed_ramp_without_ringing() {
    let trap = Some(TransientIntegration {
        method: TransientIntegrationMethod::Trapezoidal,
        order: 2,
    });
    for clamp in [false, true] {
        let mut deck = Netlist {
            lines: vec![
                "V1 pin 0 PWL(0 1.65 5n 1.65 15n -0.61 25n -0.61)".into(),
                "V2 lo 0 0.2".into(),
                "Cpin pin lo 2p".into(),
            ],
            ..Default::default()
        };
        if clamp {
            deck.lines
                .push("Bg pin lo I=pwl(v(pin,lo),-2,-0.002,0,0,2,0)".into());
        }
        let current = 2e-12 * (1.65 + 0.61) / 10e-9;
        let fixed = transient_with_integration(&deck, 5e-12, 25e-9, OperatingPoint, trap).unwrap();
        let adaptive =
            transient_with_ceiling(&deck, 0., 0., 25e-9, H, OperatingPoint, trap).unwrap();
        for table in [fixed, adaptive] {
            let time = table.column("time").unwrap();
            let pin = table.column("V(pin)").unwrap();
            for (i, got) in table.column("I(V1)").unwrap().into_iter().enumerate() {
                let on_ramp = time[i] > 5.000_001e-9 && time[i] < 15.000_001e-9;
                let load = if clamp {
                    (pin[i] - 0.2).min(0.) / 1000.
                } else {
                    0.
                };
                let expected = if on_ramp { current } else { 0. };
                assert!(
                    (got + load - expected).abs() < 1e-11,
                    "clamp {clamp} row {i} of {} t={:?}, got {} expected {expected}",
                    time.len(),
                    &time[i.saturating_sub(2)..=i],
                    got + load
                );
            }
        }
        let mut state = TransientState::with_integration(&deck, OperatingPoint, trap).unwrap();
        for _ in 0..10 {
            state.advance(&deck, H).unwrap();
        }
        close(state.sample().column("I(V1)").unwrap()[0], current);
    }
}
