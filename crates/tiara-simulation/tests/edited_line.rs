//! T cards, traveling waves, delayed breakpoints and source errors.
use tiara_simulation::editable_netlist::{AcTransfer, DcTransfer, TransientRun, compile};
fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 2e-10, "{a} expected {b}");
}
fn run(deck: &str) -> tiara_simulation::simulator::Table {
    let TransientRun::Results(t) = compile(deck)
        .and_then(|p| p.transient(None))
        .unwrap_or_else(|e| panic!("{e:?}"))
    else {
        panic!()
    };
    t
}

#[test]
fn electrical_length_and_delay_agree_in_dc_ac_and_time() {
    for timing in ["TD=2n", "F=125meg", "f = 250meg NL=.5"] {
        let deck = format!(
            "Matched pair\nT1 A 0 b ref z0=50,\n+ {timing}\nV1 in 0 DC 1 AC 1 PWL(0 1 1n 2 6n 2)\nRs in a 50\nVoff ref 0 3\nRL B ref 50\n.op\n.dc V1 0 2 1\n.ac lin 2 125meg 375meg\n.tran .5n 5n 0 .3n\n.end"
        );
        let p = || compile(&deck).unwrap_or_else(|e| panic!("{e:?}"));
        let nodes = p().dc_nodal_voltages().unwrap();
        near(nodes.iter().find(|r| r.node == "b").unwrap().volts, 3.5);
        let DcTransfer::Results(table) = p().dc_transfer(None).unwrap() else {
            panic!()
        };
        for (v, want) in table.column("V(b)").unwrap().into_iter().zip([3., 3.5, 4.]) {
            near(v, want);
        }
        let ac = p().ac_nodal_voltages(125e6).unwrap();
        let out = ac.iter().find(|r| r.node == "b").unwrap();
        near(out.magnitude, 0.5);
        near(out.phase_degrees, -90.);
        let AcTransfer::Results { voltages, .. } = p().ac_transfer(None).unwrap() else {
            panic!()
        };
        for v in voltages.table.column("V(b)").unwrap() {
            near(v, 0.5);
        }
        let wave = run(&deck);
        let load = wave.column("V(b)").unwrap();
        assert_eq!(load.len(), 11);
        for (v, at) in load.into_iter().zip(0..=10) {
            near(v, 0.25_f64.mul_add(f64::from((at - 4).clamp(0, 2)), 3.5));
        }
    }
}

#[test]
fn pulse_has_two_sided_arrivals_across_hidden_steps_and_cascades() {
    for line in [
        "T1 a 0 b 0 Z0=50 TD=2n",
        "T1 a 0 mid 0 Z0=50 TD=.7n\nT2 mid 0 b 0 Z0=50 TD=1.3n",
    ] {
        for load in ["Rload b 0 50", "* open"] {
            let deck = format!(
                "Pulse\nVin in 0 PULSE(0 1 1n 0 0 3n 20n)\nRs in a 50\n{line}\n{load}\n.tran .5n 9n 0 .45n\n.end"
            );
            let wave = run(&deck);
            let near_end = wave.column("V(a)").unwrap();
            let far_end = wave.column("V(b)").unwrap();
            assert_eq!(far_end.len(), 19);
            for (i, (a, b)) in near_end.into_iter().zip(far_end).enumerate() {
                let open = load.starts_with('*');
                let pulse = |start| {
                    if (start..start + 6).contains(&i) {
                        0.5
                    } else {
                        0.
                    }
                };
                near(a, pulse(2) + if open { pulse(10) } else { 0. });
                near(b, pulse(6) * if open { 2. } else { 1. });
            }
        }
    }
}

#[test]
fn ideal_startup_jump_and_saved_storage_use_distinct_prehistory() {
    for (startup, source) in [("", "DC 0 PULSE(0 1 0 0 0 10n 20n)"), ("UIC", "1")] {
        let deck = format!(
            "Start\nVin in 0 {source}\nRs in a 50\nT1 a 0 b 0 z0=50 td=2n\nRL b 0 50\n.tran 1n 5n {startup}\n.end"
        );
        let t = run(&deck);
        for (v, want) in t
            .column("V(b)")
            .unwrap()
            .into_iter()
            .zip([0., 0., 0.5, 0.5, 0.5, 0.5])
        {
            near(v, want);
        }
    }
}

