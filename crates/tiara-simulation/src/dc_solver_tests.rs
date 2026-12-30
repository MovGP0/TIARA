use super::{Error, dc_sweep, operating_point, transient};
use crate::spice_netlist::{Netlist, TransientInitialState};
use tiara_circuit::schematic_file::{TransientIntegration, TransientIntegrationMethod};

const TRAPEZOIDAL: TransientIntegration = TransientIntegration {
    method: TransientIntegrationMethod::Trapezoidal,
    order: 2,
};

#[test]
fn oversized_dense_only_dc_and_ac_stamps_are_refused() {
    // A negative resistor on a schematic forces both TIARA fallback paths.
    let mut deck = a_netlist(&["V1 rail 0 1", "Rneg rail 0 -1k"]);
    for i in 1..tiara_spice::MAX_DENSE_UNKNOWNS {
        deck.lines.push(format!("R{i} n{i} rail 1k"));
    }
    for result in [
        operating_point(&deck),
        crate::ac_solver::ac_nodal(&deck, 1000.),
    ] {
        assert!(
            matches!(result, Err(Error::Beyond(reason)) if reason.contains("dense solver limit"))
        );
    }
}

#[test]
fn sparse_sweeps_still_bound_the_result_table() {
    let mut deck = a_netlist(&["V1 rail 0 1"]);
    for i in 0..tiara_spice::MAX_DENSE_UNKNOWNS {
        deck.lines.push(format!("R{i} n{i} 0 1k"));
    }
    for result in [
        dc_sweep(&deck, "V1", 0., 2500., 1.),
        crate::ac_solver::ac_sweep(&deck, crate::spice_netlist::Sweep::Linear, 1250, 1., 1250.),
    ] {
        assert!(
            matches!(result, Err(Error::Beyond(reason)) if reason.contains("table size limit"))
        );
    }
}

#[test]
fn parallel_dc_sweep_preserves_order_values_and_cancellation() -> Result<(), Error> {
    let circuit = a_netlist(&["V1 a 0 0", "R1 a b 2k", "R2 b 0 1k"]);
    let sweep = || dc_sweep(&circuit, "V1", 6.0, -6.0, -0.5);
    let serial = sweep()?;
    let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    for count in [1, 2, 5] {
        let parallel = crate::parallel::with_workers(count, &cancel, sweep)?;
        assert_eq!(parallel.columns, serial.columns);
        assert_eq!(parallel.rows, serial.rows);
        let index = parallel
            .columns
            .iter()
            .position(|v| v == "V(b)")
            .ok_or(Error::DoesNotSettle)?;
        for row in parallel.rows {
            assert!((row[index] - row[0] / 3.0).abs() < 1e-10);
        }
    }
    cancel.store(true, std::sync::atomic::Ordering::Release);
    assert!(matches!(
        crate::parallel::with_workers(4, &cancel, sweep),
        Err(Error::Cancelled)
    ));
    Ok(())
}

#[test]
fn schematic_model_sweep_preserves_independent_diode_laws() -> Result<(), Error> {
    let circuit = a_netlist(&[
        "I1 0 a 1m",
        "D1 a 0 LocalA",
        "I2 0 b 1m",
        "D2 b 0 LocalB",
        ".MODEL LocalA D (IS=2p N=1.5 RS=20)",
        ".MODEL LocalB D (IS=100p N=1 RS=5)",
    ]);
    let table = dc_sweep(&circuit, "I1", 1e-3, 3e-3, 1e-3)?;
    assert_eq!(table.rows.len(), 3);
    for row in &table.rows {
        for (node, current, scale, emission, rs) in
            [("a", row[0], 2e-12, 1.5, 20.), ("b", 1e-3, 1e-10, 1., 5.)]
        {
            let i = table
                .columns
                .iter()
                .position(|k| *k == format!("V({node})"))
                .ok_or(Error::DoesNotSettle)?;
            let junction = (-current).mul_add(rs, row[i]);
            let thermal = 1.380_649e-23 * 300.15 / 1.602_176_634e-19;
            let evaluated =
                junction.mul_add(1e-12, scale * (junction / (emission * thermal)).exp_m1());
            assert!(
                (evaluated - current).abs() < current * 1e-5,
                "{evaluated} vs {current}"
            );
        }
    }
    assert!(dc_sweep(&circuit, "D1", 0., 1., 1.).is_err());
    Ok(())
}

#[test]
fn schematic_mosfet_dimensions_reach_all_transient_grids() -> Result<(), Error> {
    let netlist = a_netlist(&[
        "Vd d 0 5",
        "Vg g 0 2",
        "M1 d g 0 0 local L=2u W=8u",
        ".MODEL local NMOS (LEVEL=1 KP=200u VTO=1)",
    ]);
    let state = TransientInitialState::OperatingPoint;
    let mut live = super::TransientState::new(&netlist, state)?;
    let expected = -0.5 * 200e-6 * (8. / 2.) * (2_f64 - 1.).powi(2);
    for table in [
        operating_point(&netlist)?,
        super::transient_with_initial_state(&netlist, 1e-6, 3e-6, state)?,
        super::transient_with_ceiling(&netlist, 1e-6, 0., 3e-6, 0.5e-6, state, None)?,
        live.advance(&netlist, 1e-6)?.clone(),
    ] {
        let currents = table.column("I(V1)").ok_or(Error::DoesNotSettle)?;
        assert!(!currents.is_empty());
        for actual in currents {
            assert!((actual - expected).abs() < 1e-9, "{actual} vs {expected}");
        }
    }
    Ok(())
}

#[test]
fn schematic_invalid_model_cannot_fall_back_to_a_default() {
    let deck = a_netlist(&["V1 a 0 0.3", "D1 a 0 invalid", ".MODEL invalid D (IS=-2p)"]);
    for result in [
        operating_point(&deck),
        dc_sweep(&deck, "V1", 0., 0.3, 0.1),
        transient(&deck, 1e-6, 2e-6),
    ] {
        assert!(
            matches!(result,Err(Error::Beyond(ref why)) if why.contains("IS")),
            "{result:?}"
        );
    }
}

#[test]
fn nodesets_find_and_release_the_selected_nonlinear_operating_point() {
    use super::{Circuit, diode, nodeset_operating_point};

    for (card, hinted, upper) in [
        (".TIARA_NODESET NS1 out 0 0.1", 0.1_f64, false),
        (".TIARA_NODESET NS2 out ref 0.6", 0.7, true),
    ] {
        let deck = a_netlist(&[
            "Vref ref 0 0.1",
            "Rref ref 0 1k",
            "R1 out 0 -1k",
            "I1 out 0 0.2m",
            "D1 out 0 D",
            "C1 out 0 1u",
            card,
        ]);
        let circuit = Circuit::read(&deck).unwrap();
        let seeded = nodeset_operating_point(&circuit.parts, &circuit.nodesets, false)
            .unwrap()
            .unwrap();
        assert!((seeded.column("V(out)").unwrap()[0] - hinted).abs() < 1e-10);
        let released = operating_point(&deck).unwrap();
        let voltage = released.column("V(out)").unwrap()[0];
        let diode_current = diode::SATURATION * (voltage / diode::THERMAL).exp_m1();
        assert!((diode_current + 0.2e-3 - voltage / 1000.0).abs() < 1e-11);
        assert_eq!(voltage > 0.5, upper);
        assert!((voltage - hinted).abs() > 0.03);
        assert_eq!(released.columns, ["V(ref)", "V(out)", "I(V1)"]);
        let transient = super::transient_with_initial_state(
            &deck,
            10e-6,
            20e-6,
            TransientInitialState::OperatingPoint,
        )
        .unwrap();
        assert!(
            transient
                .column("V(out)")
                .unwrap()
                .iter()
                .all(|sample| (sample - voltage).abs() < 1e-7)
        );
    }
}

#[test]
fn contradictory_nodesets_name_the_marker_and_fixed_sources_take_precedence() {
    let fixed = operating_point(&a_netlist(&[
        "V1 in 0 1",
        "R1 in 0 1k",
        ".TIARA_NODESET SupplyGuess in 0 0.2",
    ]))
    .unwrap();
    assert!((fixed.column("V(in)").unwrap()[0] - 1.0).abs() < 1e-12);
    let conflict = a_netlist(&[
        "V1 in 0 1",
        "R1 in 0 1k",
        ".TIARA_NODESET NS1 in 0 0.2",
        ".TIARA_NODESET NS2 in 0 0.3",
    ]);
    assert!(
        matches!(operating_point(&conflict), Err(Error::ConflictingPresets(why)) if why.contains("NS2"))
    );
}

#[test]
fn saved_transient_conditions_hold_the_voltage_and_current_with_card_polarity() {
    use TransientInitialState::{OperatingPoint, Saved, Zero};

    let circuit = |storage: &str| Netlist {
        lines: vec!["V1 1 0 1".into(), "R1 1 2 1k".into(), storage.into()],
        ..Netlist::default()
    };
    let rc = circuit("C1 0 2 1u IC=0.4");
    let rl = circuit("L1 2 0 1 ic=-400u");
    for (startup, voltage, current) in [
        (Saved, -0.4, -400e-6),
        (Zero, 0.0, 0.0),
        (OperatingPoint, 1.0, 1e-3),
    ] {
        let solve =
            |netlist| super::transient_with_initial_state(netlist, 5e-6, 200e-6, startup).unwrap();
        let capacitive = solve(&rc);
        let inductive = solve(&rl);
        let capacitor_voltages = capacitive.column("V(2)").unwrap();
        let coil_voltages = inductive.column("V(2)").unwrap();
        let coil_initial = 1000.0_f64.mul_add(-current, 1.0);
        assert!((capacitor_voltages[0] - voltage).abs() < 1e-12);
        // The DC solver's inductor short contributes about 1 pV in this circuit.
        assert!(
            (coil_voltages[0] - coil_initial).abs() < 2e-12,
            "{startup:?} coil voltage at time zero: {} V, expected {coil_initial} V",
            coil_voltages[0]
        );
        for (&voltage_at, (&inductor_at, row)) in capacitor_voltages
            .iter()
            .zip(coil_voltages.iter().zip(&capacitive.rows))
        {
            let decay = (-row[0] / 1e-3).exp();
            assert!((voltage_at - (voltage - 1.0).mul_add(decay, 1.0)).abs() < 0.001);
            assert!(f64::mul_add(coil_initial, -decay, inductor_at).abs() < 0.001);
        }
    }
}

#[test]
fn parallel_capacitors_share_initial_voltage_in_all_startup_modes() {
    use TransientInitialState::{OperatingPoint, Saved, Zero};
    for (mode, first, second, initial) in [
        (
            Saved,
            "C1 out 0 1u IC = 0.25",
            "C2 0 out 3u IC=-0.25",
            0.25_f64,
        ),
        (Saved, "C1 out 0 1u", "C2 0 out 3u IC=-0.25", 0.25),
        (Saved, "C1 out 0 1u IC=0.25", "C2 0 out 3u", 0.25),
        (Zero, "C1 out 0 1u IC=0.25", "C2 0 out 3u IC=0.25", 0.0),
        (
            OperatingPoint,
            "C1 out 0 1u IC=0.25",
            "C2 0 out 3u IC=0.25",
            1.0,
        ),
    ] {
        let deck = a_netlist(&["Vdrive in 0 1", "R1 in out 1k", first, second]);
        let table = super::transient_with_initial_state(&deck, 5e-6, 600e-6, mode).unwrap();
        let output = table.column("V(out)").unwrap();
        let input_current = table.column("I(V1)").unwrap();
        assert!((output[0] - initial).abs() < 1e-12);
        for (index, row) in table.rows.iter().enumerate() {
            let decay = (-row[0] / 4e-3).exp();
            let expected = (initial - 1.0).mul_add(decay, 1.0);
            assert!((output[index] - expected).abs() < 1e-4, "{mode:?}: {row:?}");
            assert!((input_current[index] - (output[index] - 1.0) / 1000.0).abs() < 1e-12);
        }
    }
}

#[test]
fn parallel_capacitors_report_both_conflicting_preset_names() {
    let circuit = a_netlist(&[
        "V1 in 0 1",
        "R1 in out 1k",
        "Cearly out 0 1u IC = 0.25",
        "Clate 0 out 3u IC=0.25",
    ]);
    let result =
        super::transient_with_initial_state(&circuit, 5e-6, 600e-6, TransientInitialState::Saved);
    assert!(
        matches!(result, Err(Error::ConflictingPresets(why)) if why.contains("Cearly and Clate"))
    );
}

#[test]
fn a_source_jump_holds_the_parallel_capacitor_voltage_and_updates_the_source_current() {
    let circuit = a_netlist(&[
        "V1 in 0 DC 0 AC 0 TIARA_STEP(100u 0 1)",
        "R1 in out 1k",
        "C1 out 0 1u IC=0.25",
        "C2 0 out 3u",
    ]);
    let elapsed = 100e-6;
    let table = super::transient_with_initial_state(
        &circuit,
        elapsed,
        2.0 * elapsed,
        TransientInitialState::Saved,
    )
    .unwrap();
    let scaled_step = elapsed / 4e-3;
    let at_jump = 0.25 / (1.0 + scaled_step);
    let after_jump = (at_jump + scaled_step) / (1.0 + scaled_step);
    assert_eq!(table.rows.len(), 3);
    assert_eq!(table.column("V(in)").unwrap(), [0.0, 1.0, 1.0]);
    let output = table.column("V(out)").unwrap();
    let source = table.column("I(V1)").unwrap();
    assert!((output[1] - at_jump).abs() < 1e-12);
    assert!((output[2] - after_jump).abs() < 1e-12);
    assert!((source[1] - (at_jump - 1.0) / 1000.0).abs() < 1e-12);
}

#[test]
fn a_node_voltage_preset_sets_startup_and_releases_the_rc_node() {
    use TransientInitialState::{OperatingPoint, Saved, Zero};
    let circuit = a_netlist(&[
        "V1 1 0 1",
        "R1 1 2 1k",
        "C1 2 0 1u",
        ".TIARA_INITIAL IC1 2 0 0.25",
    ]);
    for (mode, initial) in [(OperatingPoint, 0.25_f64), (Saved, 0.25), (Zero, 0.0)] {
        let table = super::transient_with_initial_state(&circuit, 2e-6, 200e-6, mode).unwrap();
        let output = table.column("V(2)").unwrap();
        assert!((output[0] - initial).abs() < 1e-12);
        for (&actual, row) in output.iter().zip(&table.rows) {
            let expected = (initial - 1.0).mul_add((-row[0] / 1e-3).exp(), 1.0);
            assert!((actual - expected).abs() < 0.001, "{mode:?} {row:?}");
        }
        assert_eq!(
            table
                .columns
                .iter()
                .filter(|name| name.starts_with("I("))
                .count(),
            1
        );
    }
}

