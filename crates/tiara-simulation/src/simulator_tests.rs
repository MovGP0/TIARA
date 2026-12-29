use super::{
    Error, HOME_VARIABLE, PROGRAM, Readiness, Simulator, by_name, noise_transfer_null, readiness,
    said, table_of, with_extension,
};
use crate::spice_netlist::{Analysis, Netlist, TransientInitialState};

#[test]
fn external_engine_candidates_are_limited_to_configuration_and_the_application() {
    let named = with_extension(PROGRAM);
    let mut expected = Vec::new();
    if let Some(path) = std::env::var_os(HOME_VARIABLE) {
        let path = std::path::PathBuf::from(path);
        expected.extend([path.clone(), path.join(&named)]);
    }
    let exe = std::env::current_exe().unwrap();
    expected.push(exe.parent().unwrap().join(named));
    assert_eq!(super::candidates(), expected);
}

fn a_netlist() -> Netlist {
    Netlist {
        title: "Divider".to_owned(),
        lines: vec!["R1 1 0 1k".to_owned()],
        asking: Some(crate::spice_netlist::Analysis::OperatingPoint),
        ..Netlist::default()
    }
}

#[test]
fn operating_point_signal_rows_become_one_sample() {
    use super::operating_point_of;

    let result = operating_point_of("signal,value\r\nV(1),5\r\nI(V1),-2e-3\r\n").unwrap();
    assert_eq!(result.columns, ["V(1)", "I(V1)"]);
    assert_eq!(result.rows, [vec![5.0, -0.002]]);
    assert_eq!(
        operating_point_of("V(1),I(V1)\n5,-0.002\n").unwrap(),
        result
    );
    for malformed in ["", "V(1)", "V(1),5,7", "V(1),NaN", "V(1),5\nv(1),6", ",5"] {
        assert!(operating_point_of(&format!("signal,value\n{malformed}")).is_err());
    }
}

#[test]
fn installed_external_nodesets_select_a_released_nonlinear_branch() {
    let Some(simulator) = Simulator::found() else {
        return;
    };
    for (hint, sign) in [
        (".TIARA_NODESET NS1 out 0 0.7", 1.0_f64),
        (".TIARA_NODESET NS2 out ref -0.9", -1.0),
    ] {
        let deck = Netlist {
            lines: [
                "Vref ref 0 0.2",
                "Rref ref 0 1k",
                "Rout out 0 1k",
                "Cout out 0 1u",
                "B1 out 0 I={-0.001*tanh(10*V(out))}",
                hint,
            ]
            .map(str::to_owned)
            .into(),
            asking: Some(Analysis::OperatingPoint),
            ..Netlist::default()
        };
        simulator.check(&deck).unwrap();
        let point = simulator.run(&deck).unwrap().column("V(OUT)").unwrap()[0];
        assert!(sign * point > 0.99);
        assert!((point - (10.0 * point).tanh()).abs() < 1e-8);
        for state in [
            TransientInitialState::OperatingPoint,
            TransientInitialState::Zero,
        ] {
            let request = deck.clone().asking_for(Analysis::TransientConfigured {
                step: "10u".into(),
                stop: "20u".into(),
                start: "0".into(),
                max_step: Some("0.1u".into()),
                initial_state: state,
                integration: None,
            });
            let table = simulator.run(&request).unwrap();
            let expected = if state == TransientInitialState::OperatingPoint {
                point
            } else {
                0.0
            };
            assert!(
                table
                    .column("V(OUT)")
                    .unwrap()
                    .iter()
                    .all(|sample| (sample - expected).abs() < 1e-7)
            );
        }
    }
}

#[test]
fn external_nodeset_conflicts_name_the_native_marker() {
    let simulator = Simulator {
        program: "no-engine-required".into(),
    };
    let deck = Netlist {
        lines: [
            "R1 A 0 1k",
            ".TIARA_NODESET NS1 a 0 0.2",
            ".TIARA_NODESET NS2 A gnd 0.3",
        ]
        .map(str::to_owned)
        .into(),
        ..a_netlist()
    };
    for error in [
        simulator.run(&deck).unwrap_err(),
        simulator.check(&deck).unwrap_err(),
    ] {
        assert!(
            matches!(error, Error::Refused(why) if why.starts_with("NS2") && why.contains("conflicts"))
        );
    }
}

