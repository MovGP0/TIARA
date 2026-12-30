//! TIARA-klgf.38. Independent checks of bipolar Q cards and their solutions.
use tiara_simulation::editable_netlist::compile;

#[path = "edited_bipolar/connected_charge.rs"]
mod connected_charge;

#[test]
fn forward_binding_preserves_three_or_four_pins_and_continued_ic() {
    let text = "µ source\r\nVC Out 0 1\r\nQ1 OUT b 0 Foo 2 m=3\r\nQ2 OUT b 0 0 foo area=2 IC=-.6,\r\n+ -1\r\n.model FoO PNP(level=1 IS=1e-16 BF=100 BR=1 NF=1 NR=1 NE=1.5 NC=2 VAF=40 VAR=100 IKF=.1 IKR=.1 ISE=1f ISC=1f RB=4 RBM=2 IRB=1m RC=2 RE=1\r\n+ CJE=1p CJC=1p VJE=.7 VJC=.7 MJE=.4 MJC=.3 XCJC=.5 FC=.5 TF=1n TR=2n XTF=2 VTF=4 ITF=.1 PTF=10 CJS=3p VJS=.75 MJS=.5)\r\n.end";
    let p = compile(text).unwrap();
    assert_eq!(p.elements[1].nodes.len(), 3);
    assert_eq!(p.elements[2].nodes.len(), 4);
    assert_eq!(p.netlist.lines[1], "Q1 Out b 0 FoO AREA=2e0 M=3e0");
    assert_eq!(
        p.netlist.lines[2],
        "Q2 Out b 0 0 FoO AREA=2e0 IC=-6e-1,-1e0"
    );
    assert_eq!(
        &text[p.elements[2].model.as_ref().unwrap().bytes.clone()],
        "foo"
    );
}

#[test]
fn bad_cards_select_physical_tokens() {
    for (tail, model, bad) in [
        ("foo foo", "NPN", "foo"),
        ("0 missing", "NPN", "missing"),
        ("foo", "D", "foo"),
        ("foo", "NPN(LEVEL=2)", "2"),
        ("foo", "PNP(SUBS=-1)", "-1"),
        ("foo", "NPN(BF=0)", "0"),
        ("foo", "NPN(RB=2 RBM=3)", "3"),
        ("foo", "NPN(XCJC=1.1)", "1.1"),
        ("foo", "PNP(TEMP=42)", "TEMP"),
        ("foo", "NPN(BF=30\n+ bf=40)", "bf"),
        ("foo 2 AREA=2", "NPN", "AREA"),
        ("foo 0", "NPN", "0"),
        ("foo m=-2", "NPN", "-2"),
        ("foo OFF", "NPN", "OFF"),
        ("foo DTEMP=1 DTEMP=2", "NPN", "DTEMP"),
        ("foo IC=1,2,3", "NPN", ","),
        ("foo IC=1,", "NPN", ","),
        ("foo IC=1,\n+ bogus", "PNP", "bogus"),
    ] {
        let text = format!("µ source\nQ1 c b e {tail}\n.model Foo {model}\n.end");
        let err = compile(&text).unwrap_err();
        assert_eq!(&text[err.bytes], bad, "{text} {}", err.message);
    }
}

fn close(got: f64, want: f64, tol: f64) {
    assert!((got - want).abs() <= tol, "{got:e} expected {want:e}");
}