#[test]
fn a_differential_preset_sets_the_voltage_across_a_floating_capacitor() {
    use TransientInitialState::{OperatingPoint, Saved, Zero};
    let circuit = a_netlist(&[
        "V1 in 0 1",
        "R1 in out 1k",
        "R2 ref 0 2k",
        "C1 out ref 1u",
        ".TIARA_INITIAL IC2 out ref 0.25",
    ]);
    for (mode, initial) in [(OperatingPoint, 0.25_f64), (Saved, 0.25), (Zero, 0.0)] {
        let table = super::transient_with_initial_state(&circuit, 2e-6, 200e-6, mode).unwrap();
        let out = table.column("V(out)").unwrap();
        let reference = table.column("V(ref)").unwrap();
        assert!((out[0] - reference[0] - initial).abs() < 1e-12);
        for ((&out, &reference), row) in out.iter().zip(&reference).zip(&table.rows) {
            let expected = (initial - 1.0).mul_add((-row[0] / 3e-3).exp(), 1.0);
            let expected_ref = (1.0 - expected) * (2.0 / 3.0);
            assert!((reference - expected_ref).abs() < 0.001, "{mode:?} {row:?}");
            assert!((out - reference - expected).abs() < 0.001);
        }
    }
}

#[test]
fn a_saved_inductor_keeps_its_current_when_a_voltage_preset_releases() {
    let circuit = a_netlist(&[
        "V1 1 0 1",
        "R1 1 2 100",
        "L1 2 0 1m IC=2m",
        ".TIARA_INITIAL IC1 2 0 0.4",
    ]);
    let table =
        super::transient_with_initial_state(&circuit, 50e-9, 20e-6, TransientInitialState::Saved)
            .unwrap();
    let out = table.column("V(2)").unwrap();
    assert!((out[0] - 0.4).abs() < 1e-12);
    for (&actual, row) in out.iter().zip(&table.rows).skip(1) {
        let expected = 0.8 * (-row[0] / 10e-6).exp();
        assert!((actual - expected).abs() < 0.001, "{row:?}");
    }
}

#[test]
fn compatible_voltage_presets_share_equations_and_conflicts_name_the_device() {
    let mut circuit = a_netlist(&[
        "V1 in 0 1",
        "R1 in out 1k",
        "R2 ref 0 2k",
        "C1 out 0 1u IC=0.75",
        ".TIARA_INITIAL IC1 ref 0 0.5",
        ".TIARA_INITIAL IC2 out ref 0.25",
        ".TIARA_INITIAL IC3 0 out -0.75",
    ]);
    let solve = |deck: &Netlist| {
        super::transient_with_initial_state(deck, 2e-6, 20e-6, TransientInitialState::Saved)
    };
    let table = solve(&circuit).unwrap();
    assert!((table.column("V(out)").unwrap()[0] - 0.75).abs() < 1e-12);
    *circuit.lines.last_mut().unwrap() = ".TIARA_INITIAL IC3 0 out -0.8".into();
    assert!(matches!(solve(&circuit), Err(Error::ConflictingPresets(why)) if why.contains("IC3")));
    *circuit.lines.last_mut().unwrap() = ".TIARA_INITIAL IC3 0 out -0.75".into();
    circuit.lines[3] = "C1 out 0 1u IC=0.8".into();
    assert!(matches!(solve(&circuit), Err(Error::ConflictingPresets(why)) if why.contains("C1")));
}

#[test]
fn a_voltage_preset_can_agree_with_a_real_source_without_adding_a_branch() {
    let mut circuit = a_netlist(&[
        "V1 in 0 1",
        "R1 in out 1k",
        "C1 out 0 1u",
        ".TIARA_INITIAL ICdrive in 0 1",
    ]);
    for mode in [
        TransientInitialState::OperatingPoint,
        TransientInitialState::Saved,
    ] {
        let solve = |deck: &Netlist| super::transient_with_initial_state(deck, 2e-6, 20e-6, mode);
        assert!(solve(&circuit).is_ok());
        *circuit.lines.last_mut().unwrap() = ".TIARA_INITIAL ICdrive in 0 2".into();
        assert!(
            matches!(solve(&circuit), Err(Error::ConflictingPresets(why)) if why.contains("ICdrive"))
        );
        *circuit.lines.last_mut().unwrap() = ".TIARA_INITIAL ICdrive in 0 1".into();
    }
}

#[test]
fn transient_ceiling_keeps_the_requested_display_grid_and_solves_the_warmup() {
    let circuit = Netlist {
        lines: vec!["V1 1 0 1".into(), "R1 1 2 1k".into(), "C1 2 0 1u".into()],
        ..Netlist::default()
    };
    let solve = |max_step| {
        super::transient_with_ceiling(
            &circuit,
            400e-6,
            370e-6,
            1300e-6,
            max_step,
            TransientInitialState::Zero,
            None,
        )
    };
    let fine = solve(10e-6).unwrap();
    let coarse = solve(400e-6).unwrap();
    let expected_times = [370e-6, 770e-6, 1170e-6, 1300e-6];
    assert_eq!(fine.rows.len(), expected_times.len());
    assert_eq!(fine.column("time"), coarse.column("time"));
    let voltage = fine.column("V(2)").unwrap();
    let coarse_voltage = coarse.column("V(2)").unwrap();
    for (index, (&time, row)) in expected_times.iter().zip(&fine.rows).enumerate() {
        assert!((row[0] - time).abs() < 1e-16);
        let expected = 1.0 - (-time / 1e-3).exp();
        assert!((voltage[index] - expected).abs() < 0.002, "{}", row[0]);
        assert!((coarse_voltage[index] - expected).abs() > 0.03);
    }
    let error = solve(1e-12).unwrap_err().to_string();
    assert!(error.contains("one million"), "{error}");
}

#[test]
fn loose_transient_ceiling_keeps_warmup_integration_at_the_requested_cadence() {
    let circuit = Netlist {
        lines: vec!["V1 1 0 1".into(), "R1 1 2 1k".into(), "C1 2 0 1u".into()],
        ..Netlist::default()
    };
    let table = super::transient_with_ceiling(
        &circuit,
        100e-6,
        2e-3,
        3e-3,
        5e-3,
        TransientInitialState::Zero,
        None,
    )
    .unwrap();
    let expected = 1.0 - 1.1_f64.powi(-20);
    assert!((table.rows[0][0] - 2e-3).abs() < 1e-16);
    assert!((table.column("V(2)").unwrap()[0] - expected).abs() < 1e-12);
}

#[test]
fn transient_ceiling_preserves_internal_and_sample_aligned_source_edges() {
    let circuit = Netlist {
        lines: vec![
            "V1 1 0 TIARA_PWL(0 0 250u 0 250u 1 700u 1 700u 0 1m 0)".into(),
            "R1 1 2 1k".into(),
            "C1 2 0 1u".into(),
        ],
        ..Netlist::default()
    };
    let table = super::transient_with_ceiling(
        &circuit,
        250e-6,
        250e-6,
        1e-3,
        10e-6,
        TransientInitialState::Zero,
        None,
    )
    .unwrap();
    let input = table.column("V(1)").unwrap();
    let output = table.column("V(2)").unwrap();
    assert_eq!(input, [1.0, 1.0, 0.0, 0.0]);
    assert!(output[0].abs() < 1e-12);
    for (row, voltage) in table.rows.iter().skip(1).zip(output.iter().skip(1)) {
        let expected = 1.0
            - (-(row[0] - 250e-6) / 1e-3).exp()
            - (1.0 - (-(row[0] - 700e-6).max(0.0) / 1e-3).exp());
        assert!((voltage - expected).abs() < 0.002, "{}", row[0]);
    }
}

#[test]
fn accepted_transient_samples_include_exact_discontinuities_and_their_right_limits() {
    let circuit = Netlist {
        lines: vec![
            "V1 1 0 TIARA_PWL(0 0 250u 0 250u 1 700u 1 700u 0 1m 0)".into(),
            "R1 1 2 1k".into(),
            "C1 2 0 1u".into(),
        ],
        ..Netlist::default()
    };
    let table = super::transient_with_ceiling(
        &circuit,
        0.0,
        240e-6,
        1e-3,
        1e10,
        TransientInitialState::OperatingPoint,
        None,
    )
    .unwrap();
    let times = table.column("time").unwrap();
    let input = table.column("V(1)").unwrap();
    let output = table.column("V(2)").unwrap();
    for (time, level) in [(250e-6_f64, 1.0), (700e-6_f64, 0.0)] {
        let edge = times
            .iter()
            .position(|&at| (at - time).abs() < 1e-17)
            .unwrap();
        assert!((input[edge] - level).abs() < 1e-12);
        let analytical = 1.0 - (-(time - 250e-6) / 1e-3).exp();
        assert!((output[edge] - analytical).abs() < 0.001);
    }
    for (&time, voltage) in times.iter().zip(output) {
        assert!(time >= 240e-6);
        let expected = 1.0
            - (-(time - 250e-6).max(0.0) / 1e-3).exp()
            - (1.0 - (-(time - 700e-6).max(0.0) / 1e-3).exp());
        assert!((voltage - expected).abs() < 0.001, "{time} {voltage}");
    }
}

#[test]
fn accepted_transient_samples_resolve_a_sine_in_a_resistive_circuit() {
    let circuit = Netlist {
        lines: vec!["V1 1 0 SIN(0 1 10k)".into(), "R1 1 0 1k".into()],
        ..Netlist::default()
    };
    let table = super::transient_with_ceiling(
        &circuit,
        0.0,
        0.0,
        5e-3,
        1e10,
        TransientInitialState::OperatingPoint,
        None,
    )
    .unwrap();
    let times = table.column("time").unwrap();
    let input = table.column("V(1)").unwrap();
    assert!(times.windows(2).all(|pair| pair[1] - pair[0] < 2e-6));
    assert!(input.iter().any(|&value| value > 0.999));
    assert!(input.iter().any(|&value| value < -0.999));
}

#[test]
fn accepted_transient_samples_resolve_fast_saved_energy_in_a_long_window() {
    for (source, initial, target) in [("V1 1 0 0", 1.0_f64, 0.0), ("V1 1 0 1", 0.0, 1.0)] {
        let circuit = Netlist {
            lines: vec![
                source.into(),
                "R1 1 2 1k".into(),
                format!("C1 2 0 1f IC={initial}"),
            ],
            ..Netlist::default()
        };
        let table = super::transient_with_ceiling(
            &circuit,
            0.0,
            0.0,
            1.0,
            1e10,
            TransientInitialState::Saved,
            None,
        )
        .unwrap();
        let times = table.column("time").unwrap();
        let voltage = table.column("V(2)").unwrap();
        let transition = times
            .iter()
            .zip(voltage)
            .take_while(|(time, _)| **time < 5e-12)
            .collect::<Vec<_>>();
        assert!(transition.len() > 10, "{transition:?}");
        for (time, measured) in transition {
            let decay = (-time / 1e-12).exp();
            let expected = (initial - target).mul_add(decay, target);
            assert!((measured - expected).abs() < 0.002, "{time} {measured}");
        }
    }
}

fn dc_fixture(relative: &str) -> tiara_circuit::schematic_document::Document {
    let path = std::path::Path::new(env!("TIARA_TEST_FIXTURES"))
        .to_path_buf()
        .join(relative);
    let mut symbols = tiara_circuit::symbol_library::SymbolLibrary::at(None);
    tiara_circuit::schematic_file::read_with_symbols(&path, &mut symbols).unwrap()
}

#[test]
fn native_voltage_source_drives_the_divider_with_correct_polarity() {
    use tiara_circuit::schematic_document::{Point, Sheet};
    use tiara_circuit::spice_netlist::{Sweep, native_operating_point, node_at, of};
    let document = dc_fixture("analog/divider.tsc");
    let source_node = node_at(&document, Point::new(10, 15)).unwrap();
    let output = node_at(&document, Point::new(22, 12)).unwrap();
    assert_eq!(node_at(&document, Point::new(10, 20)).as_deref(), Some("0"));
    let mut sheet = Sheet::holding(document);
    let id = sheet
        .document()
        .parts()
        .iter()
        .find(|part| part.kind == "VS")
        .unwrap()
        .id;

    for (entered, dc) in [("10", 10.0_f64), ("-5", -5.0), ("0", 0.0)] {
        sheet.set_value(id, entered);
        let deck = native_operating_point(sheet.document(), "Native DC divider").unwrap();
        assert!(
            deck.lines
                .contains(&format!("VS1 {source_node} 0 DC {dc:e} AC 0"))
        );
        let result = operating_point(&deck).unwrap();
        let expected = dc * 8.0 / (2.0 + 8.0);
        let column = format!("V({output})");
        assert!((result.column(&column).unwrap()[0] - expected).abs() < 1e-10);
        let ac_deck = of(sheet.document(), "Native divider excitation");
        let small_signal =
            crate::ac_solver::ac_sweep(&ac_deck, Sweep::Linear, 1, 1000.0, 1000.0).unwrap();
        assert!(small_signal.column(&column).unwrap()[0].abs() < 1e-10);
    }
}

#[test]
fn a_ground_shunt_loads_the_divider_and_draws_the_expected_source_current() {
    let circuit = a_netlist(&[
        "V1 1 0 DC 10 AC 0",
        "R1 1 2 2",
        "R2 2 0 8",
        "G_TIARA_SHUNT_1 1 0 1 0 1.25e-1",
        "G_TIARA_SHUNT_2 2 0 2 0 1.25e-1",
    ]);
    let table = operating_point(&circuit).unwrap();
    let load = 1.0 / (1.0 / 8.0 + 0.125);
    let voltage = 10.0 * load / (2.0 + load);
    let current = 10.0_f64.mul_add(0.125, (10.0 - voltage) / 2.0);
    assert!((table.column("V(2)").unwrap()[0] - voltage).abs() < 1e-10);
    assert!((table.column("I(V1)").unwrap()[0] + current).abs() < 1e-10);
}

