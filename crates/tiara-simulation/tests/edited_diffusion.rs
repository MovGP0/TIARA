//! Diffusive cables in transient editor decks.
use std::f64::consts::PI;
use tiara_circuit::schematic_file::{TransientIntegration, TransientIntegrationMethod};
use tiara_simulation::analysis_request::{StartingPoint, TransientSettings};
use tiara_simulation::editable_netlist::{TransientRun, compile};
use tiara_simulation::simulator::Table;

const RC: &str = ".model rc LTRA(R=50 C=20n LEN=1)"; // tau = R C l^2 = 1 us
const LG: &str = ".model lg LTRA(L=50u G=20m LEN=1)"; // tau = L G l^2 = 1 us
const STEP: &str = "Vin in 0 PULSE(0 1 1n 0 0 1 2)\nRs in a 50";

fn run(deck: &str) -> Table {
    let TransientRun::Results(t) = compile(deck)
        .and_then(|p| p.transient(None))
        .unwrap_or_else(|e| panic!("{deck}\n{e:?}"))
    else {
        panic!("{deck}")
    };
    t
}

fn near(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() <= tol, "{a} expected {b} within {tol}");
}

/// RC has a 10 nF series capacitor. LG has a 25 µH parallel inductor.
fn decks(grid: &str) -> [(&'static str, String); 2] {
    [
        (
            "RC",
            format!("Charge\n{STEP}\nCs a c 10n\nO1 c 0 b 0 rc\n{RC}\n.tran {grid}\n.end"),
        ),
        (
            "LG",
            format!(
                "Flux\n{STEP}\nVm a x 0\nLp x 0 25u\nO1 a 0 b 0 lg\nVs b 0 0\n{LG}\n.tran {grid}\n.end"
            ),
        ),
    ]
}

fn edge_row(t: &Table) -> usize {
    t.rows
        .iter()
        .position(|r| (r[0] - 1e-9).abs() < 1e-22)
        .unwrap_or_else(|| panic!("missing edge at 1 ns"))
}

#[test]
fn source_resistance_keeps_the_startup_row_regular() {
    // At the edge the RC input impedance sqrt(R/sC) vanishes and Cs is a short,
    // so the whole step drops across Rs. The LG input impedance sqrt(sL/G) and
    // Lp are open, so no current flows. Both right limits are finite. Before
    // 4 ns the far end sees at most exp(-tau/4t) = exp(-62.5).
    for grid in [".5n 4n 0 .1n UIC", "1n 4n 0 .5n UIC"] {
        for (kind, deck) in decks(grid) {
            let t = run(&deck);
            let k = edge_row(&t);
            let (va, iv) = (t.column("V(a)").unwrap(), t.column("I(Vin)").unwrap());
            for i in 0..k {
                near(va[i], 0., 1e-15);
                near(iv[i], 0., 1e-15);
            }
            let (edge_v, edge_i, far) = match kind {
                "RC" => (0., -0.02, "V(b)"),
                _ => (1., 0., "I(Vs)"),
            };
            near(va[k], edge_v, 1e-12);
            near(iv[k], edge_i, 1e-14);
            for value in t.column(far).unwrap() {
                near(value, 0., 1e-12);
            }
        }
    }
}

fn detailed(deck: &str) -> (Table, Vec<f64>) {
    let (TransientRun::Results(t), missing) = compile(deck)
        .and_then(|p| p.transient_with_omissions(None))
        .unwrap_or_else(|e| panic!("{deck} {e:?}"))
    else {
        panic!()
    };
    (t, missing)
}

#[test]
fn ideal_voltage_on_an_open_line_skips_only_singular_jumps() {
    // At normalized time s, the deviation from DC is a sine series
    // with spatial eigenvalues (n+1/2) pi. Differentiate at the input
    // to get the current through the ideal source.
    let response = |s: f64| {
        let mut current = 0.;
        let mut far = 1.;
        for j in 0..2500 {
            let k = (f64::from(j) + 0.5) * PI;
            let term = 2. * (-k * k * s).exp();
            current += term;
            far -= if j % 2 == 0 { term / k } else { -term / k };
            if term < 1e-18 {
                break;
            }
        }
        (current / 50., far)
    };
    for grid in [".125u 2u", "0 2u"] {
        for line in [
            format!("O1 a 0 b 0 rc\n{RC}"),
            "Y1 a 0 b 0 wire LEN=1\n.model wire TXL(R=50 C=20n LENGTH=3)".to_owned(),
        ] {
            let deck =
                format!("Open\nVin a 0 DC 0 PULSE(0 1 .25u 0 0 1u 4u)\n{line}\n.tran {grid}\n.end");
            let (t, missing) = detailed(&deck);
            assert_eq!(missing.len(), 2, "{grid} {missing:?}");
            near(missing[0], 0.25e-6, 1e-21);
            near(missing[1], 1.25e-6, 1e-21);
            let va = t.column("V(a)").unwrap();
            let vb = t.column("V(b)").unwrap();
            let iv = t.column("I(Vin)").unwrap();
            for (j, row) in t.rows.iter().enumerate() {
                let at = row[0];
                assert!(!missing.contains(&at));
                let mut expected = (0., 0., 0.);
                for (&time, sign) in missing.iter().zip([1., -1.]) {
                    if at > time {
                        let (i, v) = response((at - time) / 1e-6);
                        expected.0 += sign;
                        expected.1 = f64::mul_add(sign, v, expected.1);
                        expected.2 = f64::mul_add(sign, -i, expected.2);
                    }
                }
                near(va[j], expected.0, 1e-11);
                near(vb[j], expected.1, 2e-10);
                near(iv[j], expected.2, 2e-10);
            }
            if grid.starts_with('.') {
                assert_eq!(t.rows.len(), 15);
            }
        }
    }
}

#[test]
fn singular_startup_shares_charge_and_flux() {
    // At steady state a 10 nF series capacitor and a 20 nF cable
    // carry equal charge. For the dual a 25 uH shunt and a 50 uH
    // cable share flux. Both give a 1:2 split.
    let rc = format!("Charge\nVin in 0 1\nCs in a 10n\nO1 a 0 b 0 rc\n{RC}");
    let lg = format!("Flux\nIin 0 a 20m\nLp a 0 25u\nO1 a 0 b 0 lg\nVs b 0 0\n{LG}");
    let trap = TransientIntegration {
        method: TransientIntegrationMethod::Trapezoidal,
        order: 2,
    };
    let gear = TransientIntegration {
        method: TransientIntegrationMethod::Gear,
        order: 6,
    };
    for integration in [None, Some(trap), Some(gear)] {
        let settings = TransientSettings {
            end_display: "4u".into(),
            starting_point: StartingPoint::ZeroInitialValues,
            integration,
            ..Default::default()
        };
        let trace = |deck: &str| {
            let (TransientRun::Results(t), missing) = compile(&format!("{deck}\n.end"))
                .unwrap()
                .transient_with_omissions(Some(&settings))
                .unwrap()
            else {
                panic!()
            };
            (t, missing)
        };
        let (volts, mv) = trace(&rc);
        let (amps, mi) = trace(&lg);
        let (parallel, missing) = trace(&rc.replace("Cs in a 10n", "C1 in a 7n\nC2 a in 3n"));
        assert_eq!(missing, mv);
        assert_eq!(parallel.rows.len(), volts.rows.len());
        for name in ["V(a)", "V(b)", "I(Vin)"] {
            for (a, b) in parallel
                .column(name)
                .unwrap()
                .into_iter()
                .zip(volts.column(name).unwrap())
            {
                near(a, b, 1e-8);
            }
        }
        assert_eq!(mv, vec![0.]);
        assert_eq!(mi, mv);
        assert_eq!(volts.rows.len(), 1000);
        assert_eq!(amps.rows.len(), 1000);
        let far = volts.column("V(b)").unwrap();
        let short = amps.column("I(Vs)").unwrap();
        for (&v, i) in far.iter().zip(short) {
            near(v, 50. * i, 1e-8);
        }
        // The slowest mode has decayed below 1 nV. The residual
        // charge mismatch must also be small on the first-order rule.
        near(far[999], 1. / 3., 2e-9);
        let source = volts.column("I(Vin)").unwrap();
        let shunt = amps.column("V(a)").unwrap();
        for (i, v) in source.iter().zip(shunt) {
            near(-50. * i, v, 1e-8);
        }
        let stored = 10e-9 * (1. - volts.column("V(a)").unwrap()[999]);
        near(stored, 20e-9 * far[999], 3e-17);
    }
}

#[test]
fn mixed_wave_and_diffusion_preserve_propagation_delay() {
    let deck = format!(
        "Cascade\nV1 in 0 DC 0 PULSE(0 1 0 0 0 2u 5u)\nRs in a 50\nT1 a 0 x 0 Z0=50 TD=125n\nO1 x 0 b 0 rc\n{RC}\n.tran 125n 1.125u 0 5n\n.end"
    );
    let (t, missing) = detailed(&deck);
    assert!(missing.is_empty());
    let vb = t.column("V(b)").unwrap();
    near(vb[1], 0., 1e-14);
    // Matched feeder presents a delayed 1 V step through 50 ohm.
    // Residues at k tan(k)=1 give this voltage one RC time later.
    near(vb[9], 0.466_140_599, 4e-5);
}

#[test]
fn lg_initial_step_and_rc_leakage_have_correct_scaling() {
    // At 1 us with total RG=1 the open RC far-end response is
    // sech(1) minus the decaying half-integer sine series.
    let mut far = 1_f64.cosh().recip();
    let mut drive = 1_f64.tanh();
    for j in 0..10 {
        let k = (f64::from(j) + 0.5) * PI;
        let rate = k.mul_add(k, 1.);
        let term = 2. * k / rate * (-rate).exp();
        far -= if j % 2 == 0 { term } else { -term };
        drive = k.mul_add(term, drive);
    }
    for grid in ["0 1u", "125n 1u", "125n 1u 250n 5n"] {
        let (rc, mv) = detailed(&format!(
            "RC\nVin a 0 1\nO1 a 0 b ref cab\nVref ref 0 3\n.model cab LTRA(R=25 G=10m C=10n LEN=2)\n.tran {grid} UIC\n.end"
        ));
        let (lg, mi) = detailed(&format!(
            "LG\nIin 0 a 20m\nY1 a 0 b 0 cab LEN=2\nVs b 0 0\n.model cab TXL(L=25u G=10m R=25 LENGTH=3)\n.tran {grid} UIC\n.end"
        ));
        assert_eq!(mv, mi);
        assert_eq!(mv.len(), usize::from(!grid.contains("250n")));
        let last = |t: &Table, name: &str| *t.column(name).unwrap().last().unwrap();
        near(last(&rc, "V(b)") - 3., far, 1e-12);
        near(last(&rc, "I(Vin)") * (-50.), drive, 1e-12);
        near(last(&lg, "I(Vs)") * 50., far, 1e-12);
        near(last(&lg, "V(a)"), drive, 1e-12);
    }
}

#[test]
fn finite_ramp_retains_every_report_and_its_charge_current() {
    let deck =
        format!("Ramp\nVin a 0 PWL(0 0 10n 1 50n 1)\nO1 a 0 b 0 rc\n{RC}\n.tran 1n 20n\n.end");
    let (t, missing) = detailed(&deck);
    assert!(missing.is_empty());
    assert_eq!(t.rows.len(), 21);
    // Integrate the early-time 1/sqrt(t) step current over 10 ns.
    // The first reflected image is suppressed by exp(-100).
    near(
        t.column("I(Vin)").unwrap()[10],
        -2. / (50. * (0.01 * PI).sqrt()),
        1e-10,
    );
}

#[test]
fn diode_junction_shares_charge_with_the_open_line_after_a_singular_launch() {
    // At M=0.5 and VJ=1 the reverse junction gives up
    // 2*CJO*(sqrt(2-V)-1). At equilibrium this is the cable's 20n*V.
    // With M=0 the same diode acts like a constant 10 nF capacitor.
    let trap = TransientIntegration {
        method: TransientIntegrationMethod::Trapezoidal,
        order: 2,
    };
    for (grading, target) in [(0., 1. / 3.), (0.5, (13_f64.sqrt() - 3.) / 2.)] {
        let deck = format!(
            "Charge sharing\nVin in 0 1\nD1 a in held\n.model held D(IS=1e-20 CJO=10n M={grading})\nO1 a 0 b 0 rc\n{RC}\n.end"
        );
        for integration in [None, Some(trap)] {
            let settings = TransientSettings {
                end_display: "4u".into(),
                starting_point: StartingPoint::ZeroInitialValues,
                integration,
                ..Default::default()
            };
            let (TransientRun::Results(t), missing) = compile(&deck)
                .unwrap()
                .transient_with_omissions(Some(&settings))
                .unwrap()
            else {
                panic!()
            };
            assert_eq!(missing, vec![0.]);
            assert_eq!(t.rows.len(), 1000);
            for name in ["V(a)", "V(b)"] {
                near(t.column(name).unwrap()[999], target, 2e-9);
            }
        }
    }
}

#[test]
fn direct_and_isolated_junctions_have_the_correct_finite_right_limits() {
    for (kind, model) in [("rc", RC), ("lg", LG)] {
        for rs in [0., 50.] {
            let deck = format!(
                "Shunt\n{STEP}\nO1 a 0 b 0 {kind}\n{model}\nD1 0 a held\n.model held D(IS=1e-20 CJO=10n RS={rs})\nRb b 0 50\n.tran .5n 4n 0 .1n\n.end"
            );
            let (t, missing) = detailed(&deck);
            assert!(missing.is_empty());
            let k = edge_row(&t);
            // The RC port holds voltage. LG holds current, so the source
            // sees the lead resistance in series with the held junction.
            let expected = if kind == "rc" { 0. } else { rs / (rs + 50.) };
            near(t.column("V(a)").unwrap()[k], expected, 1e-12);
            near(t.column("I(Vin)").unwrap()[k], (expected - 1.) / 50., 1e-14);
            near(t.column("V(b)").unwrap()[k], 0., 1e-12);
        }
    }
}

#[test]
fn ideal_pulse_with_diode_load_omits_only_the_two_unbounded_rows() {
    for card in [
        "D(IS=1e-20)",
        "D(IS=1e-20 CJO=1n)",
        "D(IS=1e-20 CJO=1n RS=10)",
    ] {
        let deck = format!(
            "Pulse\nVin a 0 DC 0 PULSE(0 1 .25u 0 0 1u 4u)\nO1 a 0 b 0 rc\n{RC}\nD1 0 b load\n.model load {card}\n.tran .125u 2u 0 10n\n.end"
        );
        let (t, missing) = detailed(&deck);
        assert_eq!(t.rows.len(), 15);
        assert_eq!(missing.len(), 2);
        near(missing[0], 0.25e-6, 1e-21);
        near(missing[1], 1.25e-6, 1e-21);
        let b = t.column("V(b)").unwrap();
        assert!(b[8] > 0.75 && b[14] < 0.35, "{card} {b:?}");
        assert!(b.iter().all(|v| (-1e-10..=1.).contains(v)));
    }
}

#[test]
fn an_ideal_source_cannot_step_a_directly_parallel_junction() {
    let deck = format!(
        "Pinned\nVin a 0 PULSE(0 1 1n 0 0 1 2)\nO1 a 0 b 0 rc\n{RC}\nD1 0 a held\n.model held D(IS=1e-20 CJO=1n)\n.tran .5n 4n 0 .1n\n.end"
    );
    let e = compile(&deck).unwrap().transient(None).unwrap_err();
    assert!(e.message.contains("diode junction voltage"), "{e:?}");
}