#[test]
fn mirrored_loaded_gain_and_substrate_admittance() {
    use tiara_simulation::editable_netlist::AcTransfer;
    use tiara_spice::Complex64 as C;
    for (family, s) in [("NPN", 1.), ("PNP", -1.)] {
        let text = format!(
            "loaded\nVcc rail 0 DC {}\nR1 rail Out 4.7k\nIb 0 B DC {} AC 1u\nQ1 out b 0 Sub np\nVs sub 0 0\n.model np {family}(BF=100 CJS=10p VJS=.75 MJS=.5)\n.ac lin 3 1meg 3meg\n.end",
            s * 10.,
            s * 1e-5
        );
        let deck = compile(&text).unwrap();
        let dc = deck.dc_nodal_voltages().unwrap();
        let v = |name| dc.iter().find(|r| r.node == name).unwrap().volts;
        close(v("Out"), 5.3 * s, 3e-6);
        let thermal = 1.380_649e-23 * 300.15 / 1.602_176_634e-19;
        close(v("B"), s * thermal * 1e13_f64.ln(), 3e-5);
        let cap = 1e-11 / (1. + v("Out").abs() / 0.75).sqrt();
        let AcTransfer::Results {
            voltages,
            currents: Some(currents),
        } = compile(&text).unwrap().ac_transfer(None).unwrap()
        else {
            panic!()
        };
        for (t, name) in [(&voltages.table, "V(Out)"), (&currents.table, "I(Vs)")] {
            let i = t.columns.iter().position(|v| v == name).unwrap();
            for row in &t.rows {
                let y = C::new(0., std::f64::consts::TAU * row[0] * cap);
                let out = C::from(-1e-4) / (C::from(1. / 4700.) + y);
                let want = if name == "I(Vs)" { out * y } else { out };
                close(row[i], want.norm(), want.norm() * 1e-6);
                close(row[i + 1], want.arg().to_degrees(), 5e-5);
            }
        }
    }
}

#[test]
fn early_effect_and_parallel_area_preserve_mixed_branch_order() {
    use tiara_simulation::editable_netlist::DcTransfer;
    for devices in [
        "Q1 c b 0 np 2 m=2",
        "Q1 c b 0 np\nQ2 c b 0 np\nQ3 c b 0 np\nQ4 c b 0 np",
    ] {
        let text = format!(
            "test\nVC c 0 5\n{devices}\nVB b 0 .65\nD1 c c dx\n.model dx D\n.model np NPN(VAF=50 IS=1e-16)\n.dc VB .6 .65 .05\n.end"
        );
        let DcTransfer::Results(t) = compile(&text).unwrap().dc_transfer(None).unwrap() else {
            panic!()
        };
        let i = t.columns.iter().position(|v| v == "I(VC)").unwrap();
        for row in &t.rows {
            let vt = 1.380_649e-23 * 300.15 / 1.602_176_634e-19;
            let current = 4e-16 * (row[0] / vt).exp_m1() * (1. + (5. - row[0]) / 50.);
            close(row[i], -current, 5e-11);
        }
    }
}

fn run(deck: &str) -> tiara_simulation::simulator::Table {
    let tiara_simulation::editable_netlist::TransientRun::Results(t) = compile(deck)
        .and_then(|p| p.transient(None))
        .unwrap_or_else(|e| panic!("{e:?}"))
    else {
        panic!()
    };
    t
}

#[test]
fn substrate_ramp_tracks_independent_rc_solution() {
    let deck = "Substrate\nVin in 0 DC 0 PWL(0 0 1p 5 500n 5)\nRc in Out 10k\nQ1 out 0 0 0 amp 2\n.model amp NPN(SUBS=1 CJS=5p MJS=0)\n.tran 10n 500n 0 50p\n.end";
    let t = run(deck);
    assert_eq!(t.rows.len(), 51);
    for row in &t.rows[1..] {
        let tau = 100e-9;
        let ratio = 1e-12_f64 / tau;
        let fraction = (-((1e-12 - row[0]) / tau).exp()).mul_add(-(-ratio).exp_m1() / ratio, 1.);
        close(row[2], 5. * fraction, 5e-4);
    }
}