mod meter_fixture {
    include!(concat!(env!("TIARA_TEST_FIXTURES"), "/meters/symbols.rs"));
}

fn meter_circuit(file: &str) -> tiara_circuit::schematic_document::Document {
    let path = std::path::Path::new(env!("TIARA_TEST_FIXTURES"))
        .join("meters")
        .join(file);
    tiara_circuit::schematic_file::read_with_symbols(&path, &mut meter_fixture::symbols()).unwrap()
}

#[test]
fn native_current_source_follows_the_arrow_into_the_power_load() {
    use tiara_circuit::schematic_document::{Point, Sheet};
    use tiara_circuit::spice_netlist::{node_at, of};
    let document = meter_circuit("dc-power.tsc");
    let output = node_at(&document, Point::new(23, 18)).unwrap();
    assert_eq!(node_at(&document, Point::new(23, 23)).as_deref(), Some("0"));
    let return_node = node_at(&document, Point::new(33, 20)).unwrap();
    let meter = document
        .parts()
        .iter()
        .find(|part| part.kind == "PowerMeter")
        .unwrap()
        .id;
    let mut sheet = Sheet::holding(document);
    let id = sheet
        .document()
        .parts()
        .iter()
        .find(|part| part.kind == "IS")
        .unwrap()
        .id;
    for (entered, amps) in [("2", 2.0_f64), ("-2", -2.0)] {
        sheet.set_value(id, entered);
        let deck = of(sheet.document(), "Native DC current load");
        assert!(deck.wanting.is_empty(), "{:?}", deck.wanting);
        assert!(deck.lines.contains(&format!(
            "V_TIARA_METER_{} {return_node} 0 DC 0 AC 0",
            meter.number()
        )));
        assert!(
            deck.lines
                .contains(&format!("I_{} 0 {output} DC {amps:e} AC 0", id.number()))
        );
        let result = operating_point(&deck).unwrap();
        let expected = amps * 2000.0;
        assert!((result.column(&format!("V({output})")).unwrap()[0] - expected).abs() < 1e-9);
        assert!((result.column("I(V1)").unwrap()[0] - amps).abs() < 1e-12);
    }
}

#[test]
fn native_voltage_generator_stamps_dc_bias_with_its_own_polarity() {
    use tiara_circuit::schematic_document::{Point, Sheet};
    use tiara_circuit::spice_netlist::{native_operating_point, node_at};

    let euler = dc_fixture("analog/step.tsc");
    let mut voltage = Sheet::holding(euler);
    let source = voltage
        .document()
        .parts()
        .iter()
        .find(|part| part.kind == "VG")
        .unwrap()
        .id;
    voltage.set_value(source, "3");
    let output = node_at(voltage.document(), Point::new(28, 20)).unwrap();
    assert_eq!(
        node_at(voltage.document(), Point::new(23, 25)).as_deref(),
        Some("0")
    );
    let deck =
        native_operating_point(voltage.document(), "Euler without transient excitation").unwrap();
    let table = operating_point(&deck).unwrap();
    assert!((table.column(&format!("V({output})")).unwrap()[0] - 3.0).abs() < 1e-8);
}

#[test]
fn native_current_generator_stamps_dc_bias_with_its_own_polarity() {
    use tiara_circuit::schematic_document::{Point, Sheet, WireKind};
    use tiara_circuit::spice_netlist::{native_operating_point, node_at};

    let mut current = Sheet::holding(meter_circuit("divider.tsc"));
    let meter = current
        .document()
        .parts()
        .iter()
        .find(|part| part.kind == "Ammeter")
        .unwrap()
        .id;
    current.select(meter, false);
    current.delete_selection();
    // Replace the meter with an ideal wire to test the generator stamping
    // independently of the meter branch equation.
    assert!(
        current
            .draw_wire(Point::new(33, 15), Point::new(33, 20), WireKind::Wire)
            .is_some()
    );
    let output = node_at(current.document(), Point::new(23, 20)).unwrap();
    let deck = native_operating_point(current.document(), "Native current divider").unwrap();
    assert!(deck.lines.contains(&format!("Ig 0 {output} DC 3e-2 AC 0")));
    let table = operating_point(&deck).unwrap();
    let expected = 0.03 / (1.0 / 10_000.0 + 1.0 / 20_000.0);
    assert!((table.column(&format!("V({output})")).unwrap()[0] - expected).abs() < 1e-8);
}

#[test]
fn biased_rl_transient_initializes_from_the_solved_inductor_current() {
    let circuit = a_netlist(&[
        "V1 in 0 DC 3 AC 0 TIARA_STEP(0 3 4)",
        "L1 in out 1m",
        "R1 out 0 1k",
    ]);
    let step = 5e-9;
    let result = super::transient_with_initial_state(
        &circuit,
        step,
        step,
        TransientInitialState::OperatingPoint,
    )
    .unwrap();
    let voltage = result.column("V(out)").unwrap();
    let bias_voltage = 3.0 * (1000.0 / (1000.0 + 1e-9));
    let ratio: f64 = step * 1000.0 / 1e-3;
    let expected = 4.0f64.mul_add(ratio, bias_voltage) / (1.0 + ratio);
    assert!((voltage[0] - bias_voltage).abs() < 1e-10);
    assert!((voltage[1] - expected).abs() < 1e-10);
}

#[test]
fn rl_unit_step_matches_the_analytic_response() {
    use tiara_circuit::schematic_document::{Point, Sheet};
    use tiara_circuit::spice_netlist::{Analysis, native_transient, node_at};

    let euler = dc_fixture("analog/step.tsc");
    let mut sheet = Sheet::holding(euler);
    let source = sheet
        .document()
        .parts()
        .iter()
        .find(|part| part.kind == "VG")
        .unwrap()
        .id;
    let input = node_at(sheet.document(), Point::new(23, 20)).unwrap();
    let output = node_at(sheet.document(), Point::new(28, 20)).unwrap();
    let step = 5e-9;
    let duration = 20e-6;
    let integration = Some(TransientIntegration {
        method: TransientIntegrationMethod::Gear,
        order: 2,
    });
    for bias in [0.0, 1.5] {
        sheet.set_value(source, bias.to_string());
        let initial_state = TransientInitialState::OperatingPoint;
        let analysis = Analysis::TransientConfigured {
            max_step: None,
            step: "5n".into(),
            stop: "20u".into(),
            start: "0".into(),
            initial_state,
            integration,
        };
        let deck = native_transient(sheet.document(), "Euler", analysis).unwrap();
        let result =
            super::transient_with_integration(&deck, step, duration, initial_state, integration)
                .unwrap();
        let driven = result.column(&format!("V({input})")).unwrap();
        let observed = result.column(&format!("V({output})")).unwrap();
        let time = result.column("time").unwrap();
        assert!((driven[0] - bias).abs() < 1e-8);
        assert!((observed[0] - bias).abs() < 1e-8);
        // EULER.IPR uses 1-exp(-R/L*t) for the resistor voltage. The
        // test circuit has R=1 kΩ, L=1 mH and a unit source amplitude.
        let inverse_tau = 1000.0 / 1e-3;
        for (&at, (&drive, &seen)) in time[1..].iter().zip(driven[1..].iter().zip(&observed[1..])) {
            let expected = 1.0 - (-at * inverse_tau).exp();
            assert!((drive - (bias + 1.0)).abs() < 1e-8);
            assert!(
                (seen - (bias + expected)).abs() < 3e-5,
                "{at}: {seen} versus {expected}"
            );
        }
    }
}

#[test]
fn direct_solvers_honor_netlist_preflight_diagnostics() {
    let mut netlist = a_netlist(&["V1 a 0 10", "R1 a out 1k", "R2 out 0 1k"]);
    let table = operating_point(&netlist).unwrap();
    let expected = 10.0 * 1000.0 / (1000.0 + 1000.0);
    assert!((table.column("V(out)").unwrap()[0] - expected).abs() < 1e-9);
    let reason = "Stored command processing is unavailable";
    netlist.wanting.push(reason.into());
    assert_eq!(
        operating_point(&netlist).unwrap_err(),
        Error::Beyond(reason.into())
    );
    assert_eq!(
        crate::ac_solver::ac_sweep(&netlist, crate::spice_netlist::Sweep::Linear, 2, 1.0, 10.0)
            .unwrap_err(),
        Error::Beyond(reason.into())
    );
    assert_eq!(
        crate::symbolic::transfer(&netlist, "out").unwrap_err(),
        Error::Beyond(reason.into())
    );
    assert_eq!(
        crate::algebra::transfer(&netlist, "out").unwrap_err(),
        Error::Beyond(reason.into())
    );
}

#[test]
fn interactive_transient_keeps_capacitor_voltage_when_the_source_changes() {
    use crate::spice_netlist::TransientInitialState;
    let mut circuit = a_netlist(&["V1 a 0 10", "R1 a out 1k", "C1 out 0 1u"]);
    let mut state = super::TransientState::new(&circuit, TransientInitialState::Zero).unwrap();
    let step = 1e-4;
    let ratio = step / (1000.0 * 1e-6);
    let mut expected = 0.0;
    for index in 1..=40 {
        let source = if index <= 20 { 10.0 } else { 2.0 };
        circuit.lines[0] = format!("V1 a 0 {source}");
        expected = f64::mul_add(ratio, source, expected) / (1.0 + ratio);
        let table = state.advance(&circuit, step).unwrap();
        assert!((table.column("V(out)").unwrap()[0] - expected).abs() < 1e-9);
        assert!(f64::from(index).mul_add(-step, table.rows[0][0]).abs() < 1e-12);
    }
    let before = state.sample().clone();
    circuit.lines[1] = "R1 a moved 1k".to_owned();
    assert!(
        state
            .advance(&circuit, step)
            .unwrap_err()
            .to_string()
            .contains("topology")
    );
    assert_eq!(state.sample(), &before);
}

#[test]
fn interactive_transient_keeps_inductor_current_and_rejects_invalid_steps_atomically() {
    use crate::spice_netlist::TransientInitialState;
    let mut circuit = a_netlist(&["V1 a 0 10", "R1 a out 10", "L1 out 0 1m"]);
    let mut state = super::TransientState::new(&circuit, TransientInitialState::Zero).unwrap();
    let step = 1e-5_f64;
    let mut expected = 0.0;
    for index in 1..=40 {
        let source = if index <= 20 { 10.0 } else { 0.0 };
        circuit.lines[0] = format!("V1 a 0 {source}");
        expected = (step / 1e-3).mul_add(source, expected) / (1.0 + step * 10.0 / 1e-3);
        let table = state.advance(&circuit, step).unwrap();
        assert!((-table.column("I(V1)").unwrap()[0] - expected).abs() < 1e-9);
    }
    let before = state.sample().clone();
    for step in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert!(state.advance(&circuit, step).is_err());
        assert_eq!(state.sample(), &before);
    }
    let charged =
        super::TransientState::new(&circuit, TransientInitialState::OperatingPoint).unwrap();
    assert!(charged.sample().column("I(V1)").unwrap()[0].abs() < 1e-9);
}

#[test]
fn dc_sweep_includes_the_exact_end_value_for_a_non_dividing_increment() {
    let circuit = a_netlist(&["V1 1 0 0", "R1 1 0 1k"]);
    let table = dc_sweep(&circuit, "V1", 0.0, 1.0, 0.3).unwrap();
    let inputs = table.column("V1").unwrap();
    assert_eq!(inputs.len(), 5);
    assert!((inputs.last().unwrap() - 1.0).abs() < 1e-12);
    for (input, output) in inputs.iter().zip(table.column("V(1)").unwrap()) {
        assert!((input - output).abs() < 1e-12);
    }
}

// DC-DESCENDING-RUN-001: voltage and current source output follows Ohm's law.
#[test]
fn descending_dc_sources_preserve_order_and_physical_values() {
    for (source, lines, from, to, step, scale) in [
        ("V1", ["V1 1 0 0", "R1 1 0 1k"], 2.0, -1.0, -0.75, 1.0),
        (
            "I1",
            ["I1 0 1 0", "R1 1 0 1k"],
            0.002,
            -0.001,
            -0.00075,
            1000.0,
        ),
    ] {
        let table = dc_sweep(&a_netlist(&lines), source, from, to, step).unwrap();
        let input = table.column(source).unwrap();
        assert_eq!(input.len(), 5);
        for (at, (value, output)) in input.iter().zip(table.column("V(1)").unwrap()).enumerate() {
            let expected = step.mul_add(f64::from(u32::try_from(at).unwrap()), from);
            assert!((value - expected).abs() < 1e-12);
            assert!((output - value * scale).abs() < 1e-10);
        }
    }
}

fn a_netlist(lines: &[&str]) -> Netlist {
    Netlist {
        title: "Test".to_owned(),
        lines: lines.iter().map(|it| (*it).to_owned()).collect(),
        asking: Some(crate::spice_netlist::Analysis::OperatingPoint),
        ..Netlist::default()
    }
}

fn voltage(table: &crate::simulator::Table, node: &str) -> f64 {
    table.column(&format!("V({node})")).unwrap()[0]
}

fn program_deck(source: &str) -> Netlist {
    let mut deck = a_netlist(&["Itest 0 out DC 0.001 AC 0 TIARA_SIGNAL", "R1 out 0 2k"]);
    deck.programs = Some(std::sync::Arc::new(crate::spice_netlist::NativePrograms {
        sources: [("Itest".into(), source.into())].into(),
        inputs: tiara_circuit::schematic_document::values::SignalInputs::default(),
    }));
    deck
}

#[test]
fn signal_program_current_bias_and_loaded_node_follow_each_solution_time() -> Result<(), Error> {
    let deck = program_deck("Function Signal(t); Begin Signal:=t*t; End;");
    let mut table = transient(&deck, 0.125, 1.)?;
    crate::run_results::append_transient_excitation(
        &deck,
        &mut table,
        Some(TransientInitialState::OperatingPoint),
    )
    .unwrap();
    let volts = table.column("V(out)").unwrap();
    let drive = table.column("Excitation I(Itest)").unwrap();
    assert_eq!(table.rows.len(), 9);
    for (i, row) in table.rows.iter().enumerate() {
        let current = row[0].mul_add(row[0], 0.001);
        assert!((drive[i] - current).abs() < 1e-14);
        assert!(2000_f64.mul_add(-current, volts[i]).abs() < 1e-10);
    }
    Ok(())
}

