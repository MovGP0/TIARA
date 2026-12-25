//! Verify current continuity and derivative KCL at transient startup.
use std::f64::consts::TAU;
use tiara_simulation::editable_netlist::{Diagnostic, TransientRun, compile};
use tiara_simulation::simulator::Table;
const RAMP: &str = r"Current-driven windings at startup
Ip 0 p PWL(0 0 1m 1)
Is 0 s PWL(0 0 1m 2)
Lp p 0 iron TEMP=67
Ls s 0 1m
K1 Lp Ls 0.25
.model iron L(IND=1.25663706127m TNOM=17 TC1=-2m)
.tran 10u 1m 0 1u UIC
.end";

fn run(text: &str) -> Result<Table, Diagnostic> {
    let TransientRun::Results(t) = compile(text)?.transient(None)? else {
        panic!("expected a table")
    };
    Ok(t)
}

fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a:e} expected {b:e}");
}

#[test]
fn both_winding_voltages_follow_signed_mutual_flux_from_the_first_row() -> Result<(), Diagnostic> {
    let primary = 1.256_637_061_27e-3 * 0.9;
    for coefficient in [-1., -0.25, 0., 0.25, 1.] {
        let text = RAMP.replace("Ls 0.25", &format!("Ls {coefficient}"));
        let mutual = coefficient * (primary * 1e-3_f64).sqrt();
        let vp = primary.mul_add(1000., 2000. * mutual);
        let vs = mutual.mul_add(1000., 2.);
        for deck in [
            text.clone(),
            text.replace("iron TEMP=67", "1.130973355143m"),
        ] {
            let table = run(&deck)?;
            assert_eq!(table.rows.len(), 101);
            let p = table.column("V(p)").unwrap();
            let s = table.column("V(s)").unwrap();
            for v in p {
                near(v, vp);
            }
            for v in s {
                near(v, vs);
            }
        }
    }
    Ok(())
}

#[test]
fn parallel_ic_and_source_orientation_conserve_total_current() -> Result<(), Diagnostic> {
    for settings in ["10u 100u 0 1u", "0 100u"] {
        let text = format!(
            "Parallel\nI1 a 0 PWL(0 -1 1m -2)\nL1 a 0 1m IC=.4\nL2 0 a 3m IC=-.6\n.tran {settings} UIC\n.end"
        );
        let table = run(&text)?;
        for v in table.column("V(a)").unwrap() {
            near(v, 1000. * 0.001 * 0.003 / 0.004);
        }
    }
    Ok(())
}

#[test]
fn internal_voltage_differences_and_source_currents_survive_island_shift() -> Result<(), Diagnostic>
{
    for (element, drop) in [
        ("R1 a b 2", 2.),
        ("Vbias a b 3", 3.),
        ("C1 a b 1u IC=4", 4.),
    ] {
        let text = format!(
            "Island\nI1 0 a PWL(0 1 1m 2)\n{element}\nL1 b 0 2m IC=1\n.tran 10u 50u 0 1u UIC\n.end"
        );
        let t = run(&text)?;
        near(t.column("V(a)").unwrap()[0], drop + 2.);
        near(t.column("V(b)").unwrap()[0], 2.);
        if element.starts_with('V') {
            near(t.column("I(Vbias)").unwrap()[0], 1.);
        }
    }
    Ok(())
}

#[test]
fn floating_secondary_and_driven_primary_share_the_initial_flux_derivatives()
-> Result<(), Diagnostic> {
    let t = run("Mixed\nV1 a 0 2\nLp a 0 1m\nLs b 0 4m\nK1 Lp Ls .25\n.tran 1u 10u UIC\n.end")?;
    // Secondary current remains zero. M=0.5 mH and primary di/dt=2000 A/s.
    for value in t.column("V(b)").unwrap() {
        near(value, 1.);
    }
    Ok(())
}

#[test]
fn the_right_derivative_uses_the_authored_source_law() -> Result<(), Diagnostic> {
    for (wave, expected) in [
        ("PWL(0 0 1m 3 2m 0)", 3.),
        ("PULSE(0 2 0 1m 1m 1m 4m)", 2.),
        ("SIN(0 2 1k)", 2. * TAU),
        ("SIN(0 2 1k 1m)", 0.),
        ("EXP(0 2 0 1m 1m 1m)", 2.),
        ("SFFM(0 1 1k 2 500)", 2. * TAU),
        ("SFAM(0 1 1k 2 500)", TAU),
    ] {
        let t = run(&format!(
            "Wave\nI1 0 a {wave}\nL1 a 0 1m\n.tran 1u 5u UIC\n.end"
        ))?;
        near(t.column("V(a)").unwrap()[0], expected);
    }
    Ok(())
}