#[test]
fn signed_ic_seeds_be_and_bc_and_preserves_intrinsic_storage() {
    for (family, sign) in [("NPN", 1.), ("PNP", -1.)] {
        let deck = format!(
            "UIC\nRb b 0 1k\nRc c 0 1k\nQ1 c b 0 amp IC={},{}\n.model amp {family}(CJE=1p CJC=1p MJE=0 MJC=0)\n.tran 1n 4n UIC\n.end",
            -sign,
            2. * sign
        );
        let t = run(&deck);
        close(t.rows[0][1], -sign, 1e-11);
        close(t.rows[0][2], 2. * sign, 1e-11);
        for pair in t.rows.windows(2) {
            let emitter_change = pair[1][1] - pair[0][1];
            let collector_change = emitter_change - (pair[1][2] - pair[0][2]);
            close(emitter_change + collector_change, -pair[1][1], 1e-7);
            close(collector_change, pair[1][2], 1e-7);
        }
        let dc = run(&deck.replace(" UIC", ""));
        close(dc.rows[0][1], 0., 1e-12);
    }
}

#[test]
fn series_resistance_holds_charge_at_edges_and_restarts_integration() {
    use tiara_circuit::schematic_file::{TransientIntegration, TransientIntegrationMethod};
    use tiara_simulation::analysis_request::TransientSettings;
    let base = "Jump\nV1 b 0 DC 0 PULSE(0 -1 1n 0 0 50n 100n)\nQ1 0 b 0 amp\n.model amp NPN(RB=2k CJE=1p MJE=0)\n";
    let deck = format!("{base}.tran 1n 10n\n.end");
    let t = run(&deck);
    close(t.rows[1][2], 0.0005, 1e-12);
    for pair in t.rows[1..].windows(2) {
        close(pair[1][2], pair[0][2] * 2. / 3., 2e-12);
    }
    for method in [
        TransientIntegrationMethod::Trapezoidal,
        TransientIntegrationMethod::Gear,
    ] {
        let fields = TransientSettings {
            end_display: "10n".into(),
            integration: Some(TransientIntegration { method, order: 2 }),
            ..Default::default()
        };
        let tiara_simulation::editable_netlist::TransientRun::Results(t) =
            compile(&format!("{base}.end"))
                .unwrap()
                .transient(Some(&fields))
                .unwrap()
        else {
            panic!()
        };
        close(t.rows.last().unwrap()[2], 0.0005 * (-4.5_f64).exp(), 2e-9);
    }
}

#[test]
fn mixed_models_preserve_nonzero_bias_and_delay() {
    let deck = "Bias\nVc c 0 5\nVb b 0 .65\nQ1 c b 0 amp\nM1 c b 0 0 n\nJ1 c 0 0 j\nD1 0 c clip\n.model clip D(CJO=1p)\n.model n NMOS(VTO=1 CGSO=1n)\n.model j NJF(CGS=1p)\n.model amp NPN(RB=20 RC=1 RE=1 CJE=2p CJC=3p XCJC=.4 TF=1n TR=4n PTF=30 CJS=4p)\n.tran 1n 8n\n.end";
    let t = run(deck);
    assert!(t.columns.iter().all(|c| !c.contains('#')));
    for row in &t.rows[1..] {
        for (&a, &b) in row[1..].iter().zip(&t.rows[0][1..]) {
            close(a, b, 1e-11);
        }
    }
}

// With no Early effect, roll-off or depletion storage, Qf is the
// transport current times TF adjusted for collector bias.
fn forward_charge(base: f64, collector: f64, xtf: f64) -> f64 {
    let thermal = 1.380_649e-23 * 300.15 / 1.602_176_634e-19;
    let forward = 1e-16 * (base / thermal).exp_m1();
    1e-9 * forward * xtf.mul_add(((base - collector) / 1.44).exp(), 1.)
}

