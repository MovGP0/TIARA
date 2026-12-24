//! Recover terminal quantities from a bank of equal parallel components.
use std::f64::consts::TAU;
use tiara_simulation::editable_netlist::{DcTransfer, Diagnostic, TransientRun, compile};

const DECK: &str = r"Parallel passive components
Iprobe 0 rc DC 1m AC 1
Rbank rc 0 1k M=4
Cbank rc 0 1u IC=1
+ M = 4
Icoil 0 out DC 0 AC 1
Rload out 0 1
Vsense out coil 0
Lbank coil 0 1m m=4 IC=1
.op
.dc Iprobe 0 2m 1m
.ac lin 2 159.154943091895 318.30988618379
.noise V(rc) Iprobe DEC 10 1 1Meg
.tran 1u 2.5m 0 1u UIC
.end";

fn near(a: f64, b: f64, limit: f64) {
    assert!(
        (a - b).abs() <= limit,
        "{a:e} expected {b:e} within {limit:e}"
    );
}

#[test]
fn conductances_add_in_bias_and_ac_and_independent_powers_add_in_noise() -> Result<(), Diagnostic> {
    let program = compile(DECK)?;
    let c = &program.elements[2];
    assert_eq!(&DECK[c.arguments[1].clone()], "IC=1");
    assert_eq!(&DECK[c.arguments[2].clone()], "M");
    let nodes = program.dc_nodal_voltages()?;
    near(
        nodes.iter().find(|n| n.node == "rc").unwrap().volts,
        0.25,
        1e-12,
    );
    let DcTransfer::Results(t) = compile(DECK)?.dc_transfer(None)? else {
        panic!("missing DC result")
    };
    let rc = t.column("V(rc)").unwrap();
    assert_eq!(rc.len(), 3);
    for (got, want) in rc.into_iter().zip([0., 0.25, 0.5]) {
        near(got, want, 1e-12);
    }
    let ac = compile(DECK)?.ac_nodal_voltages(1000. / TAU)?;
    // AC test currents are 1 A. At 1000 rad/s the RC admittance
    // is (4 + 4j) mS, the RL admittance is (1 - 4j) S.
    for (name, re, im) in [("rc", 125., -125.), ("out", 1. / 17., 4. / 17.)] {
        let v = ac.iter().find(|v| v.node == name).unwrap();
        let phase = v.phase_degrees.to_radians();
        near(v.magnitude * phase.cos(), re, 1e-10);
        near(v.magnitude * phase.sin(), im, 1e-10);
    }
    let noise = compile(DECK)?.noise()?;
    let bank = noise
        .columns
        .iter()
        .position(|v| v == "Rbank thermal [V/√Hz]")
        .unwrap();
    assert_eq!(noise.rows.len(), 61);
    let current = (4.0_f64 * 4. * 1.380_649e-23 * 300.15 / 1000.).sqrt();
    for row in noise.rows {
        let z = 0.004_f64.hypot(TAU * row[0].unwrap() * 4e-6).recip();
        near(row[bank].unwrap() / (z * current), 1., 1e-10);
        near(row[2].unwrap() / current, 1., 1e-10);
    }
    Ok(())
}

#[test]
fn storage_uses_shared_voltage_and_total_initial_current() -> Result<(), Diagnostic> {
    let TransientRun::Results(t) = compile(DECK)?.transient(None)? else {
        panic!("missing transient")
    };
    let current = t.column("I(Vsense)").unwrap();
    let rc = t.column("V(rc)").unwrap();
    let load = t.column("V(out)").unwrap();
    assert_eq!(t.rows.len(), 2501);
    near(current[0], 1., 1e-12);
    near(rc[0], 1., 1e-12);
    for (i, row) in t.rows.iter().enumerate() {
        let time = row[0];
        near(rc[i], 0.75_f64.mul_add((-time / 1e-3).exp(), 0.25), 2e-4);
        near(current[i], (-time / 0.00025).exp(), 0.0008);
        near(current[i], -load[i], 1e-10);
    }
    // With four 1 mH coils each starting at 0.25 A, the energy is
    // 0.125 mJ. The one-ohm load dissipates essentially all of it.
    let energy = load
        .windows(2)
        .map(|p| 0.5e-6 * (p[0].mul_add(p[0], p[1].powi(2))))
        .sum::<f64>();
    near(energy, 4. * 0.5 * 1e-3 * 0.25 * 0.25, 3e-7);
    Ok(())
}

#[test]
fn a_separate_multiplied_coil_does_not_change_a_bound_winding_pair() -> Result<(), Diagnostic> {
    let text = "Extra coil\nK1 L1 L2 0.5\nI1 0 a AC 1\nL0 x 0 1m M=4\nL1 a 0 1m M=1\nL2 b 0 4m\nI2 0 x AC 1\n.end";
    let ac = compile(text)?.ac_nodal_voltages(1000. / TAU)?;
    for (name, want) in [("a", 1.), ("b", 1.), ("x", 0.25)] {
        near(
            ac.iter().find(|n| n.node == name).unwrap().magnitude,
            want,
            1e-12,
        );
    }
    Ok(())
}

#[test]
fn invalid_options_select_the_original_field() {
    for (card, token) in [
        ("R1 x 0 1k M=1\r\n+ m=2", "m"),
        ("L1 x 0 2m M=", "M="),
        ("C1 x 0 2u M=0", "0"),
        ("R1 x 0 1k M = -3", "-3"),
        ("R1 x 0 1k M 4", "M"),
        ("L1 x 0 1m M==4", "="),
        ("C1 x 0 1e300 M=1e20", "1e20"),
        ("L1 x 0 1e-300 M=1e99", "1e99"),
        ("C1 x 0 1m M=abc", "abc"),
        ("R1 x 0 2 M=2 IC=1", "IC=1"),
        ("L1 x 0 1m M=2\nL2 y 0 1m\nK1 l1 L2 .5", "l1"),
    ] {
        let deck = format!("µ source\r\n{card}\r\n.end");
        let err = compile(&deck).unwrap_err();
        assert_eq!(&deck[err.bytes], token, "{card} {}", err.message);
    }
}