#[test]
fn off_grid_current_jumps_must_cancel_only_across_a_cutset() -> Result<(), Diagnostic> {
    let ramp = "I1 0 a PULSE(0 1 2.5u 0 0 10u 20u)";
    for coil in ["L1 a 0 1m", "L1 a 0 1m\nL2 b 0 2m\nK1 L1 L2 0.5"] {
        let text = format!("Jump\n{ramp}\n{coil}\n.tran 1u 5u UIC\n.end");
        let err = run(&text).err().unwrap();
        assert!(err.message.contains("Inconsistent held currents"));
        let balanced = text.replace(".tran", "I2 a 0 PULSE(0 1 2.5u 0 0 10u 20u)\n.tran");
        for v in run(&balanced)?.column("V(a)").unwrap() {
            near(v, 0.);
        }
        let loaded = text.replace(".tran", "Rpath a 0 1k\n.tran");
        assert!(run(&loaded)?.column("V(a)").unwrap()[3] > 0.);
    }
    Ok(())
}

#[test]
fn incompatible_currents_and_undetermined_offsets_stay_errors() {
    let text = "Invalid\nI1 0 a 1\nL1 a 0 1m IC=.5\n.tran 1u 10u UIC\n.end";
    let err = run(text).err().unwrap();
    assert!(
        err.message.contains("Inconsistent held currents"),
        "{}",
        err.message
    );
    for broken in [
        "L1 x y 1m\nR1 x y 1k\nI1 0 x 0",
        "L1 a 0 1m\nI1 0 b 0",
        "I1 0 a PULSE(0 1 2u 0 0 10u 20u)\nL1 a 0 1m",
    ] {
        assert!(run(&format!("Singular\n{broken}\n.tran 1u 10u UIC\n.end")).is_err());
    }
}

const CAB: &str = ".model cab LTRA(L=1u LEN=1)";
const RETURNS: &str = "Vra ra 0 2\nV1 b rb 0\nVrb rb 0 -3";
fn deck(source: &str, line: &str, rest: &str, tran: &str) -> String {
    format!("Direct\n{source} PWL(0 0 1u 1 4u 1)\n{line}\n{rest}\n{CAB}\n.tran {tran}\n.end")
}
// Both source directions, both line directions, shared and independent returns.
const LINE_CASES: [(&str, &str, f64); 4] = [
    ("O1 a 0 b 0 cab", "V1 b 0 0", 0.),
    ("O1 b 0 a 0 cab", "V1 b 0 0", 0.),
    ("O1 a ra b rb cab", RETURNS, 2.),
    ("O1 b rb a ra cab", RETURNS, 2.),
];

#[test]
fn ramp_voltage_obeys_both_port_polarities_from_the_first_sample() -> Result<(), Diagnostic> {
    for (source, sign) in [("I1 0 a", 1.), ("I1 a 0", -1.)] {
        for (line, rest, offset) in LINE_CASES {
            let t = run(&deck(source, line, rest, "10n 4u UIC"))?;
            let a = t.column("V(a)").unwrap();
            let load = t.column("I(V1)").unwrap();
            let dc = run(&deck(source, line, rest, "10n 4u"))?
                .column("V(a)")
                .unwrap();
            // The DC result starts at the bias. UIC takes the right
            // derivative at zero, L di/dt = 1 uH * 1 A/us = 1 V.
            near(dc[0], offset);
            assert_eq!(a.len(), 401);
            for (k, row) in t.rows.iter().enumerate() {
                near(a[k], offset + if k <= 100 { sign } else { 0. });
                near(load[k], sign * (row[0] / 1e-6).min(1.));
                if k > 0 {
                    near(dc[k], a[k]);
                }
            }
            if rest == RETURNS {
                for (i, j) in t.column("I(Vra)").unwrap().into_iter().zip(load) {
                    near(i, j);
                }
                for i in t.column("I(Vrb)").unwrap() {
                    near(i, 0.);
                }
            }
        }
    }
    Ok(())
}