#[test]
fn collector_edge_conserves_forward_charge_on_fixed_and_adaptive_grids() {
    for (family, sign) in [("NPN", 1.), ("PNP", -1.)] {
        for grid in [".5n", "0"] {
            for xtf in [0., 2.] {
                let deck = format!(
                    "Transit charge\nVbias a 0 {}\nO1 a 0 b 0 cab\n.model cab LTRA(R=50 L=250n C=100p LEN=1)\nVc c 0 DC {sign} PULSE({sign} {} 1n 0 0 10n 20n)\nQ1 c b 0 amp\n.model amp {family}(IS=1e-16 TF=1n XTF={xtf} VTF=1)\n.tran {grid} 2n 0 .1n\n.end",
                    0.6 * sign,
                    2. * sign
                );
                let t = run(&deck);
                let k = t
                    .rows
                    .iter()
                    .position(|row| (row[0] - 1e-9).abs() < 1e-22)
                    .unwrap();
                let base = t.column("V(b)").unwrap();
                let old = sign * base[0];
                let new = sign * base[k];
                close(sign * t.column("V(c)").unwrap()[k], 2., 1e-12);
                close(
                    forward_charge(new, 2., xtf) / forward_charge(old, 1., xtf),
                    1.,
                    1e-9,
                );
                if xtf == 0. {
                    close(new, old, 1e-12);
                } else {
                    assert!(new > old + 0.009 && new < old + 0.010);
                }
            }
        }
    }
}

#[test]
fn internal_base_resistance_allows_charge_to_hold_under_an_ideal_drive() {
    for (family, sign) in [("NPN", 1.), ("PNP", -1.)] {
        let deck = format!(
            "Behind RB\nVb b 0 {}\nVc c 0 DC {sign} PULSE({sign} {} 1n 0 0 10n 20n)\nQ1 c b 0 amp\n.model amp {family}(RB=100 IS=1e-16 TF=1n XTF=2 VTF=1)\n.tran .5n 2n 0 .1n\n.end",
            0.6 * sign,
            2. * sign
        );
        let t = run(&deck);
        let source = t.column("I(Vb)").unwrap();
        let intrinsic = |i| (100_f64 * sign).mul_add(i, 0.6);
        let before = forward_charge(intrinsic(source[0]), 1., 2.);
        let after = forward_charge(intrinsic(source[2]), 2., 2.);
        close(after / before, 1., 1e-9);
        assert!(source[2] * sign > 0.);
    }
}

#[test]
fn a_redundant_voltage_hold_cannot_silently_discard_forward_charge() {
    for base in [
        "Vb b 0 .6",
        "Vb b 0 .6\nD1 b 0 clip\n.model clip D(CJO=10p)",
    ] {
        let deck = format!(
            "Dependent holds\n{base}\nVc c 0 DC 1 PULSE(1 2 1n 0 0 10n 20n)\nQ1 c b 0 amp\n.model amp NPN(IS=1e-16 TF=1n XTF=2 VTF=1)\n.tran .5n 2n 0 .1n\n.end"
        );
        let problem = compile(&deck).unwrap().transient(None).unwrap_err();
        assert!(problem.message.contains("BE charge"), "{problem:?}");
        let uncoupled = deck.replace("XTF=2", "XTF=0");
        let t = run(&uncoupled);
        let base = t.column("V(b)").unwrap();
        close(base[0], base[2], 1e-12);
    }
}

#[test]
fn first_interval_after_collector_step_balances_base_current() {
    // At 2 ns the collector step changes the transit time. The following
    // Euler step must start with the pre-edge charge. A new charge inferred
    // from the old voltage and the new bias would cause a current spike.
    let deck = "Euler restart\nVb in 0 .75\nRb in b 10k\nVc c 0 DC 1 PULSE(1 2 2n 0 0 10n 20n)\nQ1 c b 0 amp\n.model amp NPN(IS=1e-16 BF=100 BR=1 TF=1n XTF=2 VTF=1)\n.options GMIN=0\n.tran 1n 4n\n.end";
    let t = run(deck);
    let b = t.column("V(b)").unwrap();
    let thermal = 1.380_649e-23 * 300.15 / 1.602_176_634e-19;
    let transport = |v: f64| 1e-16 * (v / thermal).exp_m1();
    let static_base = transport(b[3]) / 100. + transport(b[3] - 2.);
    let displacement = (forward_charge(b[3], 2., 2.) - forward_charge(b[1], 1., 2.)) / 1e-9;
    close((0.75 - b[3]) / 1e4, static_base + displacement, 1e-12);
    close(t.column("I(Vb)").unwrap()[2], (b[2] - 0.75) / 1e4, 1e-13);
}