#[test]
fn signal_program_errors_identify_device_phase_and_location() {
    for (source, phase) in [
        ("Function Signal(t); Begin Signal:=; End;", "compile error"),
        (
            "Function Signal(t); Begin Signal:=1/(1-t); End;",
            "evaluation at t=1e0",
        ),
    ] {
        let message = transient(&program_deck(source), 0.125, 1.)
            .unwrap_err()
            .to_string();
        for expected in ["Itest", "Signal(t)", phase, "line 1, column"] {
            assert!(message.contains(expected), "{message}");
        }
    }
    let mut detached = program_deck("");
    detached.programs = None;
    assert!(
        transient(&detached, 0.125, 1.)
            .unwrap_err()
            .to_string()
            .contains("Itest")
    );
}

#[test]
fn a_divider_of_two_equal_resistors_halves_the_voltage() {
    let table = operating_point(&a_netlist(&["V1 1 0 10", "R1 1 2 1k", "R2 2 0 1k"])).unwrap();
    assert!((voltage(&table, "1") - 10.0).abs() < 1e-9);
    assert!((voltage(&table, "2") - 5.0).abs() < 1e-9);
}

#[test]
fn an_uneven_divider_divides_by_the_ratio() {
    // 10 V across 1k and 3k puts 7.5 V at the middle.
    let table = operating_point(&a_netlist(&["V1 1 0 10", "R1 1 2 1k", "R2 2 0 3k"])).unwrap();
    assert!((voltage(&table, "2") - 7.5).abs() < 1e-9);
}

#[test]
fn the_current_through_a_source_is_worked_out_too() {
    // 10 V across 2k in total draws 5 mA, and it leaves the source's
    // first node, so the unknown is negative.
    let table = operating_point(&a_netlist(&["V1 1 0 10", "R1 1 2 1k", "R2 2 0 1k"])).unwrap();
    let current = table.column("I(V1)").unwrap()[0];
    assert!((current.abs() - 5e-3).abs() < 1e-9, "{current}");
}

#[test]
fn a_current_source_into_a_resistor_makes_its_own_voltage() {
    // 1 mA through 1k is 1 V.
    let table = operating_point(&a_netlist(&["I1 0 1 1m", "R1 1 0 1k"])).unwrap();
    assert!((voltage(&table, "1") - 1.0).abs() < 1e-9);
}

#[test]
fn ac_source_phase_is_not_interpreted_as_a_dc_source_value() {
    for source in ["V1 out 0 AC 2 90", "I1 0 out AC 2m 90"] {
        let table = operating_point(&a_netlist(&[source, "R1 out 0 1k"])).unwrap();
        assert!(table.column("V(out)").unwrap()[0].abs() < 1e-12, "{source}");
    }
}

#[test]
fn explicit_source_fields_keep_dc_expressions_separate_from_ac_values() {
    for (source, expected) in [
        ("V1 out 0 2 + 3 AC 2 -90", 2.0 + 3.0),
        ("V1 out 0 AC=2 -90 DC=2 + 3", 2.0 + 3.0),
        ("I1 0 out DC 2m + 3m AC 2m 90", (2e-3 + 3e-3) * 1000.0),
    ] {
        let table = operating_point(&a_netlist(&[source, "R1 out 0 1k"])).unwrap();
        assert!((table.column("V(out)").unwrap()[0] - expected).abs() < 1e-12);
    }
}

#[test]
fn time_varying_sources_keep_dc_ac_and_transient_excitation_separate() {
    use crate::spice_netlist::{Sweep, TransientInitialState};

    let circuit = a_netlist(&[
        "V1 drive 0 DC=2 + 3 PWL(0, 1, 2m, 5) AC=2 -30",
        "R1 drive 0 1k",
        "I1 0 load AC 1m 90 PWL (0 1m 2m 5m) DC 200u ; native bias is independent",
        "R2 load 0 1k",
        "V2 unexcited 0 PWL(0 1 1m 2)",
        "R3 unexcited 0 1k",
    ]);
    let bias = operating_point(&circuit).unwrap();
    assert!((voltage(&bias, "drive") - 5.0).abs() < 1e-10);
    let load_bias = 200e-6 * 1000.0;
    assert!((voltage(&bias, "load") - load_bias).abs() < 1e-10);
    assert!((voltage(&bias, "unexcited") - 1.0).abs() < 1e-10);
    let ac = crate::ac_solver::ac_sweep(&circuit, Sweep::Linear, 1, 1000.0, 1000.0).unwrap();
    assert!((voltage(&ac, "drive") - 2.0).abs() < 1e-10);
    assert!((ac.column("P(drive)").unwrap()[0] + 30.0).abs() < 1e-10);
    let load_magnitude = 1e-3 * 1000.0;
    assert!((voltage(&ac, "load") - load_magnitude).abs() < 1e-10);
    assert!((ac.column("P(load)").unwrap()[0] - 90.0).abs() < 1e-10);
    assert!(voltage(&ac, "unexcited").abs() < 1e-10);

    let initial = TransientInitialState::OperatingPoint;
    let step = 1e-3;
    let batch = super::transient_with_initial_state(&circuit, step, 3.0 * step, initial).unwrap();
    let mut continuous = super::TransientState::new(&circuit, initial).unwrap();
    assert_eq!(continuous.sample().rows[0], batch.rows[0]);
    for row in &batch.rows[1..] {
        assert_eq!(&continuous.advance(&circuit, step).unwrap().rows[0], row);
    }
    let zero = transient(&circuit, step, step).unwrap();
    for (node, bias) in [("drive", 5.0), ("load", load_bias)] {
        let values = batch.column(&format!("V({node})")).unwrap();
        for (&actual, expected) in values.iter().zip([bias, f64::midpoint(1.0, 5.0), 5.0, 5.0]) {
            assert!((actual - expected).abs() < 1e-10);
        }
        assert!((voltage(&zero, node) - 1.0).abs() < 1e-10);
    }
}

#[test]
fn unit_step_uses_separate_dc_ac_and_one_sided_transient_values() {
    let circuit = a_netlist(&[
        "V1 in 0 DC 3 AC 2 -30 TIARA_STEP(600u 3 1)",
        "R1 in out 1k",
        "C1 out 0 1u",
    ]);
    assert!((voltage(&operating_point(&circuit).unwrap(), "out") - 3.0).abs() < 1e-10);
    let ac = crate::ac_solver::ac_sweep(
        &circuit,
        crate::spice_netlist::Sweep::Linear,
        1,
        1000.0,
        1000.0,
    )
    .unwrap();
    assert!((voltage(&ac, "in") - 2.0).abs() < 1e-10);
    assert!((ac.column("P(in)").unwrap()[0] + 30.0).abs() < 1e-10);

    let initial = TransientInitialState::OperatingPoint;
    let gear = Some(TransientIntegration {
        method: TransientIntegrationMethod::Gear,
        order: 6,
    });
    let at_edge =
        super::transient_with_integration(&circuit, 300e-6, 900e-6, initial, gear).unwrap();
    let source = at_edge.column("V(in)").unwrap();
    let capacitor = at_edge.column("V(out)").unwrap();
    for (&actual, expected) in source.iter().zip([3.0, 3.0, 1.0, 1.0]) {
        assert!((actual - expected).abs() < 1e-10);
    }
    let mut continuous = super::TransientState::with_integration(&circuit, initial, gear).unwrap();
    let ratio = 300e-6 / (1000.0 * 1e-6);
    for (&actual, expected) in capacitor
        .iter()
        .zip([3.0, 3.0, 3.0, (3.0 + ratio) / (1.0 + ratio)])
    {
        assert!((actual - expected).abs() < 1e-10);
    }
    for row in &at_edge.rows[1..] {
        let actual = continuous.advance(&circuit, 300e-6).unwrap();
        assert!(
            actual.rows[0]
                .iter()
                .zip(row)
                .all(|(left, right)| (left - right).abs() < 1e-10)
        );
    }
    let off_grid = super::transient_with_integration(&circuit, 1e-3, 1e-3, initial, gear).unwrap();
    let ratio = 400e-6 / (1000.0 * 1e-6);
    let expected = (3.0 + ratio) / (1.0 + ratio);
    assert!((off_grid.column("V(out)").unwrap()[1] - expected).abs() < 1e-10);
}

#[test]
fn transient_integrates_at_pwl_corners_between_report_times() {
    let circuit = a_netlist(&[
        "V1 in 0 DC 0 PWL(0 0 200u 0 300u 10 400u 0)",
        "R1 in out 1k",
        "C1 out 0 1u",
    ]);
    let table = transient(&circuit, 1e-3, 1e-3).unwrap();
    assert_eq!(table.rows.len(), 2);
    // At the pulse's peak, backward Euler charges for 100 us at 10 V.
    // The following two intervals discharge for 100 us and 600 us.
    let tau = 1000.0 * 1e-6;
    let charge = 10.0 * 100e-6 / (tau + 100e-6);
    let tail = charge * tau / (tau + 100e-6) * tau / (tau + 600e-6);
    assert!((table.column("V(out)").unwrap()[1] - tail).abs() < 1e-10);
    let mut continuous =
        super::TransientState::new(&circuit, crate::spice_netlist::TransientInitialState::Zero)
            .unwrap();
    assert_eq!(
        continuous.advance(&circuit, 1e-3).unwrap().rows[0],
        table.rows[1]
    );
}

#[test]
fn gear_orders_match_rc_and_rl_recursions_and_converge() {
    // Independent constant-step BDF stencils, with the newest value first.
    let coefficients: [&[f64]; 6] = [
        &[1.0, -1.0],
        &[1.5, -2.0, 0.5],
        &[11.0 / 6.0, -3.0, 1.5, -1.0 / 3.0],
        &[25.0 / 12.0, -4.0, 3.0, -4.0 / 3.0, 0.25],
        &[137.0 / 60.0, -5.0, 5.0, -10.0 / 3.0, 1.25, -0.2],
        &[49.0 / 20.0, -6.0, 7.5, -20.0 / 3.0, 3.75, -1.2, 1.0 / 6.0],
    ];
    let circuit = a_netlist(&[
        "V1 in 0 10",
        "R1 in rc 1k",
        "C1 rc 0 1u",
        "R2 in rl 1k",
        "L1 rl 0 1",
    ]);
    let tau = 1000.0 * 1e-6;
    let duration = 1e-3;
    let analytical = 10.0 * (1.0 - (-1.0_f64).exp());
    for order in 1..=6 {
        let integration = Some(TransientIntegration {
            method: TransientIntegrationMethod::Gear,
            order,
        });
        let initial = TransientInitialState::Zero;
        let step = 10e-6;
        let batch =
            super::transient_with_integration(&circuit, step, duration, initial, integration)
                .unwrap();
        let mut live =
            super::TransientState::with_integration(&circuit, initial, integration).unwrap();
        let observed_times = batch.column("time").unwrap();
        let capacitor = batch.column("V(rc)").unwrap();
        let inductor = batch.column("V(rl)").unwrap();
        let drive = batch.column("V(in)").unwrap();
        let ratio = step / tau;
        let mut expected = vec![0.0];
        for row in 1..observed_times.len() {
            let stencil = coefficients[usize::from(order).min(row) - 1];
            let history: f64 = stencil[1..]
                .iter()
                .zip(expected.iter().rev())
                .map(|(coefficient, previous)| coefficient * previous)
                .sum();
            let value = ratio.mul_add(10.0, -history) / (stencil[0] + ratio);
            assert!(
                (capacitor[row] - value).abs() < 1e-9,
                "Gear {order}, RC point {row}"
            );
            assert!(
                (drive[row] - inductor[row] - value).abs() < 1e-9,
                "Gear {order}, RL point {row}"
            );
            let live_row = &live
                .advance(&circuit, observed_times[row] - observed_times[row - 1])
                .unwrap()
                .rows[0];
            assert!(
                live_row
                    .iter()
                    .zip(&batch.rows[row])
                    .all(|(left, right)| (left - right).abs() < 1e-10)
            );
            expected.push(value);
        }
        let refined =
            super::transient_with_integration(&circuit, step * 0.5, duration, initial, integration)
                .unwrap();
        let fine = *refined.column("V(rc)").unwrap().last().unwrap();
        let coarse = *capacitor.last().unwrap();
        assert!(
            (fine - analytical).abs() < (coarse - analytical).abs() * 0.6,
            "Gear {order}: {coarse}, {fine}, {analytical}"
        );
    }
}

#[test]
fn gear_second_order_resolves_a_stiff_rc_mode() {
    let circuit = a_netlist(&[
        "V1 in 0 10",
        "R1 in fast 1k",
        "C1 fast 0 1n",
        "R2 in slow 1k",
        "C2 slow 0 1u",
    ]);
    let step = 100e-6;
    let table = super::transient_with_integration(
        &circuit,
        step,
        2e-3,
        TransientInitialState::Zero,
        Some(TransientIntegration {
            method: TransientIntegrationMethod::Gear,
            order: 2,
        }),
    )
    .unwrap();
    for (node, tau) in [("V(fast)", 1e3 * 1e-9), ("V(slow)", 1e3 * 1e-6)] {
        let voltage = table.column(node).unwrap();
        let r: f64 = step / tau;
        let mut earlier = 0.0;
        let mut latest = r * 10.0 / (1.0 + r);
        assert!((voltage[1] - latest).abs() < 1e-10);
        for &observed in &voltage[2..] {
            let next = 2.0f64.mul_add(latest, 10.0f64.mul_add(r, -0.5 * earlier)) / (1.5 + r);
            assert!((observed - next).abs() < 1e-10);
            earlier = latest;
            latest = next;
        }
    }
    assert!((table.column("V(fast)").unwrap().last().unwrap() - 10.0).abs() < 1e-10);
}