// The bias holds 1 A in the line. A lone 2.5 us step cannot pass a winding
// current; a matched step cancels across the cutset and V(a) stays at R*i.
#[test]
fn source_jumps_at_a_held_current_must_cancel_across_the_cutset() -> Result<(), Diagnostic> {
    let pulse = "PULSE(0 1 2.5u 0 0 10u 20u)";
    for (bias, into, out, held) in [
        ("I0 0 a 1", "0 a", "a 0", 1.),
        ("I0 a 0 1", "a 0", "0 a", -1.),
    ] {
        for line in ["O1 a 0 b 0 cab", "O1 b 0 a 0 cab"] {
            let base = format!(
                "Held\n{bias}\nI1 {into} {pulse}\n{line}\nV1 b 0 0\n.model cab LTRA(R=1 L=2u LEN=2)\n.tran 1u 5u\n.end"
            );
            let err = run(&base).err().unwrap();
            assert!(
                err.message.contains("Inconsistent held currents"),
                "{}",
                err.message
            );
            let balanced = base.replace(".tran", &format!("I2 {out} {pulse}\n.tran"));
            for step in ["1u", ".5u"] {
                let t = run(&balanced.replace(".tran 1u", &format!(".tran {step}")))?;
                for (v, i) in t
                    .column("V(a)")
                    .unwrap()
                    .into_iter()
                    .zip(t.column("I(V1)").unwrap())
                {
                    near(v, 2. * held);
                    near(i, held);
                }
            }
        }
    }
    Ok(())
}

// Under UIC the line starts at 0 A, so a source already at 1 A breaks KCL.
#[test]
fn incompatible_initial_currents_stay_errors() {
    for (line, rest, _) in LINE_CASES {
        for source in ["I1 0 a 1", "I1 a 0 1"] {
            let text = format!("Bad\n{source}\n{line}\n{rest}\n{CAB}\n.tran 10n 1u UIC\n.end");
            let err = run(&text).err().unwrap();
            assert!(
                err.message.contains("Inconsistent held currents"),
                "{}",
                err.message
            );
        }
    }
}

#[test]
fn cascaded_line_and_coil_keep_separate_voltage_drops_on_an_adaptive_grid() -> Result<(), Diagnostic>
{
    let text = "Cascade\nI1 0 a PWL(0 0 1u 1 4u 1)\nY1 a 0 b 0 cab LEN=2\n.model cab TXL(R=1 L=1u LENGTH=7)\nL2 b c 3u\nO2 c 0 d 0 tail\n.model tail LTRA(R=3 L=4u LEN=1)\nR1 d 0 10\n.tran 0 500n 0 50n UIC\n.end";
    let t = run(text)?;
    assert!(t.rows.len() > 2);
    for (node, resistance, voltage) in [
        ("a", 15., 9.),
        ("b", 13., 7.),
        ("c", 13., 4.),
        ("d", 10., 0.),
    ] {
        let series = t.column(&format!("V({node})")).unwrap();
        for (v, row) in series.into_iter().zip(&t.rows) {
            near(v, (row[0] / 1e-6).mul_add(resistance, voltage));
        }
    }
    Ok(())
}

#[test]
fn an_unreferenced_line_return_cannot_be_fixed_by_a_temporary_ground() {
    let text = "Floating\nI1 0 a PWL(0 0 1u 1)\nO1 a 0 b floating cab\n.model cab LTRA(L=1u LEN=1)\nR1 b floating 10\n.tran 1n 5n UIC\n.end";
    assert!(run(text).is_err());
}

#[test]
fn startup_keeps_delayed_wave_history_and_source_current_columns() -> Result<(), Diagnostic> {
    let text = "Mixed\nI1 0 a PWL(0 0 1u 1)\nO1 a 0 b 0 cab\n.model cab LTRA(L=1u LEN=1)\nV1 b 0 0\nV2 in 0 PULSE(0 2 50n 0 0 1u 2u)\nRs in send 50\nT1 send 0 receive 0 Z0=50 TD=100n\nRload receive 0 50\n.tran 10n 400n UIC\n.end";
    let t = run(text)?;
    let v = t.column("V(a)").unwrap();
    let load = t.column("V(receive)").unwrap();
    let ramp = t.column("I(V1)").unwrap();
    let pulse = t.column("I(V2)").unwrap();
    assert_eq!(v.len(), 41);
    for (i, row) in t.rows.iter().enumerate() {
        near(v[i], 1.);
        near(load[i], if i < 15 { 0. } else { 1. });
        near(ramp[i], row[0] / 1e-6);
        near(pulse[i], if i < 5 { 0. } else { -0.02 });
    }
    Ok(())
}