// Charge stored at the base node: the TF charge of each transistor plus the
// shunt capacitor. In mirrored (PNP) coordinates, every term keeps its sign.
fn node_charge(base: f64, collector: f64, xtf: &[f64], farads: f64) -> f64 {
    let stored: f64 = xtf
        .iter()
        .map(|&x| forward_charge(base, collector, x))
        .sum();
    farads.mul_add(base, stored)
}

#[test]
fn collector_edge_redistributes_charge_across_parallel_base_storage() {
    for (family, sign) in [("NPN", 1.), ("PNP", -1.)] {
        for (shunt, farads, xtf) in [
            ("C1 b 0 100f", 1e-13, &[2.][..]),
            ("C1 0 b 100f", 1e-13, &[2.][..]),
            ("Q2 c b 0 peer", 0., &[2., 0.][..]),
        ] {
            for grid in [".5n", "0"] {
                for swapped in [false, true] {
                    let q1 = "Q1 c b 0 amp";
                    let (first, second) = if swapped { (q1, shunt) } else { (shunt, q1) };
                    let deck = format!(
                        "Shared BE\nVb in 0 {}\nRb in b 100\n{first}\n{second}\nVc c 0 DC {sign} PULSE({sign} {} 1n 0 0 10n 20n)\n.model amp {family}(IS=1e-16 TF=1n XTF=2 VTF=1)\n.model peer {family}(IS=1e-16 TF=1n XTF=0 VTF=1)\n.tran {grid} 2n 0 .1n\n.end",
                        0.6 * sign,
                        2. * sign
                    );
                    let t = run(&deck);
                    let k = t
                        .rows
                        .iter()
                        .position(|r| (r[0] - 1e-9).abs() < 1e-22)
                        .unwrap();
                    let b = t.column("V(b)").unwrap();
                    let (old, new) = (sign * b[0], sign * b[k]);
                    let before = node_charge(old, 1., xtf, farads);
                    close(node_charge(new, 2., xtf, farads), before, 1e-9 * before);
                    // The collector step lowers Qf at a fixed VBE, so VBE rises.
                    assert!(new > old, "{deck}");
                    // Rb carries no impulse: its current follows the new node voltage.
                    close(
                        t.column("I(Vb)").unwrap()[k],
                        0.6_f64.mul_add(-sign, b[k]) / 100.,
                        1e-12,
                    );
                }
            }
        }
    }
}

#[test]
fn collector_resistor_preserves_shared_charge_at_the_supply_step() {
    for (family, sign) in [("NPN", 1.), ("PNP", -1.)] {
        for grid in [".5n", "0"] {
            let deck = format!(
                "Loaded collector\nVb in 0 {}\nRb in b 1k\nC1 b 0 100f\nQ1 c b 0 amp\nRc supply c 15k\nVc supply 0 DC {sign} PULSE({sign} {} 1n 0 0 10n 20n)\n.model amp {family}(IS=1e-16 BF=100 BR=1 TF=1n XTF=2 VTF=1)\n.options GMIN=0\n.tran {grid} 2n 0 .1n\n.end",
                0.6 * sign,
                2. * sign
            );
            let t = run(&deck);
            let k = t
                .rows
                .iter()
                .position(|row| (row[0] - 1e-9).abs() < 1e-22)
                .unwrap();
            let base = t.column("V(b)").unwrap();
            let collector = t.column("V(c)").unwrap();
            let stored = |i: usize| node_charge(sign * base[i], sign * collector[i], &[2.], 1e-13);
            close(stored(k), stored(0), 1e-9 * stored(0));
            let b = sign * base[k];
            assert!(b > sign * base[0]);
            // Both junctions see the actual collector voltage after the resistor drop.
            let vt = 1.380_649e-23 * 300.15 / 1.602_176_634e-19;
            let c = sign * collector[k];
            let current = 1e-16_f64.mul_add((b / vt).exp_m1(), -2e-16 * ((b - c) / vt).exp_m1());
            close((2. - c) / 15_000., current, 1e-12);
            close(-sign * t.column("I(Vc)").unwrap()[k], current, 1e-12);
        }
    }
}