#[test]
fn gear_uses_actual_corner_intervals_and_recovers_after_a_short_step() {
    let circuit = a_netlist(&[
        "V1 in 0 PWL(0 0 1u 0 500u 10 750u 10)",
        "R1 in out 1k",
        "C1 out 0 1u",
    ]);
    let initial = TransientInitialState::Zero;
    let integration = Some(TransientIntegration {
        method: TransientIntegrationMethod::Gear,
        order: 2,
    });
    let table =
        super::transient_with_integration(&circuit, 200e-6, 910e-6, initial, integration).unwrap();
    let mut live = super::TransientState::with_integration(&circuit, initial, integration).unwrap();
    let times = table.column("time").unwrap();
    let measured = table.column("V(out)").unwrap();
    let internal_times: [f64; 8] = [1e-6, 200e-6, 400e-6, 500e-6, 600e-6, 750e-6, 800e-6, 910e-6];
    let tau = 1e3 * 1e-6;
    let mut previous_step = 0.0;
    let mut previous_time = 0.0;
    let mut latest = 0.0;
    let mut earlier = 0.0;
    let mut report = 1;
    for (index, instant) in internal_times.into_iter().enumerate() {
        let interval = instant - previous_time;
        let drive = 10.0 * (instant.min(500e-6) - 1e-6) / 499e-6;
        let forcing = interval / tau;
        let next = if index < 2 {
            // The tiny initial interval and the large increase immediately after it
            // both use backward Euler.
            forcing.mul_add(drive, latest) / (1.0 + forcing)
        } else {
            // Standard variable-step BDF2 with r = current step / previous step.
            let r = interval / previous_step;
            let leading = 2.0f64.mul_add(r, 1.0) / (1.0 + r);
            let weight = r * r / (1.0 + r);
            weight.mul_add(latest - earlier, forcing.mul_add(drive, leading * latest))
                / (leading + forcing)
        };
        if [1, 2, 4, 6, 7].contains(&index) {
            assert!((times[report] - instant).abs() < 1e-15);
            assert!(
                (measured[report] - next).abs() < 1e-9,
                "at {instant}: expected {next}"
            );
            let actual = live
                .advance(&circuit, times[report] - times[report - 1])
                .unwrap();
            assert!((voltage(actual, "out") - next).abs() < 1e-9);
            report += 1;
        }
        earlier = latest;
        latest = next;
        previous_time = instant;
        previous_step = interval;
    }
    assert_eq!(report, table.rows.len());
}

#[test]
fn dc_sweep_refuses_to_solve_a_partial_export() {
    let mut deck = a_netlist(&["V1 in 0 1", "R1 in 0 1k"]);
    deck.wanting.push("missing model X1".into());
    assert_eq!(
        super::dc_sweep(&deck, "V1", 0.0, 5.0, 1.0),
        Err(super::Error::Beyond("missing model X1".into()))
    );
}

#[test]
fn sampled_drives_interpolate_hidden_steps_but_dc_edits_restart() {
    let deck = a_netlist(&["R1 out 0 1", "C1 out 0 1"]);
    let drive = |amps| {
        vec![super::Part::Current {
            from: "0".into(),
            to: "out".into(),
            amps,
        }]
    };
    let mut live = super::TransientState::with_drives(
        &deck,
        TransientInitialState::Zero,
        Some(TRAPEZOIDAL),
        Some(1.0),
        drive(0.0),
    )
    .unwrap();
    // With dt = RC = 1, the first implicit step halves the injected current,
    // then trapezoidal gives (previous voltage + old and new currents) / 3.
    let first = live
        .advance_to(&deck, 2.0, drive(2.0), Some(0), || false)
        .unwrap();
    let expected = (0.5 + 1.0 + 2.0) / 3.0;
    assert!((voltage(first, "out") - expected).abs() < 1e-12);
    let next = live
        .advance_to(&deck, 3.0, drive(3.0), Some(0), || false)
        .unwrap();
    let expected = (expected + 2.0 + 3.0) / 3.0;
    assert!((voltage(next, "out") - expected).abs() < 1e-12);
    let edited = live
        .advance_to(&deck, 4.0, drive(0.0), None, || false)
        .unwrap();
    assert!((voltage(edited, "out") - expected / 2.0).abs() < 1e-12);
}

#[test]
fn trapezoidal_rc_and_rl_match_at_waveform_corners_and_report_times() {
    let circuit = a_netlist(&[
        "V1 in 0 DC 0 PWL(0 0 200u 0 300u 10 400u 0)",
        "R1 in rc 1k",
        "C1 rc 0 1u",
        "R2 in rl 1k",
        "L1 rl 0 1",
    ]);
    let initial = TransientInitialState::Zero;
    let batch =
        super::transient_with_integration(&circuit, 1e-3, 2.5e-3, initial, Some(TRAPEZOIDAL))
            .unwrap();
    let mut live =
        super::TransientState::with_integration(&circuit, initial, Some(TRAPEZOIDAL)).unwrap();
    let time = batch.column("time").unwrap();
    let capacitor = batch.column("V(rc)").unwrap();
    let inductor = batch.column("V(rl)").unwrap();
    let source = batch.column("V(in)").unwrap();
    let reports = [
        [(200e-6, 0.0), (100e-6, 10.0), (100e-6, 0.0), (600e-6, 0.0)].as_slice(),
        &[(1e-3, 0.0)],
        &[(0.5e-3, 0.0)],
    ];
    let mut expected = 0.0;
    let mut previous_drive = 0.0;
    let tau: f64 = 1e3 * 1e-6;
    for (index, intervals) in reports.iter().enumerate() {
        for &(interval, drive) in *intervals {
            let a = interval / (2.0 * tau);
            expected = (1.0 - a).mul_add(expected, a * (previous_drive + drive)) / (1.0 + a);
            previous_drive = drive;
        }
        let row = index + 1;
        assert!((capacitor[row] - expected).abs() < 1e-10);
        assert!((source[row] - inductor[row] - expected).abs() < 1e-10);
        assert_eq!(
            live.advance(&circuit, time[row] - time[index])
                .unwrap()
                .rows[0],
            batch.rows[row]
        );
    }

    let first_order = Some(TransientIntegration {
        order: 1,
        ..TRAPEZOIDAL
    });
    let backward_euler = transient(&circuit, 1e-3, 2.5e-3).unwrap();
    assert_eq!(
        super::transient_with_integration(&circuit, 1e-3, 2.5e-3, initial, first_order).unwrap(),
        backward_euler
    );
    let mut live = super::TransientState::with_integration(&circuit, initial, first_order).unwrap();
    assert_eq!(
        live.advance(&circuit, 1e-3).unwrap().rows[0],
        backward_euler.rows[1]
    );
}

#[test]
fn multistep_live_edits_preserve_storage_and_failed_edits_preserve_history() {
    let gear = TransientIntegration {
        method: TransientIntegrationMethod::Gear,
        order: 6,
    };
    for integration in [TRAPEZOIDAL, gear] {
        let mut circuit = a_netlist(&["V1 in 0 10", "R1 in out 1k", "C1 out 0 1u"]);
        let mut live = super::TransientState::with_integration(
            &circuit,
            TransientInitialState::OperatingPoint,
            Some(integration),
        )
        .unwrap();
        assert!((voltage(live.sample(), "out") - 10.0).abs() < 1e-10);
        let step = 200e-6;
        for _ in 0..8 {
            assert!((voltage(live.advance(&circuit, step).unwrap(), "out") - 10.0).abs() < 1e-10);
        }

        circuit.lines[0] = "V1 in 0 2".into();
        circuit.lines[1] = "R1 in out 2k".into();
        let r = step / (2e3 * 1e-6);
        let after_edit = f64::mul_add(r, 2.0, 10.0) / (1.0 + r);
        assert!((voltage(live.advance(&circuit, step).unwrap(), "out") - after_edit).abs() < 1e-10);

        let before_failure = live.sample().clone();
        circuit.lines[1] = "R1 in out invalid".into();
        assert!(live.advance(&circuit, step).is_err());
        assert_eq!(live.sample(), &before_failure);
        circuit.lines[1] = "R1 in out 2e3".into();
        let expected = match integration.method {
            TransientIntegrationMethod::Trapezoidal => {
                let a = r * 0.5;
                (1.0 - a).mul_add(after_edit, 4.0 * a) / (1.0 + a)
            }
            TransientIntegrationMethod::Gear => 2.0f64.mul_add(after_edit + r, -5.0) / (1.5 + r),
        };
        assert!((voltage(live.advance(&circuit, step).unwrap(), "out") - expected).abs() < 1e-10);
    }
}

#[test]
fn trapezoidal_lossless_lc_preserves_energy_after_a_current_pulse() {
    let circuit = a_netlist(&[
        "I1 0 out PWL(0 10m 100u 10m 200u 0)",
        "C1 out 0 1u",
        "V1 out probe 0",
        "L1 probe 0 10m",
    ]);
    let step = 100e-6;
    let table = super::transient_with_integration(
        &circuit,
        step,
        2e-3,
        TransientInitialState::Zero,
        Some(TRAPEZOIDAL),
    )
    .unwrap();
    let capacitor = table.column("V(out)").unwrap();
    let inductor = table.column("I(V1)").unwrap();
    let capacitance = 1e-6_f64;
    let inductance = 10e-3_f64;
    let impedance = (inductance / capacitance).sqrt();
    let angle = 2.0 * (step / (2.0 * (inductance * capacitance).sqrt())).atan();
    let scaled_current = impedance * inductor[2];
    // The squared magnitude in these scaled coordinates is proportional to energy.
    let initial_magnitude = capacitor[2].hypot(scaled_current);
    assert!(initial_magnitude > 0.1);
    for (index, (v, i)) in capacitor[2..].iter().zip(&inductor[2..]).enumerate() {
        let (sin, cos) = (f64::from(u32::try_from(index).unwrap()) * angle).sin_cos();
        let expected = scaled_current.mul_add(-sin, capacitor[2] * cos);
        assert!((v - expected).abs() < 1e-10);
        assert!((v.hypot(impedance * i) - initial_magnitude).abs() < 1e-10);
    }
}

#[test]
fn advanced_source_cards_match_their_time_domain_equations() {
    // At 1 s the modulating signal is one, with a quarter-cycle carrier
    // for AM and a full-cycle carrier for FM.
    for (shape, expected) in [
        (
            "SIN(1 4 0.5 0.5 2 0)",
            4.0_f64.mul_add((-1.0_f64).exp(), 1.0),
        ),
        (
            "EXP(1 4 0.25 0.5 0.75 0.125)",
            3.0_f64.mul_add((-2.0_f64).exp() - (-1.5_f64).exp(), 1.0),
        ),
        ("SFAM(-2 4 1.25 0.5 0.25)", 4.0),
        ("SFFM(-2 4 1 1.5707963267948966 0.25)", 2.0),
    ] {
        for (drive, scale) in [("V1 out 0", 1.0), ("I1 0 out", 1000.0)] {
            let line = format!("{drive} DC 7 {shape}");
            let circuit = a_netlist(&[&line, "R1 out 0 1k"]);
            let table = transient(&circuit, 0.125, 1.0).unwrap();
            let at_one = table.column("V(out)").unwrap()[8];
            assert!(
                (at_one / scale - expected).abs() < 1e-10,
                "{line} got {at_one}"
            );
            assert!(
                (voltage(&operating_point(&circuit).unwrap(), "out") / scale - 7.0).abs() < 1e-12
            );
            let preview = crate::generator_preview::draft_source("A", shape, "1").unwrap();
            let [time, value] = *preview.points.last().unwrap();
            assert!((time - 1.0).abs() < 1e-12 && (value - expected).abs() < 1e-10);
        }
    }
}

#[test]
fn draft_current_preview_without_transient_keeps_dc_bias() -> Result<(), String> {
    let curve = crate::generator_preview::draft_source("A", "DC -2m AC 1", "5u")?;
    assert_eq!(curve.unit, "A");
    assert_eq!(curve.points.len(), 2);
    for ([time, value], end) in curve.points.iter().zip([0.0, 5e-6]) {
        assert!((time - end).abs() < 1e-18 && (value + 0.002).abs() < 1e-15);
    }
    Ok(())
}

#[test]
fn advanced_source_parameters_and_preview_complexity_are_bounded() {
    for invalid in [
        "EXP(0 1 0 0 1 2)",
        "EXP(0 1 2 1 1 1)",
        "SFFM(0 1 1 -1 1)",
        "SFAM(0 1 1 1 0)",
        "SIN(0 1 1 -1)",
        "PULSE(0 1 0 0 0 1n 2n)",
        "SFFM(0 1 1G 1 1)",
    ] {
        assert!(
            crate::generator_preview::draft_source("V", invalid, "1").is_err(),
            "{invalid}"
        );
    }
}

#[test]
fn spice_pulse_supports_ramps_signed_currents_and_independent_bias() {
    let deck = a_netlist(&[
        "I1 0 out DC 4m pUlSe (-1m, 3m, 1, 2, 1, 2, 8) AC 2m",
        "R1 out 0 1k",
    ]);
    assert!((voltage(&operating_point(&deck).unwrap(), "out") - 4.0).abs() < 1e-10);
    let response =
        crate::ac_solver::ac_sweep(&deck, crate::spice_netlist::Sweep::Linear, 1, 100.0, 100.0)
            .unwrap();
    assert!((voltage(&response, "out") - 2.0).abs() < 1e-10);
    let trace = transient(&deck, 0.5, 11.0).unwrap();
    for (row, value) in trace.rows.iter().zip(trace.column("V(out)").unwrap()) {
        let t = (row[0] - 1.0).rem_euclid(8.0);
        let expected = 4.0f64.mul_add((t / 2.0).min(1.0).min((5.0 - t).max(0.0)), -1.0);
        assert!((value - expected).abs() < 1e-10, "{row:?} vs {expected}");
    }
}

#[test]
fn spice_pulse_preserves_step_limits_and_charges_between_output_samples() {
    let deck = a_netlist(&["V1 in 0 PULSE(0 1 1 0 0 1)", "R1 in out 1k", "C1 out 0 1m"]);
    let trace = transient(&deck, 3.0, 3.0).unwrap();
    // Euler charges for one time constant, then discharges for one.
    assert!((trace.column("V(out)").unwrap()[1] - 0.25).abs() < 1e-10);
    let source = crate::independent_source::read("V1 in 0 PULSE(2 -1 1 0 0 1 3)").unwrap();
    assert!(source.magnitude.abs() < f64::EPSILON);
    let drive = source.waveform.unwrap();
    for (time, before, after, next) in [
        (1.0, 2.0, -1.0, 2.0),
        (2.0, -1.0, 2.0, 4.0),
        (4.0, 2.0, -1.0, 5.0),
    ] {
        assert!((drive.approaching(time) - before).abs() < f64::EPSILON);
        assert!((drive.at(time) - after).abs() < f64::EPSILON);
        assert_eq!(drive.next_breakpoint(time), Some(next));
        assert_eq!(drive.next_jump(time), Some(next));
    }
}