#[test]
fn installed_external_transient_keeps_the_step_ceiling_and_exact_output_times() {
    let Some(program) = std::env::var_os(HOME_VARIABLE) else {
        return;
    };
    let program = std::path::PathBuf::from(program);
    let program = if program.is_dir() {
        program.join(with_extension(PROGRAM))
    } else {
        program
    };
    let simulator = Simulator { program };
    let circuit = Netlist {
        title: "RC transient with delayed output".into(),
        lines: vec![
            "V1 1 0 PULSE(0 1 0 1n 1n 10m 20m)".into(),
            "R1 1 2 1k".into(),
            "C1 2 0 1u".into(),
        ],
        asking: Some(Analysis::TransientConfigured {
            step: "250u".into(),
            stop: "2m".into(),
            start: "500u".into(),
            max_step: Some("10u".into()),
            initial_state: TransientInitialState::OperatingPoint,
            integration: None,
        }),
        ..Netlist::default()
    };
    let result = simulator.run(&circuit).unwrap();
    let voltage = result.column("V(2)").unwrap();
    assert_eq!(result.rows.len(), 7);
    for (index, (row, voltage)) in result.rows.iter().zip(voltage).enumerate() {
        let at = f64::from(u32::try_from(index).unwrap()).mul_add(250e-6, 500e-6);
        assert!((at - row[0]).abs() < 1e-16);
        let expected = 1.0 - (-at / 1e-3).exp();
        assert!((voltage - expected).abs() < 0.002, "{at} {voltage}");
    }

    for max_step in ["10u", "10", "10000000000"] {
        let request = |step: &str, start: &str, maximum: Option<String>| {
            circuit.clone().asking_for(Analysis::TransientConfigured {
                step: step.into(),
                stop: "2m".into(),
                start: start.into(),
                max_step: maximum,
                initial_state: TransientInitialState::OperatingPoint,
                integration: None,
            })
        };
        let ceiling = crate::expression::evaluate(max_step).unwrap();
        let transport_step = ceiling.min(2e-3).to_string();
        let binding = (max_step == "10u").then(|| ceiling.to_string());
        let mut raw = simulator
            .run_deck(&request(&transport_step, "0", binding))
            .unwrap();
        raw.rows.retain(|row| row[0] >= 500e-6);
        assert!(raw.rows[0][0] > 500e-6);
        let all = simulator
            .run(&request("0", "0", Some(max_step.into())))
            .unwrap();
        assert!(all.rows.iter().any(|row| (row[0] - 1e-9).abs() < 1e-18));
        // The 1 ns ramp delays the step by roughly half a nanosecond.
        // At two RC time constants that changes the voltage by less than 1 µV.
        let expected = 1.0 - (-2.0_f64).exp();
        let output = all.column("V(2)").unwrap();
        assert!((output.last().unwrap() - expected).abs() < 1e-3);
        assert_eq!(
            simulator
                .run(&request("0", "500u", Some(max_step.into())))
                .unwrap(),
            raw
        );
    }
}

#[test]
fn installed_external_transient_preserves_rc_and_rl_startup() {
    let Some(simulator) = Simulator::found() else {
        return;
    };
    for (device, resistance, card, output_step, stop) in [
        ("C1", 1000.0_f64, "C1 2 0 1u IC = 0.25", "200u", "1m"),
        ("L1", 100.0, "L1 2 0 1m IC=2m", "4u", "20u"),
    ] {
        for state in [
            TransientInitialState::OperatingPoint,
            TransientInitialState::Zero,
            TransientInitialState::Saved,
        ] {
            let deck = Netlist {
                title: "Transient startup equations".into(),
                lines: vec![
                    "V1 1 0 1".into(),
                    format!("R1 1 2 {resistance}"),
                    card.into(),
                ],
                asking: Some(Analysis::TransientConfigured {
                    step: output_step.into(),
                    stop: stop.into(),
                    start: "0".into(),
                    max_step: Some("0.1u".into()),
                    initial_state: state,
                    integration: None,
                }),
                ..Netlist::default()
            };
            simulator.check(&deck).unwrap();
            let table = simulator.run(&deck).unwrap();
            assert_eq!(table.rows.len(), 6);
            let input = table.column("V(1)").unwrap();
            let output = table.column("V(2)").unwrap();
            let source = table.column("I(V1)").unwrap();
            let resistor = table.column("I(R1)").unwrap();
            let storage = table.column(&format!("I({device})")).unwrap();
            for (index, row) in table.rows.iter().enumerate() {
                let time = row[0];
                let expected_voltage = if device == "C1" {
                    let initial = match state {
                        TransientInitialState::OperatingPoint => 1.0,
                        TransientInitialState::Zero => 0.0,
                        TransientInitialState::Saved => 0.25,
                    };
                    (1.0_f64 - initial).mul_add(-(-time / 1e-3).exp(), 1.0)
                } else {
                    let initial = match state {
                        TransientInitialState::OperatingPoint => 1.0 / resistance,
                        TransientInitialState::Zero => 0.0,
                        TransientInitialState::Saved => 0.002,
                    };
                    resistance.mul_add(-initial, 1.0) * (-time * resistance / 1e-3).exp()
                };
                let expected_current = (1.0 - expected_voltage) / resistance;
                let voltage_tolerance = if index == 0 { 1e-9 } else { 0.002 };
                let current_tolerance = voltage_tolerance / resistance;
                assert!(
                    (output[index] - expected_voltage).abs() < voltage_tolerance,
                    "{state:?} {device} at {time}: {row:?}, expected {expected_voltage} V"
                );
                assert!((input[index] - 1.0).abs() < 1e-9);
                assert!((source[index] + expected_current).abs() < current_tolerance);
                assert!((resistor[index] - expected_current).abs() < current_tolerance);
                assert!((storage[index] - expected_current).abs() < current_tolerance);
            }
        }
    }
}