#[test]
fn invalid_line_parameters_point_to_source_text() {
    for (parameters, field) in [
        ("TD=2n", "T1"),
        ("Z0=50", "T1"),
        ("Z0=-1 TD=1n", "-1"),
        ("Z0=50 F=0", "0"),
        ("Z0=50 TD=2n NL=.2", "NL"),
        ("Z0=50 TD=2n F=1meg", "F"),
        ("Z0=50 TD=-1n", "-1n"),
        ("Z0=50\n+ ZO=100 TD=1n", "ZO"),
        ("Z0=50 F=1meg NL=0", "0"),
        ("Z0=50 TD=1n IC=1", "IC"),
    ] {
        let text = format!("µ source\nT1 a 0 b 0 {parameters}\n.end");
        let e = compile(&text).unwrap_err();
        assert_eq!(&text[e.bytes], field, "{text} {}", e.message);
    }
}

#[test]
fn switched_termination_echoes_only_the_accepted_transition() {
    let source = "Load change\nVin in 0 1\nRs in a 50\nT1 a 0 b 0 z0=50 td=2n\nS1 b 0 c 0 sw\n.model sw SW(VT=1.2 RON=50 ROFF=150)\nVc c 0 PWL(0 0 6n 6)\n.tran .5n 6n\n.end";
    let t = run(source);
    let far = t.column("V(b)").unwrap();
    let input = t.column("V(a)").unwrap();
    assert_eq!(input.len(), 13);
    for (i, (a, b)) in input.into_iter().zip(far).enumerate() {
        near(a, if i < 7 { 0.75 } else { 0.5 });
        near(b, if i < 3 { 0.75 } else { 0.5 });
    }
}
#[test]
fn adaptive_output_lands_on_delayed_jumps() {
    let t = run(
        "Adaptive\nVin in 0 PULSE(0 1 1n 0 0 9n 20n)\nRs in a 50\nT1 a 0 b 0 Z0=50 TD=2.111n\n.tran 0 7n\n.end",
    );
    for (label, at) in [("V(b)", 3.111e-9), ("V(a)", 5.222e-9)] {
        let v = t.column(label).unwrap();
        let k = t
            .rows
            .iter()
            .position(|row| (row[0] - at).abs() < 1e-21)
            .unwrap();
        assert!(k > 0);
        near(v[k - 1], if label == "V(b)" { 0. } else { 0.5 });
        near(v[k], 1.);
    }
}

#[test]
fn pulse_energy_is_stored_in_the_line_or_absorbed_by_the_terminations() {
    for (open, load) in [(true, "* open"), (false, "RL b 0 50")] {
        let text = format!(
            "Energy\nVin in 0 DC 0 PULSE(0 1 0 0 0 12n 24n)\nRs in a 50\nT1 a 0 b 0 Z0=50 TD=2n\n{load}\n.tran .5n 6n\n.end"
        );
        let table = run(&text);
        let source = table.column("I(Vin)").unwrap();
        let a = table.column("V(a)").unwrap();
        let b = table.column("V(b)").unwrap();
        assert_eq!(a.len(), 13);
        // Rectangular integration is exact on each constant half-ns span.
        // Compare port work in pJ with the energy of the two traveling waves.
        let mut stored = 0.;
        for k in 0..12 {
            let input = -a[k] * source[k];
            let out = if open { 0. } else { b[k].powi(2) / 50. };
            stored = 500_f64.mul_add(input - out, stored);
            let filled = (k + 1).min(if open { 8 } else { 4 });
            near(
                stored,
                2.5 * f64::from(u32::try_from(filled).unwrap_or_default()),
            );
        }
    }
}

#[test]
fn integral_sample_count_does_not_move_reports_ahead_of_a_pulse() {
    // At 1 ns the simultaneous edge must be visible. An explicitly later
    // edge, even by one representable step, must not appear prematurely.
    for (delay, first) in [("1n", 1.), ("1.0000000000000003n", 0.)] {
        let wave = run(&format!(
            "Edge\nV1 a 0 PULSE(0 1 {delay} 0 0 3n 20n)\nR1 a 0 50\n.tran .5n 9n\n.end"
        ));
        assert_eq!(wave.rows.len(), 19);
        assert_eq!(wave.rows[2][0].to_bits(), 1e-9_f64.to_bits());
        let volts = wave.column("V(a)").unwrap();
        near(volts[2], first);
        near(volts[3], 1.);
        assert_eq!(wave.rows[18][0].to_bits(), 9e-9_f64.to_bits());
    }
}
