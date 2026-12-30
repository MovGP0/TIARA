//! TIARA-klgf.36. Compile and run local junction FET cards.
use tiara_simulation::editable_netlist::{AcTransfer, DcTransfer, compile};

#[test]
fn forward_binding_preserves_dgs_order_and_model_bytes() {
    let source = "JFET\nVD Out 0 2\nj1 out Gate 0 amp\nVG gate 0 -1\n.model Amp njf(VTO=-2 beta=100u\n+ LAMBDA=.02 Rd=70 Rs=45 IS=10f PB=1 CGS=2p CGD=1p FC=.5 B=.65)\n.end";
    let p = compile(source).unwrap();
    let j = &p.elements[1];
    assert_eq!(p.netlist.lines[1], "j1 Out Gate 0 Amp");
    assert_eq!(&source[j.nodes[0].bytes.clone()], "out");
    assert_eq!(&source[j.nodes[1].bytes.clone()], "Gate");
    assert_eq!(&source[j.model.as_ref().unwrap().bytes.clone()], "amp");
    assert!(p.netlist.lines[3].starts_with(".MODEL Amp NJF("));
    let model = &p.models[0];
    assert_eq!(model.parameters.len(), 11);
    assert!((model.parameters[1].value - 1e-4).abs() < 1e-18);
    assert_eq!(&source[model.parameters[8].bytes.clone()], "1p");
    let p = compile("test\nJ1 d g 0 rev\n.MODEL rev PJF\n.end").unwrap();
    assert_eq!(p.netlist.lines[1], ".MODEL rev PJF");
}

#[test]
fn model_and_device_errors_select_original_tokens() {
    for (cards, expected) in [
        ("J1 d g 0 unknown", "unknown"),
        ("J1 d g 0 local\n.model local d", "local"),
        ("D1 d 0 local\n.model local njf", "local"),
        ("J1 d g 0 local -2\n.model local pjf", "-2"),
        ("J1 d g\n.model local njf", "J1"),
        ("J1 d g 0 local\n.model local njf(rd=2 RD=4)", "RD"),
        ("J1 d g 0 local\n.model local pjf(fc=1)", "1"),
        ("J1 d g 0 local\n.model local njf(beta=-3u)", "-3u"),
        ("J1 d g 0 local\n.model local njf(pb=0)", "0"),
        ("J1 d g 0 local\n.model local njf(IS=0)", "0"),
        ("J1 d g 0 local\n.model local pjf(cgd=-4p)", "-4p"),
        (
            "J1 d g 0 local\n.model local njf(beta=1m\n+ TEMP=18)",
            "TEMP",
        ),
        ("J1 d g 0 local\n.model local njf(B=.6 PB=1 VTO=1)", "local"),
    ] {
        let text = format!("µ bias\r\n\t{cards}\r\n.end");
        let err = compile(&text).unwrap_err();
        assert_eq!(&text[err.bytes], expected, "{cards} {}", err.message);
    }
}

fn amplifier(sign: f64, analysis: &str) -> String {
    let family = if sign > 0. { "NJF" } else { "PJF" };
    format!(
        "Common source\nVdd Supply 0 DC {} AC 0\nRd supply Out 10k\nJ1 OUT gate 0 local\nVg Gate 0 DC {} AC 1\n.model Local {family}(VTO=-2 BETA=100u CGD=1p CGS=2p PB=1)\n{analysis}\n.end",
        5. * sign,
        -sign
    )
}

fn close(got: f64, want: f64, tol: f64) {
    assert!((got - want).abs() <= tol, "{got:e} expected {want:e}");
}

// Saturation current plus the reverse-biased gate-drain leakage and GMIN.
fn output(vg: f64, vdd: f64) -> f64 {
    let channel = 100e-6 * (vg + 2.).max(0.).powi(2);
    10_000_f64.mul_add(-1e-12_f64.mul_add(-vg, channel + 1e-14), vdd) / (1. + 1e-8)
}

#[test]
fn mirrored_stages_keep_dc_bias_and_nested_branch_polarities() {
    for sign in [1., -1.] {
        let analysis = format!(
            ".dc vg {} {} {} VDD {} {} {}",
            -2. * sign,
            -sign,
            0.5 * sign,
            5. * sign,
            6. * sign,
            sign
        );
        let text = amplifier(sign, &analysis);
        let dc = compile(&text).unwrap().dc_nodal_voltages().unwrap();
        close(
            dc.iter().find(|r| r.node == "Out").unwrap().volts,
            sign * output(-1., 5.),
            1e-10,
        );
        let DcTransfer::Results(t) = compile(&text).unwrap().dc_transfer(None).unwrap() else {
            panic!()
        };
        assert_eq!(t.rows.len(), 3);
        assert!(t.columns[2].starts_with("V(Out)"));
        assert!(t.columns[4].starts_with("I(Vdd)"));
        for (row, gate) in t.rows.iter().zip([-2., -1.5, -1.]) {
            close(row[0], sign * gate, 1e-12);
            for (group, supply) in row[1..].as_chunks::<5>().0.iter().zip([5., 6.]) {
                let want = output(gate, supply);
                close(group[1], sign * want, 1e-10);
                close(group[3], sign * (want - supply) / 1e4, 1e-13);
                close(
                    group[4],
                    sign * 2_f64.mul_add(-gate, want).mul_add(1e-12, 2e-14),
                    1e-15,
                );
            }
        }
    }
}