#[test]
fn installed_external_transient_splits_parallel_capacitor_current() {
    let Some(simulator) = Simulator::found() else {
        return;
    };
    for (state, second_card, initial) in [
        (
            TransientInitialState::Saved,
            "C2 gnd out 3u IC=-0.25",
            0.25_f64,
        ),
        (TransientInitialState::Saved, "C2 gnd out 3u", 0.25),
        (TransientInitialState::Zero, "C2 gnd out 3u IC=0.25", 0.0),
        (
            TransientInitialState::OperatingPoint,
            "C2 gnd out 3u IC=0.25",
            1.0,
        ),
    ] {
        let deck = parallel_rc(state, second_card);
        simulator.check(&deck).unwrap();
        let table = simulator.run(&deck).unwrap();
        let output = table.column("V(OUT)").unwrap();
        let resistor = table.column("I(R1)").unwrap();
        let small = table.column("I(C1)").unwrap();
        let large = table.column("I(C2)").unwrap();
        assert_eq!(table.rows.len(), 6);
        for (index, row) in table.rows.iter().enumerate() {
            let time = row[0];
            let voltage = (1.0 - initial).mul_add(-(-time / 4e-3).exp(), 1.0);
            let current = (1.0 - voltage) / 1000.0;
            let tolerance = if index == 0 { 1e-9 } else { 1e-4 };
            assert!(
                (output[index] - voltage).abs() < tolerance,
                "{state:?} {row:?}"
            );
            assert!((resistor[index] - current).abs() < tolerance / 1000.0);
            assert!((small[index] - current / 4.0).abs() < tolerance / 1000.0);
            let large_expected = -0.75 * current;
            assert!((large[index] - large_expected).abs() < tolerance / 1000.0);
        }
    }
}

#[test]
fn installed_external_transient_keeps_series_capacitor_presets_in_either_order() {
    let Some(simulator) = Simulator::found() else {
        return;
    };
    let a_to_b = "C1 a b 1u IC=0.25";
    let b_to_ground = "C2 b 0 1u IC=0.75";
    for caps in [[a_to_b, b_to_ground], [b_to_ground, a_to_b]] {
        let deck = Netlist {
            title: "Discharge of two series capacitors".into(),
            lines: ["R1 a 0 1k", "R2 b 0 1k"]
                .into_iter()
                .chain(caps)
                .map(str::to_owned)
                .collect(),
            asking: Some(Analysis::TransientConfigured {
                step: "10u".into(),
                stop: "20u".into(),
                start: "0".into(),
                max_step: Some("0.1u".into()),
                initial_state: TransientInitialState::Saved,
                integration: None,
            }),
            ..Netlist::default()
        };
        simulator.check(&deck).unwrap();
        let table = simulator.run(&deck).unwrap();
        let a = table.column("V(A)").unwrap();
        let b = table.column("V(B)").unwrap();
        let c1 = table.column("I(C1)").unwrap();
        let c2 = table.column("I(C2)").unwrap();
        assert_eq!(table.rows.len(), 3);
        // The inverse capacitance matrix gives dV/d(t/RC) = -[[2,1],[1,1]] V.
        let root = 5.0_f64.sqrt();
        let slow = (3.0 - root) / 2.0;
        let fast = 3.0_f64.midpoint(root);
        let fast_a = (2.75 - slow) / root;
        let fast_b = (1.0 - slow).mul_add(0.75, 1.0) / root;
        for (index, row) in table.rows.iter().enumerate() {
            let time = row[0] / 1e-3;
            let expected_a =
                (1.0 - fast_a).mul_add((-slow * time).exp(), fast_a * (-fast * time).exp());
            let expected_b =
                (0.75 - fast_b).mul_add((-slow * time).exp(), fast_b * (-fast * time).exp());
            let tolerance = if index == 0 { 1e-9 } else { 1e-5 };
            assert!(
                (a[index] - expected_a).abs() < tolerance,
                "{caps:?} {row:?}"
            );
            assert!(
                (b[index] - expected_b).abs() < tolerance,
                "{caps:?} {row:?}"
            );
            assert!((c1[index] + expected_a / 1000.0).abs() < tolerance / 1000.0);
            assert!((c2[index] + (expected_a + expected_b) / 1000.0).abs() < tolerance / 1000.0);
        }
    }
}

#[test]
fn external_transient_refuses_incompatible_parallel_capacitor_presets() {
    let simulator = Simulator {
        program: "no-engine-required".into(),
    };
    let deck = parallel_rc(TransientInitialState::Saved, "C2 gnd out 3u IC=0.25");
    for error in [
        simulator.run(&deck).unwrap_err(),
        simulator.check(&deck).unwrap_err(),
    ] {
        assert!(matches!(error, Error::Refused(why) if why.contains("C1 and C2: conflicting")));
    }
}

