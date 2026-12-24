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