#[test]
fn ideal_base_source_with_a_shunt_still_refuses_the_charge_jump() {
    for (family, sign) in [("NPN", 1.), ("PNP", -1.)] {
        let deck = format!(
            "Held\nVb b 0 {}\nC1 b 0 100f\nVc c 0 DC {sign} PULSE({sign} {} 1n 0 0 10n 20n)\nQ1 c b 0 amp\n.model amp {family}(IS=1e-16 TF=1n XTF=2 VTF=1)\n.tran .5n 2n 0 .1n\n.end",
            0.6 * sign,
            2. * sign
        );
        let problem = compile(&deck).unwrap().transient(None).unwrap_err();
        assert!(problem.message.contains("BE charge"), "{problem:?}");
    }
}

#[test]
fn first_step_after_shared_redistribution_starts_from_the_edge_charge() {
    // The Euler step after 2 ns must start from the conserved total charge
    // (Qf + C·V). Restarting from the old capacitor voltage, or from Qf
    // alone, would leave a current spike at b.
    for (family, sign) in [("NPN", 1.), ("PNP", -1.)] {
        let deck = format!(
            "Shared restart\nVb in 0 {}\nRb in b 10k\nC1 b 0 100f\nVc c 0 DC {sign} PULSE({sign} {} 2n 0 0 10n 20n)\nQ1 c b 0 amp\n.model amp {family}(IS=1e-16 BF=100 BR=1 TF=1n XTF=2 VTF=1)\n.options GMIN=0\n.tran 1n 4n\n.end",
            0.75 * sign,
            2. * sign
        );
        let t = run(&deck);
        let b: Vec<f64> = t.column("V(b)").unwrap().iter().map(|v| sign * v).collect();
        let held = node_charge(b[1], 1., &[2.], 1e-13);
        close(node_charge(b[2], 2., &[2.], 1e-13), held, 1e-9 * held);
        let thermal = 1.380_649e-23 * 300.15 / 1.602_176_634e-19;
        let transport = |v: f64| 1e-16 * (v / thermal).exp_m1();
        let static_base = transport(b[3]) / 100. + transport(b[3] - 2.);
        let displacement = (node_charge(b[3], 2., &[2.], 1e-13) - held) / 1e-9;
        close((0.75 - b[3]) / 1e4, static_base + displacement, 1e-12);
    }
}

#[test]
fn depletion_only_peer_takes_charge_above_the_forward_knee() {
    // At 0.6 V the depletion C(V) is the linear continuation from
    // FC * VJE. Its integral over the step is exactly C(midpoint) * dV.
    for (family, sign) in [("NPN", 1.), ("PNP", -1.)] {
        let deck = format!(
            "Shared depletion\nVb in 0 {}\nRb in b 100\nQ2 c b 0 peer\n.model peer {family}(CJE=10p)\nVc c 0 DC {sign} PULSE({sign} {} 1n 0 0 10n 20n)\nQ1 c b 0 amp\n.model amp {family}(IS=1e-16 TF=1n XTF=2 VTF=1)\n.tran .5n 2n 0 .1n\n.end",
            0.6 * sign,
            2. * sign
        );
        let t = run(&deck);
        let b = t.column("V(b)").unwrap();
        let (a, z) = (sign * b[0], sign * b[2]);
        assert!(z > a && a > 0.375);
        let cap = 10e-12 * 0.33_f64.exp2() * 0.33_f64.mul_add((a.midpoint(z) - 0.375) / 0.375, 1.);
        close(
            cap * (z - a),
            forward_charge(a, 1., 2.) - forward_charge(z, 2., 2.),
            1e-25,
        );
    }
}