fn parallel_rc(state: TransientInitialState, second_card: &str) -> Netlist {
    Netlist {
        title: "Parallel RC transient".into(),
        lines: vec![
            "V1 1 0 1".into(),
            "R1 1 OUT 1k".into(),
            "C1 OUT 0 1u IC=0.25".into(),
            second_card.into(),
        ],
        asking: Some(Analysis::TransientConfigured {
            step: "200u".into(),
            stop: "1m".into(),
            start: "0".into(),
            max_step: Some("1u".into()),
            initial_state: state,
            integration: None,
        }),
        ..Netlist::default()
    }
}

#[test]
fn installed_external_transient_solves_and_releases_a_differential_startup_voltage() {
    let Some(simulator) = Simulator::found() else {
        return;
    };
    for (state, initial, amps) in [
        (TransientInitialState::OperatingPoint, 0.25_f64, 0.01_f64),
        (TransientInitialState::Saved, 0.25, 0.002),
        (TransientInitialState::Zero, 0.0, 0.0),
    ] {
        let deck = Netlist {
            title: "Differential startup with independent inductor history".into(),
            lines: [
                "V1 in 0 1",
                "R1 in a 1k",
                "R2 b 0 1k",
                "C1 a b 1u",
                "R3 in c 100",
                "L1 c 0 1m IC=2m",
                ".TIARA_INITIAL IC2 a b 0.25",
            ]
            .map(str::to_owned)
            .into(),
            asking: Some(Analysis::TransientConfigured {
                step: "10u".into(),
                stop: "20u".into(),
                start: "0".into(),
                max_step: Some("0.1u".into()),
                initial_state: state,
                integration: None,
            }),
            ..Netlist::default()
        };
        simulator.check(&deck).unwrap();
        let result = simulator.run(&deck).unwrap();
        assert_eq!(result.rows.len(), 3);
        let [a, b, r1, r2, inductor] = ["V(A)", "V(B)", "I(R1)", "I(R2)", "I(L1)"]
            .map(|column| result.column(column).unwrap());
        for (index, row) in result.rows.iter().enumerate() {
            let time = row[0];
            let difference = (initial - 1.0).mul_add((-time / 2e-3).exp(), 1.0);
            let expected_a = 1.0_f64.midpoint(difference);
            let expected_b = (1.0 - difference) / 2.0;
            let tolerance = if index == 0 { 1e-9 } else { 1e-5 };
            assert!(
                (a[index] - expected_a).abs() < tolerance,
                "{state:?} {row:?}"
            );
            assert!(
                (b[index] - expected_b).abs() < tolerance,
                "{state:?} {row:?}"
            );
            assert!((r1[index] - expected_b / 1000.0).abs() < tolerance / 1000.0);
            assert!((r2[index] - expected_b / 1000.0).abs() < tolerance / 1000.0);
            let current = (amps - 0.01).mul_add((-time / 10e-6).exp(), 0.01);
            // A 0.1 µs backward-Euler step can shift the 10 µs RL response
            // by about 18 µA. The startup sample is solved directly.
            let current_tolerance = if index == 0 { 1e-11 } else { 2e-5 };
            assert!(
                (inductor[index] - current).abs() < current_tolerance,
                "{state:?} at {time}: expected {current} A in L1, got {} A",
                inductor[index]
            );
        }
        assert!(
            result
                .columns
                .iter()
                .all(|name| !name.contains("TIARA_INIT"))
        );
    }
}

#[test]
fn external_transient_refuses_conflicting_markers_before_running_the_engine() {
    let simulator = Simulator {
        program: "no-engine-required".into(),
    };
    for (state, line, label) in [
        (TransientInitialState::OperatingPoint, "V1 out 0 1", "IC1"),
        (TransientInitialState::Saved, "C1 out 0 1u IC=1", "C1"),
    ] {
        let deck = Netlist {
            lines: [line, ".TIARA_INITIAL IC1 out 0 0.25"]
                .map(str::to_owned)
                .into(),
            asking: Some(Analysis::TransientConfigured {
                step: "10u".into(),
                stop: "20u".into(),
                start: "0".into(),
                max_step: None,
                initial_state: state,
                integration: None,
            }),
            ..Netlist::default()
        };
        for error in [
            simulator.run(&deck).unwrap_err(),
            simulator.check(&deck).unwrap_err(),
        ] {
            assert!(
                matches!(error, Error::Refused(why) if why.starts_with(label) && why.contains("conflicts"))
            );
        }
    }
}

