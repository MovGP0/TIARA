//! Check local passive temperatures and geometry-independent scaling.
use std::f64::consts::TAU;
use tiara_simulation::editable_netlist::{Diagnostic, TransientRun, compile};
const HOT: &str = r"Parallel resistors at different temperatures
Iprobe 0 out DC 1m AC 1
Rhot out 0 1k TC1=1m TEMP=127
Rwarm out 0 2k TC2=1e-5 DTEMP=50
.op
.noise V(out) Iprobe DEC 10 1 1Meg
.end";
const K4: f64 = 4. * 1.380_649e-23;

fn near(a: f64, b: f64) {
    assert!((a / b - 1.).abs() < 1e-10, "{a:e} expected {b:e}");
}

#[test]
fn parallel_resistors_use_local_kelvin_and_adjusted_conductance() -> Result<(), Diagnostic> {
    for settings in [
        "TEMP=127",
        "dtemp=100",
        "TEMP=127 DTEMP=-40",
        "DTEMP=10\n+ temp = 127",
    ] {
        let text = HOT.replace("TEMP=127", settings);
        let program = compile(&text)?;
        let r = 1100. * 2050. / 3150.;
        let ac = compile(&text)?.ac_nodal_voltages(25.)?;
        near(ac[0].magnitude, r);
        let dc = compile(&text)?.dc_nodal_voltages()?;
        near(dc[0].volts, r * 1e-3);
        let noise = program.noise()?;
        assert_eq!(noise.rows.len(), 61);
        assert_eq!(noise.columns[5], "Rhot thermal [V/√Hz]");
        assert_eq!(noise.columns[6], "Rwarm thermal [V/√Hz]");
        let hot = K4 * 400.15 / 1100.;
        let warm = K4 * 350.15 / 2050.;
        for row in noise.rows {
            near(row[5].unwrap(), r * hot.sqrt());
            near(row[6].unwrap(), r * warm.sqrt());
            near(row[1].unwrap(), r * (hot + warm).sqrt());
            near(row[2].unwrap(), (hot + warm).sqrt());
        }
    }
    Ok(())
}

#[test]
fn ambient_and_hot_copies_share_the_same_nominal_value_but_not_noise() -> Result<(), Diagnostic> {
    let s = "Thermal\nI1 0 out 0\nR1 out 0 1k M=4 TEMP=127\nR2 out 0 1k SCALE=.25\n.noise V(out) I1 LIN 1 1 1\n.end";
    let p = compile(s)?.noise()?;
    near(p.rows[0][4].unwrap(), 125.);
    near(
        (p.rows[0][5].unwrap() / p.rows[0][6].unwrap()).powi(2),
        400.15 / 300.15,
    );
    Ok(())
}

#[test]
fn storage_coefficients_change_charge_and_flux_before_parallel_reduction() -> Result<(), Diagnostic>
{
    // Ceff = 1u * 1.5 * (1 + 50*0.002) * 2 = 3.3u
    // Leff = 10m * 2 * (1 - 100*0.001) / 3 = 6m
    let s = "Decay\nIc 0 c AC 1\nRc c 0 1k\nC1 c 0 1u IC=2 TC1=2m temp=77 scale=1.5 M=2\nIl 0 l AC 1\nRl l 0 2\nL1 l 0 10m SCALE=2 m=3 ic=1 dtemp=100 tc1=-1m\n.tran 10u 20m 0 1u UIC\n.end";
    let ac = compile(s)?.ac_nodal_voltages(1000. / TAU)?;
    let v = |name: &str| {
        ac.iter()
            .find(|n| n.node == name)
            .map_or(f64::NAN, |n| n.magnitude)
    };
    near(v("c"), 0.001_f64.hypot(0.0033).recip());
    near(v("l"), 0.5_f64.hypot(1. / 6.).recip());
    let TransientRun::Results(t) = compile(s)?.transient(None)? else {
        panic!("missing decay")
    };
    let cap = t.column("V(c)").unwrap();
    let coil = t.column("V(l)").unwrap();
    for (i, row) in t.rows.iter().enumerate() {
        assert!(((-2_f64).mul_add((-row[0] / 0.0033).exp(), cap[i])).abs() < 2e-4);
        assert!((2_f64.mul_add((-row[0] / 0.003).exp(), coil[i])).abs() < 2e-4);
    }
    for (samples, r, initial) in [(&cap, 1000., 0.5 * 3.3e-6 * 4.), (&coil, 2., 0.5 * 0.006)] {
        let energy = samples
            .windows(2)
            .map(|p| p[0].powi(2).midpoint(p[1].powi(2)) * 1e-5 / r)
            .sum::<f64>();
        assert!((energy / initial - 1.).abs() < 2e-4);
    }
    Ok(())
}

#[test]
fn instance_temperature_also_sets_mutual_inductance() -> Result<(), Diagnostic> {
    // 1mH * (1+0.1+0.15) * 3.2 = 4mH. M=4 reduces the
    // primary self-inductance only. k * sqrt(4m * 9m) = 1.5mH.
    let s = "Mutual\nIp 0 a AC 1\nLp a 0 1m TEMP=127 TC1=1m TC2=15u SCALE=3.2 M=4\nLs b 0 9m\nK1 Lp Ls .25\n.end";
    let ac = compile(s)?.ac_nodal_voltages(1000. / TAU)?;
    near(ac.iter().find(|v| v.node == "a").unwrap().magnitude, 1.);
    near(ac.iter().find(|v| v.node == "b").unwrap().magnitude, 1.5);
    Ok(())
}

#[test]
fn invalid_local_settings_select_their_source_range() {
    for (card, bad) in [
        ("R1 x 0 1k TEMP=-273.15", "-273.15"),
        ("L1 x 0 1m DTEMP=-301", "-301"),
        ("C1 x 0 1u SCALE=0", "0"),
        ("R1 x 0 1k TEMP=127 TC1=-20m", "-20m"),
        ("C1 x 0 1u TEMP=77 TC2=-0.01", "-0.01"),
        ("R1 x 0 1k TC1=1m\n+ tc1 = 2m", "tc1"),
        ("R1 x 0 1k TEMP=20 DTEMP=abc", "abc"),
        ("R1 x 0 1k TEMP=1e250 TC2=1", "1"),
        ("L1 x 0 1e200 scale=1e200", "1e200"),
    ] {
        let s = format!("Local\n{card}\n.end");
        let err = compile(&s).unwrap_err();
        assert_eq!(&s[err.bytes], bad, "{card} {}", err.message);
    }
}