#[test]
fn mixed_diode_and_jfet_cards_keep_each_models_parameters() {
    let text = "Loaded\nV1 s 0 5\nR1 s d 10k\nJ1 D g 0 amp\nD1 d 0 clip\nVg g 0 -1\n.model amp NJF(beta=80u)\n.model clip D(IS=3p N=3)\n.end";
    let p = compile(text).unwrap().dc_nodal_voltages().unwrap();
    let d = p.iter().find(|r| r.node == "d").unwrap().volts;
    assert!(d > 1. && d < 2.);
    let vt = 1.380_649e-23 * 300.15 / 1.602_176_634e-19;
    let diode = 1e-12_f64.mul_add(d, 3e-12 * (d / (3. * vt)).exp_m1());
    close(
        (5. - d) / 1e4,
        1e-12_f64.mul_add(d + 1., diode + 80e-6 + 1e-14),
        1e-12,
    );
}

fn response(hz: f64) -> [tiara_spice::Complex64; 2] {
    use tiara_spice::Complex64 as C;
    let omega = std::f64::consts::TAU * hz;
    let reverse = 1. + output(-1., 5.);
    let vt = 1.380_649e-23 * 300.15 / 1.602_176_634e-19;
    let slope = |bias: f64| (1e-14_f64 / vt).mul_add((-bias / vt).exp(), 1e-12);
    let gd = C::new(slope(reverse), omega * 1e-12 / (1. + reverse).sqrt());
    let gs = C::new(slope(1.), omega * 2e-12 / 2_f64.sqrt());
    let gain = (gd - C::from(2e-4)) / (C::from(1e-4) + gd);
    // I(Vg) is the source current, opposite to the current entering the gate.
    [gain, -(gs + gd * (C::ONE - gain))]
}