#[test]
fn external_transient_names_unverified_initial_conditions() {
    let simulator = Simulator {
        program: "no-engine-required".into(),
    };
    let request = Analysis::TransientConfigured {
        max_step: None,
        step: "1u".into(),
        stop: "1m".into(),
        start: "0".into(),
        initial_state: TransientInitialState::Saved,
        integration: None,
    };
    for (line, name) in [
        (".IC V(1)=2", ".IC"),
        (".TIARA_INITIAL IC1 1 0 unknown", "IC1"),
        ("Cbad 1 0 1u IC=bad", "Cbad"),
        ("Cbad 1 0 1u IC=1 IC=2", "Cbad"),
        ("Cmodel 1 0 CMODEL", "Cmodel"),
        ("Xhidden 1 0 MODEL", "Xhidden"),
        ("K1 L1 L2 0.5", "K1"),
    ] {
        let deck = Netlist {
            lines: vec![line.into()],
            ..Netlist::default()
        }
        .asking_for(request.clone());
        assert!(matches!(simulator.run(&deck), Err(Error::Refused(why)) if why.starts_with(name)));
    }
}

#[test]
fn external_integration_maps_each_supported_order_and_checks_a_loaded_rc() {
    use tiara_circuit::schematic_file::{
        TransientIntegration,
        TransientIntegrationMethod::{Gear, Trapezoidal},
    };
    let circuit = Netlist {
        title: "RC with a delayed negative step".into(),
        lines: [
            "V1 1 0 DC 3 AC 0 TIARA_STEP(200u 3 1)",
            "R1 1 2 1k",
            "C1 2 0 1u",
            ".OPTIONS METHOD=TRAP",
        ]
        .map(str::to_owned)
        .into(),
        ..Netlist::default()
    };
    assert_eq!(super::external_integration(&circuit).unwrap(), None);
    for (method, order, flag) in [
        (Gear, 1, "euler"),
        (Trapezoidal, 1, "euler"),
        (Gear, 2, "gear"),
        (Trapezoidal, 2, "trap"),
    ] {
        let deck = circuit.clone().asking_for(Analysis::TransientConfigured {
            step: "100u".into(),
            stop: "1m".into(),
            start: "0".into(),
            max_step: Some("2u".into()),
            initial_state: TransientInitialState::OperatingPoint,
            integration: Some(TransientIntegration { method, order }),
        });
        assert_eq!(super::external_integration(&deck).unwrap(), Some(flag));
        let Some(simulator) = Simulator::found() else {
            continue;
        };
        simulator.check(&deck).unwrap();
        let table = simulator.run(&deck).unwrap();
        let input = table.column("V(1)").unwrap();
        let output = table.column("V(2)").unwrap();
        assert_eq!(table.rows.len(), 11);
        for (index, row) in table.rows.iter().enumerate() {
            let level = if index < 2 { 3.0 } else { 1.0 };
            let elapsed = (row[0] - 200e-6).max(0.0);
            let expected = 2.0_f64.mul_add((-elapsed / (1e3 * 1e-6)).exp(), 1.0);
            assert!((input[index] - level).abs() < 1e-9, "{flag}: {row:?}");
            assert!(
                (output[index] - expected).abs() < 0.002,
                "{flag}: {row:?} vs {expected}"
            );
            if index == 2 {
                assert!((output[index] - 3.0).abs() < 1e-7, "{flag}: {row:?}");
            }
        }
    }
}

fn external_waveforms() -> Netlist {
    Netlist {
        title: "Signed generators".into(),
        lines: [
            "I1 0 1 DC 1m AC 0 TIARA_PULSE(2m 1m -3m)",
            "R1 1 0 1k",
            "V2 2 0 DC 3 AC 0 TIARA_TRAPEZOID(1m 3 7 -1 1m 1m 1m 1m 1m 1m)",
            "R2 2 0 2k",
            "V3 3 0 DC 2 AC 0 TIARA_TRAPEZOID(1m 2 -2 5 0 2m 0 0 1m 0)",
            "R3 3 0 4k",
        ]
        .map(str::to_owned)
        .into(),
        asking: Some(Analysis::TransientConfigured {
            step: "500u".into(),
            stop: "10m".into(),
            start: "0".into(),
            max_step: Some("50u".into()),
            initial_state: TransientInitialState::OperatingPoint,
            integration: None,
        }),
        ..Netlist::default()
    }
}

#[test]
fn external_waveform_cards_keep_dc_and_exact_duplicate_knots_without_mutating_the_deck() {
    let deck = external_waveforms();
    let files = super::write_beside_nothing(&deck).unwrap();
    let text = std::fs::read_to_string(&files.circuit).unwrap();
    assert!(!text.contains("TIARA_"));
    assert!(text.contains("I1 0 1 DC 1e-3 AC 0e0 0e0 PWL(0 1e-3 0e0 -3e-3 2e-3 -3e-3 2e-3 1e-3"));
    assert!(text.contains("1e-3 2e0 1e-3 -2e0"));
    assert!(text.contains("4e-3 5e0 4e-3 -2e0"));
    assert!(deck.lines[0].contains("TIARA_PULSE"));
}

