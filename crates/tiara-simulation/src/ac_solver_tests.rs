use super::{ac_sweep, frequencies, voltage_transfer};
use crate::dc_solver::Error;
use crate::spice_netlist::{Analysis, Netlist, Sweep};

fn a_netlist(lines: &[&str]) -> Netlist {
    Netlist {
        title: "Test".to_owned(),
        lines: lines.iter().map(|it| (*it).to_owned()).collect(),
        asking: Some(Analysis::OperatingPoint),
        ..Netlist::default()
    }
}

#[test]
fn diode_increment_uses_the_released_bias_in_transfer_nodal_and_phasor_runs() {
    let mut deck = a_netlist(&[
        "Vdrive in 0 DC 1 AC 0.01 30 SIN(1 0.01 2k)",
        "Rload in out 1k",
        "D1 out 0 D",
        "Cload out 0 1u",
    ]);
    let point = crate::dc_solver::operating_point(&deck).unwrap();
    let bias = point.column("V(out)").unwrap()[0];
    let current = (1.0 - bias) / 1000.0;
    assert!(
        1e-14_f64
            .mul_add(-(bias / 0.025_852).exp_m1(), current)
            .abs()
            < 1e-11
    );
    let conductance = (current + 1e-14) / 0.025_852;
    let sweep = super::ac_sweep_at(&deck, &[10.0, 2000.0]).unwrap();
    let probe = |name: &str| crate::spice_netlist::VoltageOutput {
        name: name.into(),
        node: name.into(),
        reference: "0".into(),
    };
    let transfer = voltage_transfer(&sweep, &probe("in"), &[probe("out")]).unwrap();
    let nodal = super::ac_nodal(&deck, 2000.0).unwrap();
    let hz = super::prepare_harmonic_sources(&mut deck).unwrap();
    let phasor = super::ac_nodal(&deck, hz).unwrap();
    assert_eq!(nodal, phasor);
    for (i, hz) in [10.0, 2000.0].into_iter().enumerate() {
        let real = conductance.mul_add(1000.0, 1.0);
        let imaginary = std::f64::consts::TAU * hz * 1e-3;
        let amplitude = 0.01 / real.hypot(imaginary);
        let phase = 30.0 - imaginary.atan2(real).to_degrees();
        assert!((transfer.column("H(out)").unwrap()[i] - amplitude / 0.01).abs() < 1e-9);
        assert!((transfer.column("P(out)").unwrap()[i] - (phase - 30.0)).abs() < 1e-7);
        assert!((sweep.column("V(out)").unwrap()[i] - amplitude).abs() < 1e-11);
        assert!((sweep.column("P(out)").unwrap()[i] - phase).abs() < 1e-7);
        if i == 1 {
            assert!((nodal.column("V(out)").unwrap()[0] - amplitude).abs() < 1e-11);
            assert!((nodal.column("P(out)").unwrap()[0] - phase).abs() < 1e-7);
        }
    }
}

#[test]
fn bipolar_jacobian_matches_central_differences_in_both_polarities() {
    for (model, sign) in [("NPN", 1.0_f64), ("PNP", -1.0)] {
        for (drive_b, drive_c) in [(1.0, 0.0), (0.0, 1.0)] {
            let circuit = |step: f64| {
                a_netlist(&[
                    &format!(
                        "VB b 0 DC {} AC {drive_b}",
                        step.mul_add(drive_b, sign * 0.6)
                    ),
                    &format!(
                        "VC c 0 DC {} AC {drive_c}",
                        step.mul_add(drive_c, sign * 0.02)
                    ),
                    &format!("Q1 c b 0 {model}"),
                ])
            };
            let delta = 1e-6;
            let high = crate::dc_solver::operating_point(&circuit(delta)).unwrap();
            let low = crate::dc_solver::operating_point(&circuit(-delta)).unwrap();
            let ac = super::ac_nodal(&circuit(0.0), 1e3).unwrap();
            for (dc, branch) in [("I(V1)", "VB"), ("I(V2)", "VC")] {
                let expected =
                    (high.column(dc).unwrap()[0] - low.column(dc).unwrap()[0]) / (2.0 * delta);
                let actual = ac.column(&format!("Re(I({branch}))")).unwrap()[0];
                assert!(
                    (expected - actual).abs() < expected.abs() * 1e-6,
                    "{branch} {model} {expected} {actual}"
                );
                assert!(ac.column(&format!("Im(I({branch}))")).unwrap()[0].abs() < 1e-15);
            }
        }
    }
}

