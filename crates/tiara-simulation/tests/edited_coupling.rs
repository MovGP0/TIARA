//! Linear magnetic coupling in editable decks.
use std::f64::consts::TAU;
use tiara_simulation::editable_netlist::{AcTransfer, TransientRun, compile};

fn close(value: f64, want: f64) {
    assert!((value - want).abs() < 1e-8, "{value} vs {want}");
}

#[test]
fn forward_three_winding_group_uses_first_terminal_dots() {
    let source = "µ deck\r\nK1 lp,LS,\r\n+ Lt -.5\r\nIp 0 a DC 1 AC 1\r\nLp a 0 1m\r\nLs b 0 4m\r\nLt 0 c 9m\r\n.op\r\n.end";
    let p = compile(source).unwrap();
    assert_eq!(p.elements.len(), 4);
    assert_eq!(p.netlist.lines[4], "K1 Lp Ls Lt -5e-1");
    assert!(
        compile(source)
            .unwrap()
            .dc_nodal_voltages()
            .unwrap()
            .iter()
            .all(|n| n.volts.abs() < 1e-12)
    );
    let out = p.ac_nodal_voltages(1000. / TAU).unwrap();
    for (node, v, phase) in [("a", 1., 90.), ("b", 1., -90.), ("c", 1.5, 90.)] {
        let n = out.iter().find(|n| n.node == node).unwrap();
        close(n.magnitude, v);
        close(n.phase_degrees, phase);
    }
}
#[test]
fn k_diagnostics_point_to_the_physical_token() {
    for (card, field) in [
        ("K1 L1", "K1"),
        ("K1 L1 l1 .3", "l1"),
        ("K1 L1,R1 .2", "R1"),
        ("K1 L2\n+ Lx .3", "Lx"),
        ("K1 L1,,L2 .3", ","),
        ("K1 L1 L2 -1.1", "-1.1"),
        ("K1 L1 L2 .3\nK2 L2 L1 .4", "K2"),
        ("K1 L1 L2 .3\nk1 L1 L3 .5", "k1"),
        ("K1 L1 L2 L3 -.6", "K1"),
        ("K1 L1 L2 0.9\nK2 L2 L3 0.9", "K1"),
    ] {
        let source = format!("µ source\n{card}\nL1 a 0 1m\nL2 b 0 4m\nL3 c 0 9m\nR1 a 0 1\n.end");
        let err = compile(&source).unwrap_err();
        assert_eq!(&source[err.bytes], field, "{source} {}", err.message);
    }
}
#[test]
fn reflected_resistance_and_loaded_ac_sweep() {
    let source =
        "Loaded\nIp 0 a AC 1\nLp a 0 1m\nLs b 0 4m\nK1 Lp Ls .5\nR1 b 0 4\n.ac lin 2 100 300\n.end";
    let p = compile(source)
        .unwrap()
        .ac_nodal_voltages(1000. / TAU)
        .unwrap();
    let input = p.iter().find(|n| n.node == "a").unwrap();
    close(
        input.magnitude * input.phase_degrees.to_radians().cos(),
        0.125,
    );
    close(
        input.magnitude * input.phase_degrees.to_radians().sin(),
        0.875,
    );
    let AcTransfer::Results { voltages, .. } = compile(source).unwrap().ac_transfer(None).unwrap()
    else {
        panic!()
    };
    let t = voltages.table;
    let col = t.columns.iter().position(|v| v == "V(b)").unwrap();
    assert!(t.rows.len() >= 2);
    for row in t.rows {
        let w = row[0] * TAU;
        close(row[col], w * 0.001 * 4. / 4_f64.hypot(w * 0.004));
    }
}
fn run(source: &str) -> tiara_simulation::simulator::Table {
    let TransientRun::Results(t) = compile(source)
        .and_then(|p| p.transient(None))
        .unwrap_or_else(|e| panic!("{e:?}"))
    else {
        panic!()
    };
    t
}
#[test]
fn ramp_keeps_neighbour_flux_after_capacitor_expansion() {
    let source = "Ramp\nIp 0 a PWL(0 0 10m 10)\nLp a 0 1m\nC1 x 0 1n\nR1 x 0 1k\nLs b 0 4m\nK1 Lp Ls -.5\n.tran 1m 5m 0 100u\n.end";
    let t = run(source);
    assert_eq!(t.rows.len(), 6);
    for (column, want) in [("V(a)", 1.), ("V(b)", -1.)] {
        for v in t.column(column).unwrap().into_iter().skip(1) {
            close(v, want);
        }
    }
}
#[test]
fn explicit_primary_ic_does_not_invent_secondary_voltage() {
    let t = run(
        "Steady state\nIp 0 a 1\nRp a 0 1\nRs b 0 4\nLp a 0 1m IC=1\nLs b 0 4m\nK1 Lp Ls 1\n.tran 1m 5m UIC\n.end",
    );
    for v in t.column("V(b)").unwrap() {
        close(v, 0.);
    }
}