#[test]
fn diode_parallel_to_base_shares_the_step_unless_isolated_by_resistance() {
    for (family, sign, pins) in [("NPN", 1., "b 0"), ("PNP", -1., "0 b")] {
        for rs in [0., 50.] {
            for xtf in [0., 2.] {
                let deck = format!(
                    "Diode shunt\nVb in 0 {}\nRb in b 100\nD1 {pins} clip\n.model clip D(CJO=10p RS={rs})\nVc c 0 DC {sign} PULSE({sign} {} 1n 0 0 10n 20n)\nQ1 c b 0 amp\n.model amp {family}(IS=1e-16 TF=1n XTF={xtf} VTF=1)\n.tran .5n 2n 0 .1n\n.end",
                    0.6 * sign,
                    2. * sign
                );
                let t = run(&deck);
                let b = t.column("V(b)").unwrap();
                let (a, z) = (sign * b[0], sign * b[2]);
                assert!(a > 0.5 && z > 0.5);
                let transferred = forward_charge(a, 1., xtf) - forward_charge(z, 2., xtf);
                let shunt = if rs == 0. {
                    // For M=0.5, VJ=1 the capacitance above the 0.5 V
                    // knee is sqrt(2)*CJO*(1+V-0.5).
                    10e-12 * 2_f64.sqrt() * (0.5 + a.midpoint(z)) * (z - a)
                } else {
                    0.
                };
                close(transferred, shunt, 1e-25);
                if xtf == 0. {
                    close(a, z, 1e-12);
                } else {
                    assert!(z > a);
                }
            }
        }
    }
}

#[test]
fn mixed_storage_retries_reach_the_stop_after_a_falling_collector_step() {
    // Halving a rounded time difference five times used to leave a
    // 2.3e-24 s step at the stop, causing a spurious Newton failure.
    for (family, sign, pins) in [("NPN", 1., "b 0"), ("PNP", -1., "0 b")] {
        let deck = format!(
            "Mixed storage\nVb in 0 {}\nRb in b 100\nVc c 0 DC {start} PULSE({start} {sign} 1n 0 0 10n 20n)\nQ2 c b 0 m2\nD1 {pins} clip\nCx 0 b 100f\nQ1 c b 0 m1\n.model clip D(IS=1e-16 CJO=250f TT=1n)\n.model m1 {family}(IS=1e-16 TF=1n XTF=5 VTF=1)\n.model m2 {family}(IS=1e-16 TF=1n)\n.tran .5n 1.1n 0 .1n\n.end",
            0.5 * sign,
            start = 2. * sign
        );
        let t = run(&deck);
        let edge = t
            .rows
            .iter()
            .position(|row| (row[0] - 1e-9).abs() < 1e-22)
            .unwrap();
        let v = t.column("V(b)").unwrap();
        let (before, after, end) = (sign * v[0], sign * v[edge], sign * v.last().unwrap());
        assert!(after < end && end < before && before < 0.5);
        // TT and IS match the second transistor, so the diode adds
        // another copy of its diffusion charge plus the integral of
        // CJO/sqrt(1-V) below the knee.
        let charge = |b: f64, c| {
            500e-15_f64.mul_add(
                1. - (1. - b).sqrt(),
                node_charge(b, c, &[5., 0., 0.], 100e-15),
            )
        };
        close(charge(before, 2.), charge(after, 1.), 1e-25);
        close(t.rows.last().unwrap()[0], 1.1e-9, 1e-24);
    }
}