#[test]
fn explicit_model_binds_its_own_bias_charge_and_dc_current_ordinals() {
    let deck = a_netlist(&[
        "Vbias in 0 DC -2 AC 1",
        "Rlimit in out 1k",
        "D1 out 0 local",
        ".MODEL local D(IS=1p CJO=1n M=0)",
    ]);
    let point = crate::dc_solver::operating_point(&deck).unwrap();
    assert!((point.column("V(out)").unwrap()[0] + 2.0).abs() < 1e-7);
    assert!(point.column("I(V1)").unwrap()[0].abs() < 1e-10);
    let pole = 1e6 / std::f64::consts::TAU;
    let table = super::ac_nodal(&deck, pole).unwrap();
    assert!((table.column("V(out)").unwrap()[0] - std::f64::consts::FRAC_1_SQRT_2).abs() < 1e-7);
    assert!((table.column("P(out)").unwrap()[0] + 45.0).abs() < 1e-5);
    for component in ["Re", "Im"] {
        assert!(
            (table.column(&format!("{component}(I(Vbias))")).unwrap()[0] + 0.0005).abs() < 1e-10
        );
    }
    let mut unsupported = deck;
    unsupported.lines[3] = ".model local D(unknown=3)".into();
    assert!(super::ac_nodal(&unsupported, pole).is_err());
    assert!(crate::dc_solver::operating_point(&unsupported).is_err());
}

#[test]
fn controlled_source_uses_differential_input_and_mixed_drive_phasors() {
    // At out, V/R + gm*(Vhi - Vlo) = Iin. The 1 mA current
    // leads the real voltage sources by a quarter turn.
    let circuit = a_netlist(&[
        "Vhi hi 0 AC 3",
        "Iin 0 out AC 1m 90",
        "Vlo lo 0 AC 1",
        "G1 out 0 hi lo 2m",
        "R1 out 0 1k",
        "R2 hi 0 3k",
    ]);
    let expected = tiara_spice::Complex64::new(-2e-3 * (3.0 - 1.0), 1e-3) * 1000.0;
    let grid = [1.5, 23.0, 3.125e6];
    let sweep = super::ac_sweep_at(&circuit, &grid).unwrap();
    assert_eq!(sweep.column("frequency").unwrap(), grid);
    for v in sweep.column("V(out)").unwrap() {
        assert!((v - expected.norm()).abs() < 1e-12);
    }
    for phase in sweep.column("P(out)").unwrap() {
        assert!((phase - expected.arg().to_degrees()).abs() < 1e-10);
    }
    let table = super::ac_nodal(&circuit, grid[0]).unwrap();
    assert!((table.column("Re(I(Vhi))").unwrap()[0] + 3.0 / 3000.0).abs() < 1e-14);
    assert!(table.column("Im(I(Vlo))").unwrap()[0].abs() < 1e-14);
}

#[test]
fn ac_only_capacitive_divider_preserves_its_solution_without_dc_bias() {
    let circuit = a_netlist(&["V1 in 0 AC 6", "C1 in out 2u", "C2 out 0 1u"]);
    let table = super::ac_nodal(&circuit, 1000.0).unwrap();
    assert!((table.column("V(out)").unwrap()[0] - 6.0 * 2.0 / 3.0).abs() < 1e-12);
}

/// An RC low pass of 1k and 1u: its corner is 1/(2*pi*R*C).
fn a_low_pass() -> Netlist {
    a_netlist(&["V1 1 0 AC 1", "R1 1 2 1k", "C1 2 0 1u"])
}

fn corner() -> f64 {
    1.0 / (std::f64::consts::TAU * 1000.0 * 1e-6)
}