const PARALLEL: &str = r"Parallel windings with a resistive load
Ip 0 primary DC 0 AC 1 PWL(0 0 10m 10)
Lp primary 0 1m M=4
Ls secondary 0 4m M=2
K1 Lp Ls 0.125
Rload secondary 0 2
.ac lin 2 159.154943091895 318.30988618379
.tran 10u 5m 0 1u
.end";

#[test]
fn scaled_windings_keep_nominal_flux_and_balance_load_power() {
    for (m1, m2) in [(1., 1.), (4., 1.), (4., 2.), (4., 4.)] {
        for sign in [1., -1.] {
            let text = PARALLEL
                .replace("M=4", &format!("M={m1}"))
                .replace("M=2", &format!("M={m2}"))
                .replace("0.125", &format!("{}", sign * 0.125));
            let ac = compile(&text)
                .unwrap()
                .ac_nodal_voltages(1000. / TAU)
                .unwrap();
            let phasor = |name: &str| {
                let v = ac.iter().find(|v| v.node == name).unwrap();
                let (s, c) = v.phase_degrees.to_radians().sin_cos();
                (v.magnitude * c, v.magnitude * s)
            };
            let (pr, pi) = phasor("primary");
            let (sr, si) = phasor("secondary");
            // Unit current. Self reactances 1/m1 and 4/m2 ohms.
            // Mutual reactance ±0.25 ohms. The load current leaves the dot.
            let xm = sign * 0.25;
            close(sr, si * 2. / m2);
            close(si, xm - sr * 2. / m2);
            close(pr, xm * si / 2.);
            close(pi, 1. / m1 - xm * sr / 2.);
            close(pr / 2., sr.mul_add(sr, si * si) / 4.);
            let open = text.replace("Rload secondary 0 2\n", "");
            let v = compile(&open)
                .unwrap()
                .ac_nodal_voltages(1000. / TAU)
                .unwrap();
            let induced = v.iter().find(|v| v.node == "secondary").unwrap();
            close(induced.magnitude, 0.25);
            close(induced.phase_degrees, sign * 90.);
        }
    }
}

#[test]
fn parallel_ramp_loss_and_stored_energy_account_for_source_work() {
    let t = run(PARALLEL);
    let primary = t.column("V(primary)").unwrap();
    let secondary = t.column("V(secondary)").unwrap();
    assert_eq!(t.rows.len(), 501);
    let mut work = 0.;
    let mut previous_power = 0.;
    for i in 1..t.rows.len() {
        let time = t.rows[i][0];
        let ip = time * 1000.;
        let is = -secondary[i] / 2.;
        // Ls=2 mH, R=2 ohms. A 1000 A/s ramp induces 0.25 V open circuit.
        let expected = 0.25 * (1. - (-time / 0.001).exp());
        assert!((secondary[i] - expected).abs() < 5e-5);
        let power = primary[i].mul_add(ip, -2. * is * is);
        work = power
            .midpoint(previous_power)
            .mul_add(time - t.rows[i - 1][0], work);
        previous_power = power;
    }
    let i2 = -secondary.last().unwrap() / 2.;
    // Total energy = half the sum of currents times their linked flux.
    let phi1 = 0.00025 * (5. + i2);
    let phi2 = 0.002_f64.mul_add(i2, 0.00025 * 5.);
    let energy = 0.5 * 5_f64.mul_add(phi1, i2 * phi2);
    assert!((work - energy).abs() < 2e-8, "{work} vs {energy}");
}