#[test]
fn external_edges_refuse_unverified_observations_and_nonlinear_storage_by_name() {
    let simulator = Simulator {
        program: "no-engine-required".into(),
    };
    let mut deck = external_waveforms();
    deck.lines.push("D1 1 0 DM".into());
    for (sample, reason) in [(1e-3, "D1"), (-3e-3, "incoming level")] {
        let mut table = super::Table {
            columns: vec!["time".into(), "I(I1)".into()],
            rows: vec![vec![0.0, sample]],
        };
        let error = super::waveform::publish_edges(&simulator, &deck, &mut table)
            .unwrap_err()
            .to_string();
        assert!(
            error.starts_with("I1:") && error.contains(reason),
            "{error}"
        );
    }
}

#[test]
fn installed_external_waveforms_preserve_signed_plateaus_ramps_and_repeated_edges() {
    let Some(simulator) = Simulator::found() else {
        return;
    };
    let deck = external_waveforms();
    simulator.check(&deck).unwrap();
    let result = simulator.run(&deck).unwrap();
    let pulse = result.column("V(1)").unwrap();
    let ramp = result.column("V(2)").unwrap();
    let square = result.column("V(3)").unwrap();
    let current = result.column("I(V2)").unwrap();
    assert_eq!(result.rows.len(), 21);
    for (index, row) in result.rows.iter().enumerate() {
        let amps: f64 = if (1..4).contains(&index) { -3e-3 } else { 1e-3 };
        let rectangle = if index < 2 {
            2.0
        } else if (index - 2) % 6 < 4 {
            -2.0
        } else {
            5.0
        };
        let triangle = if index < 2 {
            3.0
        } else {
            let phase = i32::try_from((index - 2) % 12).unwrap();
            let side = if phase < 6 { 1.0 } else { -1.0 };
            let ticks = phase % 6;
            f64::from(ticks.min(6 - ticks).min(2)).mul_add(side * 2.0, 3.0)
        };
        assert!(
            amps.mul_add(-1e3, pulse[index]).abs() < 1e-9,
            "pulse: {row:?}"
        );
        assert!((square[index] - rectangle).abs() < 1e-9, "square: {row:?}");
        assert!((ramp[index] - triangle).abs() < 1e-9, "ramp: {row:?}");
        assert!(
            (current[index] + triangle / 2e3).abs() < 1e-10,
            "current: {row:?}"
        );
    }
}

#[test]
fn external_simulator_refuses_an_explicit_unmapped_transient_choice() {
    use tiara_circuit::schematic_file::{TransientIntegration, TransientIntegrationMethod};

    let simulator = Simulator {
        program: "no-engine-required".into(),
    };
    let netlist = a_netlist().asking_for(Analysis::TransientConfigured {
        max_step: None,
        step: "1u".into(),
        stop: "1m".into(),
        start: "0".into(),
        initial_state: TransientInitialState::OperatingPoint,
        integration: Some(TransientIntegration {
            method: TransientIntegrationMethod::Gear,
            order: 3,
        }),
    });
    assert_eq!(
        simulator.run(&netlist),
        Err(Error::Refused(
            "Gear integration order 3 has no verified external simulator mapping.".into()
        ))
    );
}

#[test]
fn external_simulator_refuses_unmapped_native_waveforms_before_writing_a_deck() {
    let simulator = Simulator {
        program: "no-engine-required".into(),
    };
    for (clause, shape) in [
        ("TIARA_SIGNAL", "Signal(t) program"),
        ("TIARA_STEP(1u 3 4)", "unit step"),
        ("TIARA_PULSE(1u 3 4)", "pulse"),
        (
            "TIARA_PWL(0 3 0 4 1u 3)",
            "piecewise-linear waveform with native timing",
        ),
        (
            "TIARA_TRAPEZOID(1u 3 4 2 1m 1m 1m 1m 1m 1m)",
            "general waveform",
        ),
    ] {
        let mut netlist = a_netlist();
        netlist.lines.push(format!("Vgen 1 0 DC 3 AC 0 {clause}"));
        assert_eq!(
            simulator.run(&netlist),
            Err(Error::Refused(format!(
                "Vgen: its {shape} has no verified external simulator mapping."
            )))
        );
    }
}

#[test]
fn noise_diagnostic_only_recovers_exact_transfer_nulls_on_the_requested_grid() {
    const EXACT_NULL: &str = "Error: Circuit error: Input-referred noise is undefined for 'R2' at 20 Hz because the physical input-to-output transfer is zero while output noise is positive";
    let refused = Error::Refused(format!(
        "[WARN] output has one wired terminal\n{EXACT_NULL}"
    ));
    assert_eq!(noise_transfer_null(&refused, &[10.0, 20.0, 40.0]), Some(1));
    assert_eq!(noise_transfer_null(&refused, &[10.0, 40.0]), None);
    assert_eq!(
        noise_transfer_null(&Error::Io(EXACT_NULL.into()), &[20.0]),
        None
    );

    let extra_failure = Error::Refused(format!("{EXACT_NULL}\nError: No such input source"));
    let underflow = Error::Refused("Error: Circuit error: Input-referred noise gain squared underflowed for source 'V1' at 20 Hz".into());
    assert_eq!(noise_transfer_null(&extra_failure, &[20.0]), None);
    assert_eq!(noise_transfer_null(&underflow, &[20.0]), None);
}