#[test]
fn spice_pulse_rejects_missing_extra_and_unrepresentable_times() {
    for values in [
        "1 2 3 4 5",
        "0 1 0 0 0 1 2 3",
        "0 1 0 -1 0 1",
        "0 1 0 1 1 1 2",
        "0 1 0 0 0 1 0",
        "0 1 0 0 0 1,",
        "0 1 0,,0 0 1",
        "0 1 1e20 1 1 1",
    ] {
        let card = format!("Vtest a 0 PULSE({values})");
        assert!(crate::independent_source::read(&card).is_err(), "{card}");
    }
}

#[test]
fn narrow_native_pulse_integrates_at_the_falling_edge_between_samples() {
    let circuit = a_netlist(&[
        "V1 in 0 DC 0 AC 0 TIARA_PULSE(50u 0 1)",
        "R1 in out 1k",
        "C1 out 0 1u",
    ]);
    let width = 50e-6;
    let tau = 1000.0 * 1e-6;
    let ratio = width / tau;
    let charged = ratio / (1.0 + ratio);
    let edge = transient(&circuit, width, width).unwrap();
    assert!(edge.column("V(in)").unwrap()[1].abs() < 1e-12);
    assert!((edge.column("V(out)").unwrap()[1] - charged).abs() < 1e-12);

    let table = transient(&circuit, 2.0 * width, 2.0 * width).unwrap();
    assert!((table.column("V(out)").unwrap()[1] - charged / (1.0 + ratio)).abs() < 1e-12);
}

#[test]
fn native_current_pulse_keeps_the_dc_bias_and_has_no_ac_phasor() {
    use crate::spice_netlist::Sweep;
    let circuit = a_netlist(&["I1 0 out DC 1m AC 0 TIARA_PULSE(2m 1m 3m)", "R1 out 0 1k"]);
    let bias = operating_point(&circuit).unwrap();
    let dc_level = 1e-3 * 1000.0;
    assert!((voltage(&bias, "out") - dc_level).abs() < 1e-12);
    let small_signal =
        crate::ac_solver::ac_sweep(&circuit, Sweep::Linear, 1, 1000.0, 1000.0).unwrap();
    assert!(voltage(&small_signal, "out").abs() < 1e-12);
    let table = super::transient_with_initial_state(
        &circuit,
        1e-3,
        3e-3,
        TransientInitialState::OperatingPoint,
    )
    .unwrap();
    assert_eq!(table.rows.len(), 4);
    for (sample, amps) in table
        .column("V(out)")
        .unwrap()
        .into_iter()
        .zip([1e-3, 3e-3, 1e-3, 1e-3])
    {
        let expected = amps * 1000.0;
        assert!((sample - expected).abs() < 1e-12);
    }

    let zero = crate::independent_source::read("I1 0 out TIARA_PULSE(0 1m 3m)")
        .unwrap()
        .waveform
        .unwrap();
    assert!((zero.at(0.0) - 1e-3).abs() < 1e-15);
    assert!(zero.next_jump(-1e-3).is_none());
}

#[test]
fn general_waveform_uses_all_six_intervals_and_repeats_after_the_shift() {
    let circuit = a_netlist(&[
        "I1 0 out DC 2m AC 0 TIARA_TRAPEZOID(3m 2m 6m 1m 2m 4m 2m 4m 2m 2m)",
        "R1 out 0 1k",
    ]);
    assert!((voltage(&operating_point(&circuit).unwrap(), "out") - 2.0).abs() < 1e-12);
    let small_signal = crate::ac_solver::ac_sweep(
        &circuit,
        crate::spice_netlist::Sweep::Linear,
        1,
        1000.0,
        1000.0,
    )
    .unwrap();
    assert!(voltage(&small_signal, "out").abs() < 1e-12);
    let table = transient(&circuit, 1e-3, 36e-3).unwrap();
    let reported = table.column("V(out)").unwrap();
    // Sample one midpoint in each interval. The equal 16 ms period is
    // measured after the initial 3 ms shift.
    for (millisecond, expected) in [
        (2, 2.0),
        (4, 4.0),
        (7, 6.0),
        (10, 4.0),
        (13, 1.5),
        (16, 1.0),
        (18, 1.5),
    ] {
        assert!((reported[millisecond] - expected).abs() < 1e-10);
        if millisecond > 2 {
            assert!((reported[millisecond + 16] - expected).abs() < 1e-10);
        }
    }
}

#[test]
fn general_waveform_abrupt_edges_preserve_rc_storage_between_reports() {
    let source = "V1 in 0 DC 0 AC 0 TIARA_TRAPEZOID(20u 0 1 -2 0 30u 0 0 20u 0)";
    let wave = crate::independent_source::read(source)
        .unwrap()
        .waveform
        .unwrap();
    let rise = wave.next_jump(0.0).unwrap();
    let fall = wave.next_jump(rise).unwrap();
    let seam = wave.next_jump(fall).unwrap();
    for (time, expected) in [(rise, 20e-6), (fall, 50e-6), (seam, 70e-6)] {
        assert!((time - expected).abs() < 1e-15, "{time}");
    }
    assert!((wave.approaching(seam) - (-2.0)).abs() < 1e-12);
    assert!((wave.at(seam) - 1.0).abs() < 1e-12);

    let circuit = a_netlist(&[source, "R1 in out 1k", "C1 out 0 1u"]);
    let result = transient(&circuit, seam, seam).unwrap();
    let tau = 1000.0_f64 * 1e-6;
    let charged = 1.0 / (1.0 + tau / 30e-6);
    let remaining = charged.mul_add(tau, -2.0 * 20e-6) / (tau + 20e-6);
    assert!((result.column("V(in)").unwrap()[1] - 1.0).abs() < 1e-12);
    assert!((result.column("V(out)").unwrap()[1] - remaining).abs() < 1e-12);
}

#[test]
fn invalid_or_unsupported_source_waveforms_name_the_source_without_advancing() {
    let baseline = a_netlist(&["Vstep out 0 1", "R1 out 0 1k"]);
    let mut continuous =
        super::TransientState::new(&baseline, crate::spice_netlist::TransientInitialState::Zero)
            .unwrap();
    let previous = continuous.sample().clone();
    for (source, reason) in [
        ("Vstep out 0 PWL(0 0 1m)", "PWL time/value pairs"),
        ("Vstep out 0 PWL(0 1 0 2)", "PWL time/value pairs"),
        ("Vstep out 0 PWL(-1m 1 0 2)", "PWL time/value pairs"),
        ("Vstep out 0 PWL(0 1 2m 3) R=1m", "PWL source options"),
        ("Vstep out 0 PWL(1m 1 2m 3) R=0", "PWL time/value pairs"),
        ("Vstep out 0 PWL(0 1 0 2) R=0", "PWL time/value pairs"),
        ("Vstep out 0 PWL(0 1 2m 3 1m 0) R=0", "PWL time/value pairs"),
        ("Vstep out 0 TIARA_PULSE(-1m 1 3)", "pulse width"),
        (
            "Vstep out 0 TIARA_TRAPEZOID(0 1 2 3 1m 1m -1m 1m 1m 1m)",
            "time interval #3",
        ),
        ("Vstep out 0 SIN(0 1 -1k)", "SIN frequency"),
        ("Vstep out 0 SIN(0 1 1k -1m)", "SIN delay"),
        ("Vstep out 0 SIN(0 1 1k 0 -1)", "SIN damping"),
    ] {
        let circuit = a_netlist(&[source, "R1 out 0 1k"]);
        let error = continuous.advance(&circuit, 1e-3).unwrap_err().to_string();
        assert!(error.contains("Vstep") && error.contains(reason), "{error}");
        assert_eq!(continuous.sample(), &previous);
    }
}

#[test]
fn repeating_pwl_square_wave_honors_ramps_and_keeps_dc_and_ac_separate() {
    let circuit = a_netlist(&[
        "I1 0 out DC 3m AC 0 PWL(0 3m 0.125 5m 0.375 5m 0.625 1m 0.875 1m 1 3m) R=0",
        "R1 out 0 1k",
    ]);
    assert!((voltage(&operating_point(&circuit).unwrap(), "out") - 3.0).abs() < 1e-12);
    let ac = crate::ac_solver::ac_sweep(&circuit, crate::spice_netlist::Sweep::Linear, 1, 1.0, 1.0)
        .unwrap();
    assert!(ac.column("V(out)").unwrap()[0].abs() < 1e-12);
    let transient = transient(&circuit, 1.0 / 16.0, 2.0).unwrap();
    let expected = [
        3.0, 4.0, 5.0, 5.0, 5.0, 5.0, 5.0, 4.0, 3.0, 2.0, 1.0, 1.0, 1.0, 1.0, 1.0, 2.0,
    ];
    for (index, measured) in transient.column("V(out)").unwrap().into_iter().enumerate() {
        assert!(
            (measured - expected[index % expected.len()]).abs() < 1e-12,
            "sample {index}"
        );
    }
}

#[test]
fn repeating_pwl_square_wave_uses_both_limits_at_ideal_edges() {
    let source = "V1 in 0 DC 3 AC 0 PWL(0 5 0.5 5 0.5 1 1 1 1 5) R=0";
    let waveform = crate::independent_source::read(source)
        .unwrap()
        .waveform
        .unwrap();
    let circuit = a_netlist(&[source, "R1 in out 1", "C1 out 0 1"]);
    let result = transient(&circuit, 0.5, 1.5).unwrap();
    // At each report instant the new source level is visible while the
    // capacitor advanced across the interval against the preceding level.
    for (index, (time, before, after)) in [(0.5, 5.0, 1.0), (1.0, 1.0, 5.0), (1.5, 5.0, 1.0)]
        .into_iter()
        .enumerate()
    {
        assert_eq!(waveform.next_jump(time - 0.25), Some(time));
        assert!((waveform.approaching(time) - before).abs() < 1e-12);
        assert!((waveform.at(time) - after).abs() < 1e-12);
        assert!((result.column("V(in)").unwrap()[index + 1] - after).abs() < 1e-12);
    }
    let measured = result.column("V(out)").unwrap();
    let mut previous = 0.0;
    for (reported, preceding_drive) in measured.into_iter().skip(1).zip([5.0, 1.0, 5.0]) {
        let expected = 2.0_f64.mul_add(previous, preceding_drive) / 3.0;
        assert!((reported - expected).abs() < 1e-12);
        previous = expected;
    }
}

#[test]
fn shifted_pwl_repeat_preserves_the_prefix_and_both_limits_at_each_seam() {
    let source = "V1 in 0 DC 1 AC 0 TIARA_PWL(0 1 1 2 2 2 2 4 3 6 4 5) R=2";
    let waveform = crate::independent_source::read(source)
        .unwrap()
        .waveform
        .unwrap();
    let circuit = a_netlist(&[source, "R1 in 0 1k"]);
    let result = transient(&circuit, 0.5, 5.0).unwrap();
    for (measured, expected) in result
        .column("V(in)")
        .unwrap()
        .into_iter()
        .zip([1.0, 1.5, 2.0, 2.0, 4.0, 5.0, 6.0, 5.5, 4.0, 5.0, 6.0])
    {
        assert!((measured - expected).abs() < 1e-12);
    }
    for (time, before, after) in [(2.0, 2.0, 4.0), (4.0, 5.0, 4.0)] {
        assert_eq!(waveform.next_jump(time - 0.25), Some(time));
        assert!((waveform.approaching(time) - before).abs() < 1e-12);
        assert!((waveform.at(time) - after).abs() < 1e-12);
    }
}

#[test]
fn finite_pwl_uses_both_limits_and_holds_its_last_value() {
    let source = "I1 0 out TIARA_PWL(0 1m 1 1m 1 3m 2 2m)";
    let waveform = crate::independent_source::read(source)
        .unwrap()
        .waveform
        .unwrap();
    let circuit = a_netlist(&[source, "R1 out 0 1k"]);
    let result = transient(&circuit, 0.5, 3.0).unwrap();
    for (measured, expected) in result
        .column("V(out)")
        .unwrap()
        .into_iter()
        .zip([1.0, 1.0, 3.0, 2.5, 2.0, 2.0, 2.0])
    {
        assert!((measured - expected).abs() < 1e-12);
    }
    assert_eq!(waveform.next_jump(0.0), Some(1.0));
    assert!((waveform.approaching(1.0) - 0.001).abs() < 1e-12);
    assert!((waveform.at(1.0) - 0.003).abs() < 1e-12);
}

#[test]
fn delayed_sine_uses_phase_before_start_and_damps_afterward() {
    let circuit = a_netlist(&["I1 0 out DC 2m SIN(2m 1m 1k 1m 1k 90)", "R1 out 0 1k"]);
    assert!((voltage(&operating_point(&circuit).unwrap(), "out") - 2.0).abs() < 1e-12);
    let result = transient(&circuit, 0.25e-3, 2e-3).unwrap();
    let (times, volts) = (
        result.column("time").unwrap(),
        result.column("V(out)").unwrap(),
    );
    for (time, measured) in times.into_iter().zip(volts) {
        let elapsed = (time - 1e-3).max(0.0);
        let attenuation = (-1e3 * elapsed).exp();
        let expected = attenuation.mul_add((std::f64::consts::TAU * 1e3 * elapsed).cos(), 2.0);
        assert!(
            (expected - measured).abs() < 1e-12,
            "{time}: {measured} vs {expected}"
        );
    }
}