#[test]
fn group_normalization_retains_every_pair_and_reserves_later_names() {
    let src = "Three windings\nKx L1 L2 L3 .125\nI1 0 a AC 1\nL1 a 0 1m M=4\nL2 b 0 4m M=1\nL3 c 0 9m M=4\nL4 d 0 1m\nkX_1 L1 L4 .1\n.end";
    let p = compile(src).unwrap();
    assert_eq!(
        &p.netlist.lines[5..],
        [
            "Kx L1 L2 2.5e-1",
            "Kx_2 L1 L3 5e-1",
            "Kx_3 L2 L3 2.5e-1",
            "kX_1 L1 L4 2e-1"
        ]
    );
    let reduced = format!("Reduced\n{}\n.end", p.netlist.lines.join("\n"));
    for text in [src, &reduced] {
        let ac = compile(text)
            .unwrap()
            .ac_nodal_voltages(1000. / TAU)
            .unwrap();
        for (node, v) in [("a", 0.25), ("b", 0.25), ("c", 0.375), ("d", 0.1)] {
            close(ac.iter().find(|n| n.node == node).unwrap().magnitude, v);
        }
    }
}

#[test]
fn parallel_groups_reject_negative_energy_but_allow_ideal_coupling() {
    // Three identical effective self-inductances. The equal-current mode
    // has eigenvalue 1 + 2 * (2 k), negative at k=-0.4 despite valid pairs.
    let src = "Core\nL1 a 0 1m M=2\nL2 b 0 1m M=2\nL3 c 0 1m M=2\nI1 0 a AC 1\nKgroup L1 L2 L3 -0.4\n.end";
    let err = compile(src).unwrap_err();
    assert_eq!(&src[err.bytes], "Kgroup");
    assert!(err.message.contains("negative magnetic energy"));
    for k in ["-0.25", "0.5"] {
        let deck = src.replace("-0.4", k);
        let ac = compile(&deck)
            .unwrap()
            .ac_nodal_voltages(1000. / TAU)
            .unwrap();
        close(
            ac.iter().find(|v| v.node == "b").unwrap().magnitude,
            k.parse::<f64>().unwrap().abs(),
        );
    }
    for k in ["-0.501", "0.501"] {
        let deck = src.replace("-0.4", k);
        let err = compile(&deck).unwrap_err();
        assert_eq!(&deck[err.bytes], k);
    }
}

#[test]
fn coupling_scale_can_be_representable_when_the_product_of_multipliers_is_not() {
    for (m, k, want) in [("1e200", "5e-201", 0.5), ("1e-200", "0.5", 5e-201)] {
        let text = format!("Scale\nL1 a 0 {m} M={m}\nL2 b 0 {m} M={m}\nK1 L1 L2 {k}\n.end");
        let p = compile(&text).unwrap();
        let actual = p.netlist.lines[2]
            .split_whitespace()
            .last()
            .unwrap()
            .parse::<f64>()
            .unwrap();
        close(actual / want, 1.);
    }
    let text = "Underflow\nL1 a 0 1e-200 M=1e-200\nL2 b 0 1e-200 M=1e-200\nK1 L1 L2 1e-180\n.end";
    let err = compile(text).unwrap_err();
    assert_eq!(&text[err.bytes], "1e-180");
}