#[test]
fn external_ac_grid_requires_a_complete_sample_for_each_requested_frequency() {
    let mut request = super::write_beside_nothing(&a_netlist()).unwrap();
    request.separate_results = vec![
        request.results.with_extension("ac-001.csv"),
        request.results.with_extension("ac-002.csv"),
    ];
    let paths = &request.separate_results;
    let read = || super::read_ac_grid(paths, &[10.0, 20.0]);
    std::fs::write(&paths[0], "frequency,V(1),P(1)\n10,20,30\n").unwrap();
    assert!(read().is_err());
    for invalid in [
        "frequency,V(1),P(1)\n10,21,31\n",
        "frequency,V(1),P(1)\n20,21,31\n20,22,32\n",
        "frequency,V(1),P(1)\n20,NaN,31\n",
        "frequency,V(2),P(2)\n20,21,31\n",
    ] {
        std::fs::write(&paths[1], invalid).unwrap();
        assert!(read().is_err(), "{invalid}");
    }
    std::fs::write(&paths[1], "frequency,V(1),P(1)\n20,21,31\n").unwrap();
    assert_eq!(
        read().unwrap().rows,
        [vec![10.0, 20.0, 30.0], vec![20.0, 21.0, 31.0]],
    );
}

#[test]
fn equal_sized_concurrent_requests_have_independent_files() {
    let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../.temp")
        .join(format!("simulator-concurrent-{}", std::process::id()));
    std::fs::create_dir(&directory).unwrap();
    let first = a_netlist();
    let second = Netlist {
        lines: vec!["R2 2 0 2k".into()],
        ..a_netlist()
    };
    let barrier = std::sync::Barrier::new(2);
    let (left, right) = std::thread::scope(|scope| {
        let left = scope.spawn(|| {
            barrier.wait();
            super::write_to_directory(&directory, &first).unwrap()
        });
        let right = scope.spawn(|| {
            barrier.wait();
            super::write_to_directory(&directory, &second).unwrap()
        });
        (left.join().unwrap(), right.join().unwrap())
    });
    let left_path = left.circuit.clone();
    let right_path = right.circuit.clone();
    let left_text = std::fs::read_to_string(&left_path).unwrap();
    let right_text = std::fs::read_to_string(&right_path).unwrap();
    std::fs::write(&left.results, "time,V(1)\n0,1\n").unwrap();
    let expected_result = "time,V(2)\n0,2\n";
    std::fs::write(&right.results, expected_result).unwrap();
    let left_directory = left.directory.clone();
    let right_directory = right.directory.clone();
    drop(left);
    let first_removed = !left_directory.exists();
    let remaining_circuit = std::fs::read_to_string(&right.circuit).unwrap();
    let remaining_result = std::fs::read_to_string(&right.results).unwrap();
    drop(right);
    let second_removed = !right_directory.exists();
    std::fs::remove_dir(&directory).unwrap();
    assert_ne!(left_path, right_path);
    assert_eq!(left_text, first.to_text());
    assert_eq!(right_text, second.to_text());
    assert!(first_removed && second_removed);
    assert_eq!(remaining_circuit, second.to_text());
    assert_eq!(remaining_result, expected_result);
}

#[test]
fn incomplete_netlists_are_refused_before_external_request_io() {
    let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../.temp")
        .join(format!(
            "simulator-preflight-{}-missing",
            std::process::id()
        ));
    assert!(!directory.exists());
    let mut netlist = a_netlist();
    netlist
        .wanting
        .push("R1 has no verified pin geometry".into());
    let error = super::write_to_directory(&directory, &netlist).unwrap_err();
    assert_eq!(
        error,
        Error::Refused("R1 has no verified pin geometry".into())
    );
    assert!(!directory.exists());
    let simulator = Simulator {
        program: "unused-test-simulator".into(),
    };
    assert!(!readiness(&netlist, Some(&simulator)).can_run());
    netlist.wanting.clear();
    assert!(matches!(
        super::write_to_directory(&directory, &netlist),
        Err(Error::Io(_))
    ));
}

#[test]
fn stored_spice_commands_are_refused_before_external_request_io() {
    use crate::schematic_document::{Sheet, SpiceTextAction};
    use crate::spice_commands::{CommandRow, PROCESSING_UNSUPPORTED};
    let mut sheet = Sheet::default();
    sheet
        .edit_spice_commands(
            &[CommandRow {
                command: ".TEMP".into(),
                value: "25".into(),
            }],
            None,
            SpiceTextAction::Accept,
        )
        .unwrap();
    let netlist = crate::spice_netlist::of(sheet.document(), "Stored commands");
    let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../.temp")
        .join(format!(
            "spice-command-preflight-{}-missing",
            std::process::id()
        ));
    assert!(!directory.exists());
    assert_eq!(
        super::write_to_directory(&directory, &netlist).unwrap_err(),
        Error::Refused(PROCESSING_UNSUPPORTED.into())
    );
    assert!(!directory.exists());
}