#[test]
fn parallel_ac_keeps_linear_fallback_and_bound_tables_in_grid_order() {
    use crate::parallel::with_workers;
    use std::sync::{Arc, atomic::AtomicBool};

    let grid: Vec<_> = (1..=97).map(|k| f64::from(k * k)).collect();
    let cancel = Arc::new(AtomicBool::new(false));
    for deck in [
        a_low_pass(),
        a_netlist(&["V1 in 0 AC 6", "C1 in out 2u", "C2 out 0 1u"]),
        a_netlist(&[
            "Vbias in 0 DC -2 AC 1",
            "Rlimit in out 1k",
            "D1 out 0 local",
            ".MODEL local D(IS=1p CJO=1n M=0)",
        ]),
    ] {
        let solve = || super::solve_grid(&deck, &grid, true);
        let serial = with_workers(1, &cancel, solve).unwrap();
        let parallel = with_workers(4, &cancel, solve).unwrap();
        assert_eq!(parallel, serial);
        assert_eq!(parallel.column("frequency").unwrap(), grid);
    }
    let response = with_workers(3, &cancel, || super::ac_sweep_at(&a_low_pass(), &grid)).unwrap();
    for (hz, gain) in grid.iter().zip(response.column("V(2)").unwrap()) {
        assert!((gain - 1.0 / (hz / corner()).hypot(1.0)).abs() < 1e-12);
    }
}

#[test]
fn parallel_ac_cancellation_returns_no_partial_result_and_leaves_later_runs_usable() {
    let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
    let deck = a_low_pass();
    let solve = || ac_sweep(&deck, Sweep::Linear, 64, 10.0, 1000.0);
    assert!(matches!(
        crate::parallel::with_workers(3, &cancel, solve),
        Err(Error::Cancelled)
    ));
    assert_eq!(solve().unwrap().rows.len(), 64);
}

#[test]
fn a_low_pass_is_down_by_root_two_at_its_corner() {
    let at = corner();
    let table = ac_sweep(&a_low_pass(), Sweep::Linear, 1, at, at).unwrap();
    let size = table.column("V(2)").unwrap()[0];
    // 1/sqrt(2) is the definition of the corner.
    assert!(
        (size - std::f64::consts::FRAC_1_SQRT_2).abs() < 1e-9,
        "{size}"
    );
}

#[test]
fn a_low_pass_lags_by_forty_five_degrees_at_its_corner() {
    let at = corner();
    let table = ac_sweep(&a_low_pass(), Sweep::Linear, 1, at, at).unwrap();
    let angle = table.column("P(2)").unwrap()[0];
    assert!((angle + 45.0).abs() < 1e-9, "{angle}");
}

#[test]
fn a_low_pass_passes_what_is_well_under_its_corner() {
    let table = ac_sweep(&a_low_pass(), Sweep::Linear, 1, 1.0, 1.0).unwrap();
    let size = table.column("V(2)").unwrap()[0];
    assert!(size > 0.999, "{size}");
}

#[test]
fn a_low_pass_falls_by_ten_for_every_decade_above_its_corner() {
    // A single pole falls at twenty decibels a decade, which is a
    // factor of ten in size.
    let at = corner();
    let size = |frequency: f64| {
        ac_sweep(&a_low_pass(), Sweep::Linear, 1, frequency, frequency)
            .unwrap()
            .column("V(2)")
            .unwrap()[0]
    };
    let ten = size(at * 100.0);
    let hundred = size(at * 1000.0);
    assert!((ten / hundred - 10.0).abs() < 0.1, "{ten} over {hundred}");
}

#[test]
fn an_inductor_does_the_opposite_of_a_capacitor() {
    // An RL low pass has its corner at R/(2*pi*L) and is also down by
    // root two there.
    let circuit = a_netlist(&["V1 1 0 AC 1", "R1 1 2 1k", "L1 2 0 1"]);
    let at = 1000.0 / std::f64::consts::TAU;
    let table = ac_sweep(&circuit, Sweep::Linear, 1, at, at).unwrap();
    let size = table.column("V(2)").unwrap()[0];
    assert!(
        (size - std::f64::consts::FRAC_1_SQRT_2).abs() < 1e-9,
        "{size}"
    );
}

#[test]
fn a_source_with_no_ac_magnitude_drives_with_its_own_value() {
    // Which is what the port's netlist writer writes today.
    let circuit = a_netlist(&["V1 1 0 2", "R1 1 2 1k", "R2 2 0 1k"]);
    let table = ac_sweep(&circuit, Sweep::Linear, 1, 1.0, 1.0).unwrap();
    assert!((table.column("V(2)").unwrap()[0] - 1.0).abs() < 1e-9);
}