#[test]
fn native_cosine_ac_uses_the_saved_phase_and_rms_peak_conversion() {
    use tiara_circuit::spice_netlist::{
        Analysis, Sweep, native_ac, native_operating_point, node_at,
    };
    let document = dc_fixture("analog/rc.tsc");
    let mut sheet = tiara_circuit::schematic_document::Sheet::holding(document);
    let generator = sheet
        .document()
        .parts()
        .iter()
        .find(|part| part.label == "VG1")
        .unwrap()
        .id;
    sheet.set_value(generator, "2");
    let document = sheet.document();
    let source_node = node_at(
        document,
        tiara_circuit::schematic_document::Point::new(26, 20),
    )
    .unwrap();
    let output_node = node_at(
        document,
        tiara_circuit::schematic_document::Point::new(31, 20),
    )
    .unwrap();
    let passive_value = |label| {
        document
            .parts()
            .iter()
            .find(|part| part.label == label)
            .unwrap()
            .value
            .parse::<f64>()
            .unwrap()
    };
    let omega_rc = std::f64::consts::TAU * 50.0 * passive_value("R1") * passive_value("C1");
    let dc = native_operating_point(document, "Cosine bias").unwrap();
    assert!((voltage(&operating_point(&dc).unwrap(), &output_node) - 2.0).abs() < 1e-9);
    let request = Analysis::Ac {
        sweep: Sweep::Linear,
        points: 1,
        from: "50".into(),
        to: "50".into(),
    };
    let deck = native_ac(document, "Native cosine AC", request).unwrap();
    let result = crate::ac_solver::ac_sweep(&deck, Sweep::Linear, 1, 50.0, 50.0).unwrap();
    let source_rms = result.column(&format!("V({source_node})")).unwrap()[0];
    let source_phase = result.column(&format!("P({source_node})")).unwrap()[0];
    let output_rms = result.column(&format!("V({output_node})")).unwrap()[0];
    let output_phase = result.column(&format!("P({output_node})")).unwrap()[0];
    let rms = 2.0_f64.sqrt().recip();
    assert!((source_rms - rms).abs() < 1e-12);
    assert!(source_phase.abs() < 1e-12);
    assert!((output_rms - rms / 1.0_f64.hypot(omega_rc)).abs() < 1e-8);
    assert!((output_phase + omega_rc.atan().to_degrees()).abs() < 1e-7);
}

#[test]
fn native_sinusoid_ac_uses_cosine_phase_and_rms_without_altering_bias() {
    use tiara_circuit::spice_netlist::{Analysis, Sweep, native_ac, native_operating_point};

    let document = dc_fixture("analog/filter.tsc");
    let mut sheet = tiara_circuit::schematic_document::Sheet::holding(document);
    let source = sheet
        .document()
        .parts()
        .iter()
        .find(|part| part.label == "Vin")
        .unwrap()
        .id;
    sheet.set_value(source, "2");
    let dc = native_operating_point(sheet.document(), "RC bias").unwrap();
    let request = Analysis::Ac {
        sweep: Sweep::Linear,
        points: 1,
        from: "200".into(),
        to: "200".into(),
    };
    let deck = native_ac(sheet.document(), "RC sine", request).unwrap();
    let source = deck
        .lines
        .iter()
        .find(|line| line.starts_with("Vin "))
        .unwrap();
    let source_node = source.split_whitespace().nth(1).unwrap();
    assert!((voltage(&operating_point(&dc).unwrap(), source_node) - 2.0).abs() < 1e-10);
    let result = crate::ac_solver::ac_sweep(&deck, Sweep::Linear, 1, 200.0, 200.0).unwrap();
    let rms = result.column(&format!("V({source_node})")).unwrap()[0];
    let phase = result.column(&format!("P({source_node})")).unwrap()[0];
    let source_rms = 2.0_f64.sqrt().recip();
    assert!((rms - source_rms).abs() < 1e-12);
    assert!((phase.abs() - 180.0).abs() < 1e-10);
    let output = tiara_circuit::spice_netlist::voltage_outputs(sheet.document()).unwrap();
    let node = &output
        .iter()
        .find(|output| output.name == "Vout")
        .unwrap()
        .node;
    let output_rms = result.column(&format!("V({node})")).unwrap()[0];
    let output_phase = result.column(&format!("P({node})")).unwrap()[0];
    // Vout/Vin = 1/(1 + j*2*pi*f*R*C) for the 159.23 ohm, 1 uF section.
    let omega_rc = std::f64::consts::TAU * 200.0 * 159.23 * 1e-6;
    assert!((output_rms - source_rms / 1.0_f64.hypot(omega_rc)).abs() < 1e-9);
    assert!((output_phase - (180.0 - omega_rc.atan().to_degrees())).abs() < 1e-7);
}

#[test]
fn resistors_in_parallel_halve_the_resistance() {
    // 1 mA into two 1k in parallel is 0.5 V.
    let table = operating_point(&a_netlist(&["I1 0 1 1m", "R1 1 0 1k", "R2 1 0 1k"])).unwrap();
    assert!((voltage(&table, "1") - 0.5).abs() < 1e-9);
}

#[test]
fn a_ladder_of_three_divides_in_thirds() {
    let table = operating_point(&a_netlist(&[
        "V1 1 0 9",
        "R1 1 2 1k",
        "R2 2 3 1k",
        "R3 3 0 1k",
    ]))
    .unwrap();
    assert!((voltage(&table, "2") - 6.0).abs() < 1e-9);
    assert!((voltage(&table, "3") - 3.0).abs() < 1e-9);
}

#[test]
fn suffixes_are_read_the_way_spice_reads_them() {
    // 1meg and 1k differ by a thousand, so the middle sits high.
    let table = operating_point(&a_netlist(&["V1 1 0 10", "R1 1 2 1k", "R2 2 0 1meg"])).unwrap();
    assert!(voltage(&table, "2") > 9.98, "{}", voltage(&table, "2"));
}

#[test]
fn an_rc_charges_the_way_the_exponential_says() {
    // 10 V through 1k into 1u: the time constant is 1 ms, so after one
    // of them the capacitor stands at 10 * (1 - 1/e) = 6.3212 V.
    let table = transient(
        &a_netlist(&["V1 1 0 10", "R1 1 2 1k", "C1 2 0 1u"]),
        1e-6,
        1e-3,
    )
    .unwrap();

    let time = table.column("time").unwrap();
    let across = table.column("V(2)").unwrap();
    assert!((time[0] - 0.0).abs() < 1e-12);
    // It starts empty ...
    assert!(across[0].abs() < 1e-9, "{}", across[0]);
    // ... and ends where the exponential says, to within what a
    // thousand backward-Euler steps can manage.
    let wanted = 10.0 * (1.0 - (-1.0_f64).exp());
    let ended = *across.last().unwrap();
    assert!((ended - wanted).abs() < 0.01, "{ended} against {wanted}");
}

#[test]
fn a_smaller_step_comes_closer_to_the_exponential() {
    // Backward Euler lags, and the lag falls with the step. That is the
    // property worth holding: it says the integration is right rather
    // than that one number happens to match.
    let wanted = 10.0 * (1.0 - (-1.0_f64).exp());
    let ended = |step: f64| {
        let table = transient(
            &a_netlist(&["V1 1 0 10", "R1 1 2 1k", "C1 2 0 1u"]),
            step,
            1e-3,
        )
        .unwrap();
        *table.column("V(2)").unwrap().last().unwrap()
    };

    let coarse = (ended(1e-4) - wanted).abs();
    let fine = (ended(1e-6) - wanted).abs();
    assert!(fine < coarse, "{fine} should be under {coarse}");
}

#[test]
fn an_rc_settles_at_the_voltage_it_is_driven_to() {
    // Left long enough, the capacitor is simply at the source.
    let table = transient(
        &a_netlist(&["V1 1 0 5", "R1 1 2 1k", "C1 2 0 1u"]),
        1e-5,
        2e-2,
    )
    .unwrap();
    let ended = *table.column("V(2)").unwrap().last().unwrap();
    assert!((ended - 5.0).abs() < 1e-6, "{ended}");
}

#[test]
fn an_inductor_comes_up_to_the_current_the_resistor_allows() {
    // 10 V through 1k with 1 H across it: the current ends at 10 mA,
    // and the node between them ends at the source.
    let table = transient(
        &a_netlist(&["V1 1 0 10", "R1 1 2 1k", "L1 2 0 1"]),
        1e-5,
        2e-2,
    )
    .unwrap();
    let ended = *table.column("V(2)").unwrap().last().unwrap();
    // The inductor becomes a short, so the middle node falls to zero.
    assert!(ended.abs() < 0.2, "{ended}");
}

#[test]
fn a_run_over_time_writes_a_row_for_every_step() {
    let table = transient(&a_netlist(&["V1 1 0 1", "R1 1 0 1k"]), 1e-4, 1e-3).unwrap();
    // Eleven, counting both ends.
    assert_eq!(table.rows.len(), 11);
    assert_eq!(table.columns[0], "time");
    let time = table.column("time").unwrap();
    assert!((time[10] - 1e-3).abs() < 1e-12, "{}", time[10]);
}

#[test]
fn transient_rows_keep_the_same_columns_when_storage_precedes_the_source() {
    let circuit = a_netlist(&["C1 2 0 1u", "R1 1 2 1k", "V1 1 0 10"]);
    let table = transient(&circuit, 1e-5, 1e-3).unwrap();
    assert!(
        table
            .rows
            .iter()
            .all(|row| row.len() == table.columns.len())
    );
    assert_eq!(
        table
            .columns
            .iter()
            .filter(|name| name.starts_with("I("))
            .count(),
        1
    );
    let current = table.column("I(V1)").unwrap();
    assert!((current[0] + 10.0 / 1000.0).abs() < 1e-9);
}

#[test]
fn transient_ends_at_the_requested_time_when_the_step_does_not_divide_it() {
    let table = transient(&a_netlist(&["V1 1 0 1", "R1 1 0 1k"]), 0.3, 1.0).unwrap();
    assert!((table.column("time").unwrap().last().unwrap() - 1.0).abs() < 1e-12);
    assert_eq!(table.rows.len(), 5);
}

#[test]
fn a_window_that_makes_no_sense_is_refused() {
    let circuit = a_netlist(&["V1 1 0 1", "R1 1 0 1k"]);
    assert_eq!(transient(&circuit, 0.0, 1e-3), Err(Error::DoesNotSettle));
    assert_eq!(transient(&circuit, -1e-6, 1e-3), Err(Error::DoesNotSettle));
    assert_eq!(transient(&circuit, 1e-3, 1e-6), Err(Error::DoesNotSettle));
}

#[test]
fn a_capacitor_in_a_steady_circuit_is_simply_charged() {
    // With nothing changing no current flows through a capacitor, so
    // there is no drop across the resistor and it sits at the source.
    // That is what an operating point means, and it is why a run over
    // time is a different question from a steady one.
    let table = operating_point(&a_netlist(&["V1 1 0 10", "R1 1 2 1k", "C1 2 0 1u"])).unwrap();
    assert!((table.column("V(2)").unwrap()[0] - 10.0).abs() < 1e-6);
}

#[test]
fn a_divider_swept_gives_half_of_whatever_it_is_driven_with() {
    let table = dc_sweep(
        &a_netlist(&["V1 1 0 0", "R1 1 2 1k", "R2 2 0 1k"]),
        "V1",
        0.0,
        10.0,
        1.0,
    )
    .unwrap();

    assert_eq!(table.columns[0], "V1");
    assert_eq!(table.rows.len(), 11);

    let driven = table.column("V1").unwrap();
    let middle = table.column("V(2)").unwrap();
    for (input, output) in driven.iter().zip(middle.iter()) {
        assert!(
            (output - input / 2.0).abs() < 1e-9,
            "{output} should be half of {input}"
        );
    }
}

#[test]
fn a_sweep_ends_on_its_last_value() {
    let table = dc_sweep(&a_netlist(&["V1 1 0 0", "R1 1 0 1k"]), "V1", 0.0, 5.0, 0.5).unwrap();
    let driven = table.column("V1").unwrap();
    assert!((driven.last().unwrap() - 5.0).abs() < 1e-12);
}

#[test]
fn duplicate_raw_dc_sweep_targets_are_refused_instead_of_changing_the_first_card() {
    for (name, first, second) in [
        ("V1", "V1 a 0 1", "v1 b 0 2"),
        ("I1", "I1 0 a 1m", "i1 0 b 2m"),
        ("R1", "R1 a 0 1k", "r1 b 0 2k"),
    ] {
        let deck = a_netlist(&[first, second, "RA a 0 1k", "RB b 0 1k"]);
        let error = dc_sweep(&deck, name, 1., 2., 1.).unwrap_err();
        assert!(matches!(error, Error::DeviceConstraint { device, detail }
            if device == name && detail.contains("ambiguous DC sweep target")));
    }
}

#[test]
fn a_sweep_of_a_source_the_circuit_has_not_got_is_refused_by_name() {
    let found = dc_sweep(&a_netlist(&["V1 1 0 1", "R1 1 0 1k"]), "V9", 0.0, 1.0, 0.1);
    assert_eq!(found, Err(Error::Beyond("V9".to_owned())));
}

#[test]
fn sweeping_the_temperature_is_a_question_for_a_real_engine() {
    // The built-in solver has no temperature in it, so it says so
    // rather than sweeping something and changing nothing.
    let found = dc_sweep(
        &a_netlist(&["V1 1 0 1", "R1 1 0 1k"]),
        "TEMP",
        0.0,
        100.0,
        10.0,
    );
    assert_eq!(found, Err(Error::Beyond("TEMP".to_owned())));
    assert_eq!(crate::temperature::SWEPT, "TEMP");
}

#[test]
fn a_range_that_makes_no_sense_is_refused() {
    let circuit = a_netlist(&["V1 1 0 1", "R1 1 0 1k"]);
    assert_eq!(
        dc_sweep(&circuit, "V1", 0.0, 1.0, 0.0),
        Err(Error::DoesNotSettle)
    );
    assert_eq!(
        dc_sweep(&circuit, "V1", 5.0, 1.0, 0.1),
        Err(Error::DoesNotSettle)
    );
}

#[test]
fn sweeping_a_current_source_works_the_same_way() {
    // 0 to 1 mA through 1k is 0 to 1 V.
    let table = dc_sweep(
        &a_netlist(&["I1 0 1 0", "R1 1 0 1k"]),
        "I1",
        0.0,
        1e-3,
        1e-4,
    )
    .unwrap();
    let across = table.column("V(1)").unwrap();
    assert!((across.last().unwrap() - 1.0).abs() < 1e-9);
}

#[test]
fn a_diode_and_a_resistor_settle_where_the_diode_equation_says() {
    // The strongest check there is: take the answer, put it back into
    // the diode's own equation, and see that the current it implies is
    // the current the resistor is passing. Nothing is assumed about
    // what the number should be.
    let table = operating_point(&a_netlist(&["V1 1 0 5", "R1 1 2 1k", "D1 2 0 D1N4148"])).unwrap();
    let across = table.column("V(2)").unwrap()[0];

    let through_the_resistor = (5.0 - across) / 1000.0;
    let through_the_diode = super::diode::current(across);
    assert!(
        (through_the_resistor - through_the_diode).abs() < 1e-12,
        "{through_the_resistor} against {through_the_diode} at {across} V"
    );
}