#[test]
fn a_table_is_read_out_of_what_the_simulator_wrote() {
    let table = table_of("time,V(1),V(2)\n0,10,5\n1e-3,10,5\n").unwrap();
    assert_eq!(table.columns, ["time", "V(1)", "V(2)"]);
    assert_eq!(table.rows.len(), 2);
    assert_eq!(table.column("V(1)"), Some(vec![10.0, 10.0]));
    assert_eq!(table.column("V(9)"), None);
    assert!(!table.is_empty());
}

#[test]
fn rspice_csv_layout_trailers_are_not_samples() {
    let data = "time,V(1)\r\n0,1\r\n1e-3,2\r\n";
    let expected = table_of(data).unwrap();
    for footer in [
        "# RSpiceTableLayoutV1,real",
        concat!(
            r#"# RSpiceTableLayoutV2,"{""analysis"":""transient"",""title"":null,""columns"":"#,
            r#"[{""name"":""time"",""kind"":""real"",""quantity"":""time"",""unit"":null},"#,
            r#"{""name"":""V(1)"",""kind"":""real"",""quantity"":""voltage"",""unit"":""V""}]}""#,
        ),
    ] {
        assert_eq!(
            table_of(&format!("{data}{footer}\r\n\r\n")).unwrap(),
            expected
        );
        let misplaced = table_of(&format!("{data}{footer}\r\n2e-3,3\r\n")).unwrap();
        assert!(misplaced.rows[2][0].is_nan());
    }
}

#[test]
fn quoted_headings_and_blank_lines_are_read_as_well() {
    let table = table_of("\"time\",\"V(1)\"\n\n0,1\n\n1,2\n").unwrap();
    assert_eq!(table.columns, ["time", "V(1)"]);
    assert_eq!(table.rows.len(), 2);
}

#[test]
fn a_table_of_nothing_is_refused_rather_than_read_as_empty() {
    assert!(matches!(table_of(""), Err(Error::Unreadable(_))));
}

#[test]
fn a_heading_without_rows_is_a_table_that_measured_nothing() {
    let table = table_of("time,V(1)\n").unwrap();
    assert_eq!(table.columns.len(), 2);
    assert!(table.is_empty());
}

#[test]
fn the_columns_can_be_had_by_name() {
    let table = table_of("time,V(1)\n0,10\n1,20\n").unwrap();
    let found = by_name(&table);
    assert_eq!(found["V(1)"], vec![10.0, 20.0]);
    assert_eq!(found.len(), 2);
}

#[test]
fn a_program_name_carries_this_systems_ending() {
    let named = with_extension(PROGRAM);
    if cfg!(windows) {
        assert_eq!(named, "rspice.exe");
    } else {
        assert_eq!(named, "rspice");
    }
}

#[test]
fn nothing_can_be_run_without_a_simulator() {
    let ready = readiness(&a_netlist(), None);
    assert!(!ready.can_run());
    assert_eq!(ready.why_not().as_deref(), Some("no simulator was found"));
}

#[test]
fn a_circuit_that_is_short_of_something_says_what() {
    let mut netlist = a_netlist();
    netlist.wanting = vec!["R1 has no value".to_owned()];
    let ready = Readiness {
        have_a_simulator: true,
        wanting: netlist.wanting,
    };
    assert!(!ready.can_run());
    assert_eq!(ready.why_not().as_deref(), Some("R1 has no value"));

    let many = Readiness {
        have_a_simulator: true,
        wanting: vec!["one".to_owned(), "two".to_owned(), "three".to_owned()],
    };
    assert_eq!(many.why_not().as_deref(), Some("one, and 2 more"));
}

#[test]
fn a_circuit_with_a_simulator_and_nothing_missing_is_ready() {
    let ready = Readiness {
        have_a_simulator: true,
        wanting: Vec::new(),
    };
    assert!(ready.can_run());
    assert_eq!(ready.why_not(), None);
}

#[test]
fn a_simulator_that_is_not_there_does_not_answer() {
    let missing = Simulator {
        program: std::env::temp_dir().join("tiara-no-such-simulator"),
    };
    assert!(!missing.answers());
    assert!(matches!(missing.check(&a_netlist()), Err(Error::Io(_))));
    assert!(matches!(missing.run(&a_netlist()), Err(Error::Io(_))));
}

#[test]
fn the_variable_is_looked_at_before_the_path() {
    // Not by running anything: the name is what matters, and this
    // records where it is read from so it cannot be renamed by
    // accident.
    assert_eq!(HOME_VARIABLE, "TIARA_SPICE");
}

#[test]
fn what_the_program_said_prefers_the_complaint_over_the_chatter() {
    // Whether a given program refuses a given circuit is the engine's
    // business; what is this module's business is which of the two
    // things it wrote gets carried back.
    assert_eq!(said(b"it went wrong", b"working..."), "it went wrong");
    assert_eq!(said(b"   \n", b"working..."), "working...");
    assert_eq!(said(b"", b""), "");
}