#[test]
fn a_decade_sweep_visits_that_many_points_in_each_decade() {
    let found = frequencies(Sweep::Decade, 10, 1.0, 1000.0);
    // Three decades of ten, and both ends.
    assert_eq!(found.len(), 31);
    assert!((found[0] - 1.0).abs() < 1e-9);
    assert!((found[10] - 10.0).abs() < 1e-9);
    assert!((found[30] - 1000.0).abs() < 1e-6);
}

#[test]
fn an_octave_sweep_doubles_instead_of_multiplying_by_ten() {
    let found = frequencies(Sweep::Octave, 4, 1.0, 8.0);
    assert!((found[4] - 2.0).abs() < 1e-9);
    assert!((found.last().unwrap() - 8.0).abs() < 1e-6);
}

#[test]
fn a_linear_sweep_spreads_its_points_evenly() {
    let found = frequencies(Sweep::Linear, 5, 0.0, 4.0);
    assert_eq!(found, [0.0, 1.0, 2.0, 3.0, 4.0]);
    assert_eq!(frequencies(Sweep::Linear, 1, 7.0, 9.0), [7.0]);
}

#[test]
fn a_sweep_that_makes_no_sense_is_refused() {
    let circuit = a_low_pass();
    assert_eq!(
        ac_sweep(&circuit, Sweep::Decade, 10, 0.0, 100.0),
        Err(Error::DoesNotSettle)
    );
    assert_eq!(
        ac_sweep(&circuit, Sweep::Decade, 10, 100.0, 1.0),
        Err(Error::DoesNotSettle)
    );
    assert_eq!(
        ac_sweep(&circuit, Sweep::Decade, 0, 1.0, 100.0),
        Err(Error::DoesNotSettle)
    );
}

#[test]
fn a_sweep_carries_a_size_and_an_angle_for_every_node() {
    let table = ac_sweep(&a_low_pass(), Sweep::Decade, 2, 1.0, 100.0).unwrap();
    assert_eq!(table.columns[0], "frequency");
    assert!(table.columns.contains(&"V(1)".to_owned()));
    assert!(table.columns.contains(&"P(1)".to_owned()));
    assert!(table.columns.contains(&"V(2)".to_owned()));
    assert!(table.columns.contains(&"P(2)".to_owned()));
    assert!(!crate::run_results::series_of(&table).is_empty());
}

fn check_phasor(table: &crate::simulator::Table, node: &str, magnitude: f64, phase: f64) {
    let actual = table.column(&format!("V({node})")).unwrap()[0];
    let angle = table.column(&format!("P({node})")).unwrap()[0];
    assert!(
        (actual - magnitude).abs() < 1e-10,
        "{actual} vs {magnitude}"
    );
    let phase_error = (angle - phase + 180.0).rem_euclid(360.0) - 180.0;
    assert!(phase_error.abs() < 1e-9, "{angle} vs {phase}");
}

#[test]
fn ac_transfer_divides_differential_phasors_and_refuses_a_zero_input() {
    use crate::{simulator::Table, spice_netlist::VoltageOutput};

    let probe = |name: &str, node: &str, reference: &str| VoltageOutput {
        name: name.into(),
        node: node.into(),
        reference: reference.into(),
    };
    let input = probe("In", "1", "2");
    let outputs = [probe("out", "3", "4"), probe("pin", "2", "0")];
    let mut table = Table {
        columns: [
            "frequency",
            "V(1)",
            "P(1)",
            "V(2)",
            "P(2)",
            "V(3)",
            "P(3)",
            "V(4)",
            "P(4)",
        ]
        .map(String::from)
        .into(),
        // Input is 3 - 4j. Differential output is -6 + 8j, so H is -2.
        rows: vec![vec![1000.0, 3.0, 0.0, 4.0, 90.0, 6.0, 180.0, 8.0, -90.0]],
    };
    let transfer = voltage_transfer(&table, &input, &outputs).unwrap();
    assert_eq!(
        transfer.columns,
        ["frequency", "H(out)", "P(out)", "H(pin)", "P(pin)"]
    );
    let row = &transfer.rows[0];
    assert!((row[1] - 2.0).abs() < 1e-12);
    assert!((row[2].abs() - 180.0).abs() < 1e-12);
    assert!((row[3] - 0.8).abs() < 1e-12);
    assert!((row[4] - (90.0 + 4.0_f64.atan2(3.0).to_degrees())).abs() < 1e-12);
    table.rows[0][3..5].copy_from_slice(&[3.0, 0.0]);
    assert!(
        voltage_transfer(&table, &input, &outputs)
            .unwrap_err()
            .contains("In: AC input voltage is zero or non-finite at 1000 Hz")
    );
}