#[test]
fn a_silicon_diode_drops_about_what_one_does() {
    // Around 0.7 V at a milliamp is what everybody expects of one, and
    // it falls out of the default model rather than being put there.
    let table = operating_point(&a_netlist(&["V1 1 0 5", "R1 1 2 4.3k", "D1 2 0 D"])).unwrap();
    let across = table.column("V(2)").unwrap()[0];
    assert!((0.6..0.8).contains(&across), "{across}");
}

#[test]
fn a_diode_the_wrong_way_round_passes_almost_nothing() {
    let table = operating_point(&a_netlist(&["V1 1 0 5", "R1 1 2 1k", "D1 0 2 D"])).unwrap();
    let across = table.column("V(2)").unwrap()[0];
    // Nearly all of the source stands across the diode, so the
    // resistor drops almost none of it.
    assert!(across > 4.99, "{across}");
}

#[test]
fn two_diodes_in_series_drop_about_twice_as_much() {
    let one = operating_point(&a_netlist(&["V1 1 0 5", "R1 1 2 4.3k", "D1 2 0 D"])).unwrap();
    let two = operating_point(&a_netlist(&[
        "V1 1 0 5",
        "R1 1 2 4.3k",
        "D1 2 3 D",
        "D2 3 0 D",
    ]))
    .unwrap();

    let single = one.column("V(2)").unwrap()[0];
    let double = two.column("V(2)").unwrap()[0];
    assert!(double > single * 1.8, "{double} against {single}");
    assert!(double < single * 2.2, "{double} against {single}");
}

#[test]
fn a_diode_driven_hard_still_settles() {
    // The exponential is carried on as a straight line past 0.8 V so
    // that a step of the search cannot overflow and lose the answer.
    let table = operating_point(&a_netlist(&["V1 1 0 100", "R1 1 2 1", "D1 2 0 D"])).unwrap();
    let across = table.column("V(2)").unwrap()[0];
    assert!(across.is_finite() && across > 0.0, "{across}");
}

#[test]
fn a_frequency_sweep_names_an_unresolved_diode_rather_than_guessing_at_it() {
    let found = crate::ac_solver::ac_sweep(
        &a_netlist(&["V1 1 0 AC 1", "R1 1 2 1k", "D1 2 0 UNKNOWN"]),
        crate::spice_netlist::Sweep::Decade,
        10,
        1.0,
        1000.0,
    );
    assert!(
        matches!(found, Err(Error::Beyond(why)) if why.contains("D1") && why.contains("UNKNOWN"))
    );
}

#[test]
fn a_transistor_in_forward_active_gives_the_gain_it_is_told_to() {
    // The whole of what a transistor is for: the collector carries the
    // base current multiplied by the forward gain. Nothing here is a
    // remembered number - it is checked against FORWARD_GAIN itself.
    let table = operating_point(&a_netlist(&[
        "V1 1 0 10",
        "V2 4 0 5",
        "R1 4 2 100k",
        "R2 1 3 1k",
        "Q1 3 2 0 BC547",
    ]))
    .unwrap();

    let base = table.column("V(2)").unwrap()[0];
    let collector = table.column("V(3)").unwrap()[0];
    let base_current = (5.0 - base) / 100e3;
    let collector_current = (10.0 - collector) / 1e3;

    let gain = collector_current / base_current;
    assert!(
        (gain - super::transistor::FORWARD_GAIN).abs() < super::transistor::FORWARD_GAIN * 0.05,
        "gain came out {gain}"
    );
}

#[test]
fn a_transistor_with_no_base_current_passes_almost_nothing() {
    let table = operating_point(&a_netlist(&[
        "V1 1 0 10",
        "R2 1 3 1k",
        "R3 2 0 100k",
        "Q1 3 2 0 BC547",
    ]))
    .unwrap();
    let collector = table.column("V(3)").unwrap()[0];
    // Nothing drives the base, so the collector sits at the supply.
    assert!(collector > 9.99, "{collector}");
}

#[test]
fn a_transistor_driven_hard_saturates_rather_than_running_away() {
    // A milliamp into the base of a gain of a hundred would want a
    // hundred milliamps, which the 1k cannot pass; the collector falls
    // towards the emitter and stops there.
    let table = operating_point(&a_netlist(&[
        "V1 1 0 10",
        "V2 4 0 5",
        "R1 4 2 1k",
        "R2 1 3 1k",
        "Q1 3 2 0 BC547",
    ]))
    .unwrap();
    let collector = table.column("V(3)").unwrap()[0];
    assert!(collector.is_finite() && collector >= 0.0, "{collector}");
    assert!(collector < 1.0, "{collector} should be near the emitter");
}

#[test]
fn a_pnp_is_an_npn_with_the_signs_turned_round() {
    let table = operating_point(&a_netlist(&[
        "V1 1 0 -10",
        "V2 4 0 -5",
        "R1 4 2 100k",
        "R2 1 3 1k",
        "Q1 3 2 0 BC557PNP",
    ]))
    .unwrap();

    let base = table.column("V(2)").unwrap()[0];
    let collector = table.column("V(3)").unwrap()[0];
    let base_current = (-5.0 - base) / 100e3;
    let collector_current = (-10.0 - collector) / 1e3;

    let gain = collector_current / base_current;
    assert!(
        (gain - super::transistor::FORWARD_GAIN).abs() < super::transistor::FORWARD_GAIN * 0.05,
        "gain came out {gain}"
    );
}

#[test]
fn a_controlled_source_carries_what_it_is_told_to() {
    // SPICE's G element on its own: a millisiemens across 1 V is a
    // milliamp, and a milliamp through 1k is a volt.
    let table = operating_point(&a_netlist(&[
        "V1 1 0 1",
        "R1 1 0 1k",
        "G1 0 2 1 0 1m",
        "R2 2 0 1k",
    ]))
    .unwrap();
    let across = table.column("V(2)").unwrap()[0];
    assert!((across - 1.0).abs() < 1e-9, "{across}");
}

#[test]
fn a_frequency_sweep_refuses_a_transistor_by_name() {
    let found = crate::ac_solver::ac_sweep(
        &a_netlist(&["V1 1 0 AC 1", "R1 1 2 1k", "Q1 2 3 0 BC547"]),
        crate::spice_netlist::Sweep::Decade,
        10,
        1.0,
        1000.0,
    );
    assert!(
        matches!(found, Err(Error::Beyond(why)) if why.contains("Q1") && why.contains("BC547"))
    );
}

#[test]
fn a_part_beyond_the_built_in_solver_is_named_rather_than_left_out() {
    // A subcircuit is, and it is named rather than left out.
    let found = operating_point(&a_netlist(&["V1 1 0 10", "X1 1 0 OPAMP"]));
    assert_eq!(found, Err(Error::Beyond("X1".to_owned())));
}

#[test]
fn a_circuit_with_no_ground_is_refused() {
    let found = operating_point(&a_netlist(&["V1 1 2 10", "R1 1 2 1k"]));
    assert_eq!(found, Err(Error::NoGround));
}

#[test]
fn two_sources_disagreeing_across_the_same_pair_do_not_settle() {
    let found = operating_point(&a_netlist(&["V1 1 0 10", "V2 1 0 5"]));
    assert_eq!(found, Err(Error::DoesNotSettle));
}

#[test]
fn a_value_that_cannot_be_read_says_which_line() {
    let found = operating_point(&a_netlist(&["R1 1 0 what"]));
    assert!(matches!(found, Err(Error::Unreadable(_))));
}

#[test]
fn a_short_line_is_refused_rather_than_guessed_at() {
    assert!(matches!(
        operating_point(&a_netlist(&["R1 1"])),
        Err(Error::Unreadable(_))
    ));
}

#[test]
fn the_answer_is_the_same_shape_a_simulator_would_give() {
    // One row, a column per node and per source, so whatever draws one
    // draws the other. See crate::run_results.
    let table = operating_point(&a_netlist(&["V1 1 0 10", "R1 1 0 1k"])).unwrap();
    assert_eq!(table.rows.len(), 1);
    assert_eq!(table.columns.len(), 2);
    assert!(!crate::run_results::series_of(&table).is_empty());
}

#[test]
fn registry_current_arrow_and_voltage_tap_read_ohm_law_values_in_both_orientations() {
    use crate::instrument::dc_nodal_currents;
    use tiara_circuit::component_registry::Identity;
    use tiara_circuit::device_catalogue::Symbol;
    use tiara_circuit::schematic_document::{Pin, Point, Sheet, WireKind};
    use tiara_circuit::spice_netlist::{GROUND, MeterBinding, meter_at, of, voltage_outputs};

    const SOURCE: f64 = 10.0;
    const SERIES: f64 = 1_000.0;
    const LOAD: f64 = 2_000.0;

    let registry = |id: &str, code: i32, handler: &str, designator: &str| Identity {
        id: id.into(),
        name: format!("Synthetic {handler}"),
        code,
        handler: handler.into(),
        library: "AnaComps.dll".into(),
        symbol: Symbol::Default(code.to_string()),
        designator: designator.into(),
    };
    let across = |first: &str, second: &str, length: i32| {
        vec![
            Pin::new(first, Point::new(0, 0)),
            Pin::new(second, Point::new(0, length)),
        ]
    };

    for forward in [true, false] {
        let mut sheet = Sheet::default();
        for (from, to) in [
            (Point::new(0, 0), Point::new(4, 0)),
            (Point::new(4, 8), Point::new(8, 8)),
            (Point::new(8, 16), Point::new(12, 16)),
            (Point::new(0, 24), Point::new(12, 24)),
        ] {
            assert!(sheet.draw_wire(from, to, WireKind::Wire).is_some());
        }
        sheet.place_pinned_with_value(
            "V",
            Point::new(0, 0),
            across("+", "-", 24),
            SOURCE.to_string(),
        );
        sheet.place_pinned_with_value("R", Point::new(8, 8), across("1", "2", 8), "1k");
        sheet.place_pinned_with_value("R", Point::new(12, 16), across("1", "2", 8), "2k");
        sheet.place_pinned(
            "GND",
            Point::new(0, 24),
            vec![Pin::new("1", Point::new(0, 0))],
        );
        // Preserve the symbol's pin order and reverse the electrical
        // direction by moving each terminal to the opposite end.
        let (arrow_pins, tap_pins) = if forward {
            (across("1", "2", 8), across("+", "-", 8))
        } else {
            let reversed = |a, b| {
                let mut pins = across(b, a, 8);
                pins.reverse();
                pins
            };
            (reversed("1", "2"), reversed("+", "-"))
        };
        let arrow = sheet.place_registry(
            registry("current-arrow", 34, "TCurrentArrow", "CA"),
            Point::new(4, 0),
            arrow_pins,
        );
        assert!(sheet.rename(arrow, "Arrow"));
        let tap = sheet.place_registry(
            registry("voltage-tap", 33, "TVoltageTap", "VT"),
            Point::new(12, 16),
            tap_pins,
        );
        assert!(sheet.rename(tap, "Tap"));

        let document = sheet.document();

        let deck = of(document, "Signed probes");
        assert!(deck.wanting.is_empty(), "{:?}", deck.wanting);
        // Only the source, both resistors and the current branch.
        assert_eq!(deck.lines.len(), 4);
        let table = operating_point(&deck).unwrap();
        let volts = |node: &str| {
            if node == GROUND {
                0.0
            } else {
                table.column(&format!("V({node})")).unwrap()[0]
            }
        };
        let MeterBinding::Current { branch, .. } = meter_at(document, arrow).unwrap().unwrap()
        else {
            panic!("missing current branch");
        };
        let MeterBinding::Voltage(probe) = meter_at(document, tap).unwrap().unwrap() else {
            panic!("missing voltage probe");
        };
        let expected = SOURCE / (SERIES + LOAD);
        let signed = if forward { expected } else { -expected };
        let currents = dc_nodal_currents(&deck, &table, false).unwrap();
        let (measured, _) = currents[&branch.to_ascii_uppercase()];
        assert!((measured - signed).abs() < 1e-12);
        let voltage = volts(&probe.node) - volts(&probe.reference);
        let expected_drop = signed * LOAD;
        assert!((voltage - expected_drop).abs() < 1e-9);
        assert_eq!(voltage_outputs(document).unwrap(), [probe]);
    }
}

#[test]
fn a_million_integration_steps_finish_without_extra_roundoff_steps() {
    let circuit = super::Circuit::read(&a_netlist(&["V1 in 0 1", "R1 in 0 1k"])).unwrap();
    let mut steps = 0;
    let mut at = 0.;
    let stop = 5e-6;
    for report in 1..=1000 {
        let to = f64::from(report) * (stop / 1000.);
        let mut span = super::StepSpan::new(at, Some(5e-12));
        for _ in 0..1000 {
            let (next, jump) = span.next(&circuit, at, to, &mut steps).unwrap();
            assert!(!jump);
            assert!((next - at - 5e-12).abs() < 1e-20);
            at = next;
        }
        assert_eq!(at.to_bits(), to.to_bits());
        assert_eq!(steps, report * 1000);
    }
    let mut extra = super::StepSpan::new(at, Some(5e-12));
    assert!(extra.next(&circuit, at, stop * 2., &mut steps).is_err());
}

#[test]
fn adaptive_trials_land_on_fixed_reports_even_across_hidden_edges() -> Result<(), Error> {
    use super::{Circuit, TransientOutput, TransientRule, transient_adaptive};
    let deck = a_netlist(&[
        "V1 in 0 PULSE(0 1 250u 0 0 500u 2m)",
        "R1 in out 1k",
        "C1 out 0 1u",
    ]);
    let circuit = Circuit::read(&deck)?;
    let times = vec![0.0001, 0.0005, 0.00075, 0.001, 0.002];
    let table = transient_adaptive::run(
        &circuit,
        TransientInitialState::Saved,
        TransientRule::BackwardEuler,
        &TransientOutput::FixedGrid(times.clone()),
        0.001,
    )?;
    assert_eq!(table.column("time").unwrap(), times);
    let at_fall = -(-0.5_f64).exp_m1();
    for (&at, v) in times.iter().zip(table.column("V(out)").unwrap()) {
        let expected = if at <= 0.00075 {
            -(-((at - 0.00025).max(0.)) / 0.001).exp_m1()
        } else {
            at_fall * (-(at - 0.00075) / 0.001).exp()
        };
        assert!((v - expected).abs() < 0.001, "{at} {v} vs {expected}");
    }
    assert_eq!(table.column("V(in)").unwrap(), [0., 1., 0., 0., 0.]);
    Ok(())
}