#[test]
fn gate_current_includes_drain_motion_at_every_frequency() {
    for sign in [1., -1.] {
        let deck = amplifier(sign, ".ac lin 3 1meg 3meg");
        let p = compile(&deck).unwrap().ac_nodal_voltages(1e6).unwrap();
        let d = p.iter().find(|r| r.node == "Out").unwrap();
        let [h, _] = response(1e6);
        close(d.magnitude, h.re.hypot(h.im), 1e-9);
        close(d.phase_degrees, h.im.atan2(h.re).to_degrees(), 1e-9);
        let AcTransfer::Results {
            voltages,
            currents: Some(currents),
        } = compile(&deck).unwrap().ac_transfer(None).unwrap()
        else {
            panic!()
        };
        for (t, label, idx) in [
            (&voltages.table, "V(Out)", 0),
            (&currents.table, "I(Vg)", 1),
        ] {
            let col = t.columns.iter().position(|v| v == label).unwrap();
            assert!(t.rows.len() >= 3);
            for row in &t.rows {
                let v = response(row[0])[idx];
                close(row[col], v.re.hypot(v.im), 1e-10 * v.re.hypot(v.im));
                close(row[col + 1], v.im.atan2(v.re).to_degrees(), 1e-8);
            }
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

fn step_deck(sign: f64, tran: &str) -> String {
    let family = if sign > 0. { "NJF" } else { "PJF" };
    format!(
        "Gate step\nVd D 0 {}\nVin in 0 DC {} PWL(0 {} 1n {} 1u {})\nRg in G 10k\nJ1 d g 0 amp\n.model amp {family}(CGS=2p CGD=1p)\n{tran}\n.end",
        4. * sign,
        -sign,
        -sign,
        -0.5 * sign,
        -0.5 * sign
    )
}

#[test]
fn signed_junction_charge_obeys_euler_at_every_step_and_before_display() {
    for sign in [1., -1.] {
        let t = run(&step_deck(sign, ".tran 1n 50n"));
        assert_eq!(
            &t.columns[..6],
            ["time", "V(D)", "V(in)", "V(G)", "I(Vd)", "I(Vin)"]
        );
        let start = sign * t.rows[0][3];
        close(start, (-1. + 4.02e-8) / (1. + 2e-8), 1e-12);
        for rows in t.rows.windows(2) {
            let v0 = sign * rows[0][3];
            let v = sign * rows[1][3];
            let h = rows[1][0] - rows[0][0];
            let gs = 4e-12 * ((1. - v0).sqrt() - (1. - v).sqrt()) / h;
            let gd = 2e-12 * ((5. - v0).sqrt() - (5. - v).sqrt()) / h;
            let leakage = 1e-12_f64.mul_add(2_f64.mul_add(v, -4.), -2e-14);
            close((-0.5 - v) / 1e4, gs + gd + leakage, 2e-13);
            close(sign * rows[1][5], -(gs + gd + leakage), 2e-13);
            let id = 100e-6_f64.mul_add((v + 2.).powi(2), 1e-12_f64.mul_add(4. - v, 1e-14));
            close(sign * rows[1][4], gd - id, 2e-13);
        }
        let hidden = run(&step_deck(sign, ".tran 5n 50n 10n 1n"));
        for (r, expected) in hidden.rows.iter().zip(t.rows.iter().skip(10).step_by(5)) {
            close(r[3], expected[3], 1e-10);
        }
    }
}

#[test]
fn jump_holds_intrinsic_junctions_with_series_resistance_and_mixed_storage() {
    let deck = "Jump\nVin a 0 DC -1 PULSE(-1 -0.5 1n 0 0 10n 30n)\nRg a g 10k\nJ1 d g 0 amp\nVD d 0 4\nD1 g 0 clip\nC1 g 0 1p\n.model amp NJF(CGS=2p CGD=1p RD=70 RS=45)\n.model clip D(CJO=1p)\n.tran 1n 5n\n.end";
    let t = run(deck);
    assert_eq!(t.rows, run(deck).rows);
    assert_eq!(t.columns[2], "V(g)");
    close(t.rows[1][1], -0.5, 1e-13);
    close(t.rows[1][2], t.rows[0][2], 1e-10);
    assert!(t.rows[2][2] > t.rows[1][2]);
    assert!(t.rows[5][2] < -0.5);
}

#[test]
fn parallel_gate_storage_is_preserved_through_a_jump_and_adaptive_trials() {
    use tiara_circuit::schematic_file::{TransientIntegration, TransientIntegrationMethod};
    use tiara_simulation::analysis_request::TransientSettings;
    let deck = "Gates\nV1 a 0 DC -1 PULSE(-1 -0.5 1n 0 0 50n 100n)\nRg a g 10k\nJ1 0 g 0 amp\nJ2 0 g 0 amp\n.model amp NJF(CGS=2p CGD=1p)\n";
    let t = run(&format!("{deck}.tran 1n 12n\n.end"));
    let held = t.rows[0][2];
    close(t.rows[1][2], held, 1e-13);
    let next = t.rows[2][2];
    let charge = 12e-12 * ((1. - held).sqrt() - (1. - next).sqrt());
    let leakage = 4e-12_f64.mul_add(next, -4e-14);
    close((-0.5 - next) / 1e4, charge / 1e-9 + leakage, 1e-13);
    let adaptive = run(&format!("{deck}.tran 0 12n 2n 1n\n.end"));
    let last = adaptive.rows.last().unwrap();
    close(last[0], 12e-9, 1e-20);
    assert!(last[2] > next && last[2] < -0.5);
    // Each accepted adaptive interval satisfies backward Euler. Test the
    // discrete charge balance separately from the continuous solution.
    for pair in adaptive.rows.windows(2) {
        let v = pair[1][2];
        let dq = 12e-12 * ((1. - pair[0][2]).sqrt() - (1. - v).sqrt());
        close(
            dq / (pair[1][0] - pair[0][0]),
            (-0.5 - v) / 1e4 - 4e-12_f64.mul_add(v, -4e-14),
            2e-13,
        );
    }
    // With u=sqrt(1-v), Q=12pF*(1-u). Integrate du/(u²-a²)
    // for the 11 ns following the jump to obtain the exact final value.
    let g = 1e-4_f64 + 4e-12;
    let a = (1. - (-0.5e-4 + 4e-14) / g).sqrt();
    let u0 = (1. - held).sqrt();
    let ratio = (u0 - a) / (u0 + a) * (-2. * a * g * 11e-9 / 12e-12).exp();
    let u = a * (1. + ratio) / (1. - ratio);
    let exact = u.mul_add(-u, 1.);
    for method in [
        TransientIntegrationMethod::Trapezoidal,
        TransientIntegrationMethod::Gear,
    ] {
        let fields = TransientSettings {
            end_display: "12n".into(),
            integration: Some(TransientIntegration { method, order: 2 }),
            ..Default::default()
        };
        let tiara_simulation::editable_netlist::TransientRun::Results(table) =
            compile(&format!("{deck}.end"))
                .unwrap()
                .transient(Some(&fields))
                .unwrap()
        else {
            panic!()
        };
        close(table.rows.last().unwrap()[2], exact, 1e-7);
    }
}