#[test]
fn native_rlc_passives_produce_the_documented_transfer_function() {
    let path = std::path::Path::new(env!("TIARA_TEST_FIXTURES")).join("analog/rlc.tsc");
    let mut symbols = tiara_circuit::symbol_library::SymbolLibrary::at(None);
    let document = tiara_circuit::schematic_file::read_with_symbols(&path, &mut symbols).unwrap();
    let input = tiara_circuit::spice_netlist::node_at(
        &document,
        tiara_circuit::schematic_document::Point::new(19, 19),
    )
    .unwrap();
    let output = tiara_circuit::spice_netlist::node_at(
        &document,
        tiara_circuit::schematic_document::Point::new(33, 19),
    )
    .unwrap();
    let mut deck = tiara_circuit::spice_netlist::of(&document, "Native RLC");
    assert_eq!(deck.lines.len(), 3);
    // Test the native passive cards with a known AC source at the generator pins.
    // The saved circuit also selects Parameter stepping, a separate study mode.
    assert!(
        matches!(deck.wanting.as_slice(), [reason] if reason.contains("native generator waveform")),
        "unexpected passive-deck diagnostics: {:?}",
        deck.wanting,
    );
    deck.wanting.clear();
    deck.lines.push(format!("Vtest {input} 0 AC 1"));
    let frequency = 80_000.0;
    let result = ac_sweep(&deck, Sweep::Linear, 1, frequency, frequency).unwrap();
    let omega = std::f64::consts::TAU * frequency;
    // The v16 manual gives the capacitor voltage as 1 / (1 + RCs + LCs²).
    let real = (omega.powi(2) * 1e-3).mul_add(-1e-9, 1.0);
    let imaginary = omega * 100.0 * 1e-9;
    check_phasor(
        &result,
        &output,
        real.hypot(imaginary).recip(),
        -imaginary.atan2(real).to_degrees(),
    );
}

#[test]
fn current_sources_drive_resistors_with_their_magnitude_phase_and_direction() {
    for (source, phase) in [
        ("I1 0 out AC 2m", 0.0),
        ("I1 out 0 AC 2m", 180.0),
        ("I1 0 out -2m", 180.0),
        ("I1 0 out DC 5m AC 2m 90", 90.0),
        ("I1 0 out AC 2m -90", -90.0),
        ("I1 0 out ac=2m -90 dc=5m", -90.0),
    ] {
        let table = ac_sweep(
            &a_netlist(&[source, "R1 out 0 1k"]),
            Sweep::Linear,
            1,
            10.0,
            10.0,
        )
        .unwrap();
        // Ohm's law: 2 mA through 1 kohm is 2 V.
        check_phasor(&table, "out", 2e-3 * 1000.0, phase);
    }
}

#[test]
fn voltage_source_phase_is_not_replaced_with_a_real_excitation() {
    for (phase, expected) in [
        ("90", 90.0),
        ("-90", -90.0),
        ("180", 180.0),
        ("450", 90.0),
        ("45*2", 90.0),
    ] {
        let source = format!("V1 out 0 DC 9 AC 2 {phase}");
        let table = ac_sweep(
            &a_netlist(&[&source, "R1 out 0 1k"]),
            Sweep::Linear,
            1,
            10.0,
            10.0,
        )
        .unwrap();
        check_phasor(&table, "out", 2.0, expected);
    }
}

#[test]
fn current_excitation_combines_with_the_complex_rc_impedance() {
    let netlist = a_netlist(&["I1 0 out AC 1m 90", "R1 out 0 1k", "C1 out 0 1u"]);
    let at = 1.0 / (std::f64::consts::TAU * 1000.0 * 1e-6);
    let table = ac_sweep(&netlist, Sweep::Linear, 1, at, at).unwrap();
    // Z = R/(1+j) at the corner; a +90 degree current gives +45 degrees.
    check_phasor(&table, "out", 1e-3 * 1000.0 / 2.0_f64.sqrt(), 45.0);
}

#[test]
fn interleaved_source_types_keep_their_own_complex_excitation() {
    for lines in [
        vec![
            "V1 input 0 DC 9 AC 1",
            "R1 input out 1k",
            "I1 0 out AC 1m 90",
            "R2 out 0 1k",
        ],
        vec![
            "I1 0 out AC 1m 90",
            "R2 out 0 1k",
            "V1 input 0 DC 9 AC 1",
            "R1 input out 1k",
        ],
    ] {
        let table = ac_sweep(&a_netlist(&lines), Sweep::Linear, 1, 10.0, 10.0).unwrap();
        // Vout = (Vin/R1 + I)/(1/R1 + 1/R2) = (1+j)/2 V.
        check_phasor(&table, "input", 1.0, 0.0);
        check_phasor(&table, "out", 2.0_f64.sqrt() / 2.0, 45.0);
    }
}

#[test]
fn malformed_source_options_are_refused_instead_of_silently_ignored() {
    for source in [
        "I1 0 out AC",
        "V1 out 0 AC bad",
        "V1 out 0 AC 1 bad",
        "I1 0 out AC 1 NaN",
        "I1 0 out DC 2 DC 3",
        "V1 out 0 1 AC 2 AC 3",
        "I1 0 out 1 ignored",
    ] {
        let error = ac_sweep(
            &a_netlist(&[source, "R1 out 0 1k"]),
            Sweep::Linear,
            1,
            10.0,
            10.0,
        )
        .unwrap_err();
        assert!(
            error
                .to_string()
                .contains(source.split_whitespace().next().unwrap()),
            "{source}: {error}"
        );
    }
}

#[test]
fn explicit_zero_ac_excitation_does_not_fall_back_to_the_dc_value() {
    for source in [
        "I1 0 out DC 2m AC 0 90",
        "V1 out 0 DC 9 AC 0 90",
        "V1 out 0 AC=0 -90 DC=9",
    ] {
        let table = ac_sweep(
            &a_netlist(&[source, "R1 out 0 1k"]),
            Sweep::Linear,
            1,
            10.0,
            10.0,
        )
        .unwrap();
        check_phasor(&table, "out", 0.0, 0.0);
    }
}

#[test]
fn pwl_uses_the_solved_die_voltage_and_drops_the_dc_intercept() {
    // At 2.5 V pin bias the die settles at 0.5 V with 2 mA of
    // load current. Only the local 2 mS, not the offset, enters AC.
    for law in [
        "Bload die 0 I=pwl(v(die,0),-1,-0.001,1,0.003,4,0.03)",
        "Bload die 0 I=pwl(v(0,die),-4,0.03,-1,0.003,1,-0.001)",
    ] {
        let circuit = a_netlist(&[
            "Vsig sig 0 DC 2.5 AC 1",
            law,
            "Rs sig die 1k",
            "Itest 0 die DC 0 AC 1m 90",
        ]);
        let original = circuit.clone();
        let wanted = tiara_spice::Complex64::new(1., 1.) / 3.;
        let table = super::ac_nodal(&circuit, 1e6).unwrap();
        assert!((table.column("V(die)").unwrap()[0] - wanted.norm()).abs() < 1e-12);
        assert!((table.column("P(die)").unwrap()[0] - 45.).abs() < 1e-10);
        let source = (wanted - tiara_spice::Complex64::ONE) / 1000.;
        assert!((table.column("Re(I(Vsig))").unwrap()[0] - source.re).abs() < 1e-13);
        assert!((table.column("Im(I(Vsig))").unwrap()[0] - source.im).abs() < 1e-13);
        let sweep = super::ac_sweep_at(&circuit, &[1., 2e3, 1e9]).unwrap();
        for magnitude in sweep.column("V(die)").unwrap() {
            assert!((magnitude - wanted.norm()).abs() < 1e-12);
        }
        let dc = crate::dc_solver::operating_point(&circuit).unwrap();
        assert!((dc.column("V(die)").unwrap()[0] - 0.5).abs() < 1e-12);
        assert_eq!(original, circuit);
    }
}

#[test]
fn pwl_knees_and_limits_require_a_two_sided_ac_slope() {
    let source = |volts: f64| format!("V1 sig 0 DC {volts} AC 1");
    let load = "Bknee die 0 I=pwl(v(die,0),-1,-0.001,0,0,1,0.001,2,0.021)";
    // The 1 V knee has 1 mA of bias current, so the pin is at 2 V.
    for (v, reason) in [
        (2., "breakpoint"),
        (-2., "endpoint"),
        (23., "endpoint"),
        (24., "outside measured"),
    ] {
        let netlist = a_netlist(&[&source(v), "R1 sig die 1k", load]);
        let error = super::ac_nodal(&netlist, 1e3).unwrap_err().to_string();
        assert!(
            error.contains("Bknee") && error.contains(reason),
            "{v} {error}"
        );
        if reason != "outside measured" {
            assert!(crate::dc_solver::operating_point(&netlist).is_ok());
        }
    }
    for (v, expected) in [(0., 0.5), (2. - 1e-8, 0.5), (2. + 1e-8, 1. / 21.)] {
        let circuit = a_netlist(&[&source(v), "R1 sig die 1k", load]);
        let ac = ac_sweep(&circuit, Sweep::Linear, 2, 1., 1e6).unwrap();
        assert!((ac.column("V(die)").unwrap()[0] - expected).abs() < 1e-12);
    }
}

#[test]
fn pwl_zero_negative_and_tiny_incremental_conductances_are_distinct() {
    for (slope, r) in [(0., 1e3), (-0.0005, 1e3), (1e-15, 1e15)] {
        let load = format!("B1 out 0 I=pwl(v(out,0),-1,{},1,{slope:e})", -slope);
        let circuit = a_netlist(&["V1 in 0 DC 0 AC 1", &format!("R1 in out {r:e}"), &load]);
        let response = super::ac_nodal(&circuit, 1e5).unwrap();
        let expected = 1. / f64::mul_add(r, slope, 1.);
        assert!((response.column("V(out)").unwrap()[0] - expected).abs() < 1e-12);
    }
}

#[test]
fn pwl_power_clamp_tracks_supply_motion_and_cancels_common_mode() {
    // At 4 V die bias the differential supply-clamp conductance is
    // +64 mS for current leaving the die, despite the reversed control.
    use tiara_spice::Complex64 as C;
    for (sig, lo, hi) in [(0., 0., 1.), (1., 1., 1.), (1., 0., 0.)] {
        let deck = a_netlist(&[
            &format!("Vsig sig 0 DC 4.0416 AC {sig}"),
            &format!("Vlo lo 0 DC 0.2 AC {lo}"),
            &format!("Vhi hi 0 DC 3.3 AC {hi}"),
            "Cpin sig lo 2p",
            "Rpin sig mid 2",
            "Lpin mid die 4n",
            "Cdie die lo 4p",
            "Bg die lo I=pwl(v(die,lo),-1,-0.05,0,0,6.8,0)",
            "Bp die hi I=pwl(v(hi,die),-1,0.04,-0.5,0.008,0,0,6.8,0)",
        ]);
        for f in [1e4, 1e7, 1e10] {
            let ac = super::ac_nodal(&deck, f).unwrap();
            let s = C::new(0., std::f64::consts::TAU * f);
            let z = s * 4e-9 + 2.;
            let shunt = s * 4e-12;
            let die =
                (C::new(sig, 0.) / z + shunt * lo + 0.064 * hi) / (C::ONE / z + shunt + 0.064);
            let input = s * 2e-12 * (sig - lo) + (C::new(sig, 0.) - die) / z;
            let got = C::new(
                ac.column("Re(I(Vsig))").unwrap()[0],
                ac.column("Im(I(Vsig))").unwrap()[0],
            );
            assert!((got + input).norm() < 1e-11, "{f} Hz: {got} vs {}", -input);
            assert!((ac.column("V(die)").unwrap()[0] - die.norm()).abs() < 1e-10);
        }
    }
}
