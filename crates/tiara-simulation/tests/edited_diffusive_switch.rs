//! Localized switches and singular drive edges in transient editor decks.
use std::f64::consts::PI;
use tiara_simulation::editable_netlist::{TransientRun, compile};
use tiara_simulation::simulator::Table;

const RC: &str = ".model rc LTRA(R=50 C=20n LEN=1)"; // tau = R C l^2 = 1 us
const LG: &str = ".model lg LTRA(L=50u G=20m LEN=1)"; // tau = L G l^2 = 1 us
fn near(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() <= tol, "{a} expected {b} within {tol}");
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
fn coincident_switch_and_drive_use_the_new_load_at_the_edge() {
    // At startup RC holds the voltage at zero while LG holds the current
    // at zero. Only the latter adds Rb in series with Rs and RON.
    for grid in [".5n 4n 0 .1n UIC", "0 4n 0 .1n UIC"] {
        for (line, resistance) in [
            (format!("O1 a 0 b 0 rc\n{RC}"), 51.),
            (format!("O1 a 0 b 0 lg\nVs b 0 0\n{LG}"), 101.),
        ] {
            let deck = format!(
                "Coincident\nVin in 0 PULSE(0 1 1n 0 0 1 2)\nRs in s 50\nS1 s a g 0 key\nRb a 0 50\n.model key SW(VT=1 RON=1 ROFF=1meg)\nVg g 0 PULSE(0 2 1n 0 0 1 2)\n{line}\n.tran {grid}\n.end"
            );
            let (t, missing) = detailed(&deck);
            assert!(missing.is_empty());
            let k = t
                .rows
                .iter()
                .position(|row| (row[0] - 1e-9).abs() < 1e-22)
                .unwrap();
            let current = t.column("I(Vin)").unwrap();
            assert!(current[..k].iter().all(|i| i.abs() < 1e-14));
            near(current[k], -1. / resistance, 1e-12);
        }
    }
}

#[test]
fn switched_termination_trips_at_both_hysteresis_thresholds() {
    for grid in ["100n 4u 0 75n", "0 4u 0 75n"] {
        for line in [
            format!("Vsrc in 0 1\nRs in a 50\nO1 a 0 b 0 rc\n{RC}"),
            format!("Iin 0 a 20m\nO1 a 0 b 0 lg\n{LG}"),
        ] {
            for gate in [
                "Vg g 0 PWL(0 0 2u 2 4u 0)\nS1 x 0 g 0 key\n.model key SW(VT=1 VH=.25 RON=50 ROFF=150)",
                "Igate 0 g PWL(0 0 2u 2m 4u 0)\nVgate g 0 0\nW1 x 0 Vgate key\n.model key CSW(IT=1m IH=.25m RON=50 ROFF=150)",
            ] {
                let deck = format!("Load\n{line}\nVm b x 0\n{gate}\n.tran {grid}\n.end");
                let (t, missing) = detailed(&deck);
                assert!(missing.is_empty());
                let voltage = t.column("V(b)").unwrap();
                let current = t.column("I(Vm)").unwrap();
                let mut seen = [false; 3];
                for (i, row) in t.rows.iter().enumerate() {
                    let time = row[0];
                    if (time - 1.25e-6).abs() < 1e-18 || (time - 3.25e-6).abs() < 1e-18 {
                        continue;
                    }
                    let interval = usize::from(time > 1.25e-6) + usize::from(time > 3.25e-6);
                    seen[interval] = true;
                    assert!(current[i] > 0.);
                    near(
                        voltage[i],
                        current[i] * if interval == 1 { 50. } else { 150. },
                        1e-10,
                    );
                }
                assert!(seen.into_iter().all(|x| x));
            }
        }
    }
}

const OPEN: &str = "Vstep a 0 DC 0 PULSE(0 1 250n 0 0 1u 4u)\nO1 a 0 b 0 rc";
const SHORT: &str = "Istep 0 a DC 0 PULSE(0 20m 250n 0 0 1u 4u)\nO1 a 0 b 0 lg\nVmeter b 0 0";

// Open RC voltage and shorted LG current have the same normalized step
// response. Eigenvalues follow from zero spatial derivative at the far end.
fn step(elapsed: f64) -> f64 {
    if elapsed <= 0. {
        return 0.;
    }
    let mut value = 1.;
    for j in 0..2500 {
        let k = (f64::from(j) + 0.5) * PI;
        let term = 2. * (-k * k * elapsed / 1e-6).exp() / k;
        value -= if j % 2 == 0 { term } else { -term };
        if term < 1e-17 {
            break;
        }
    }
    value
}

#[test]
fn finite_far_controls_survive_singular_near_steps() {
    for grid in ["125n 2u 0 100n", "0 2u 0 100n"] {
        for (line, gate, col, factor) in [
            (
                format!("{OPEN}\n{RC}"),
                "S1 out 0 b 0 key\n.model key SW(VT=.5 VH=.1 RON=50 ROFF=150)",
                "V(b)",
                1.,
            ),
            (
                format!("{SHORT}\n{LG}"),
                "W1 out 0 Vmeter key\n.model key CSW(IT=10m IH=2m RON=50 ROFF=150)",
                "I(Vmeter)",
                50.,
            ),
        ] {
            let deck =
                format!("Sense\n{line}\nVs rail 0 1\nR1 rail out 50\n{gate}\n.tran {grid}\n.end");
            let (t, missing) = detailed(&deck);
            assert_eq!(missing.len(), 2);
            near(missing[0], 0.25e-6, 1e-21);
            near(missing[1], 1.25e-6, 1e-21);
            let control = t.column(col).unwrap();
            let output = t.column("V(out)").unwrap();
            let mut on = false;
            let mut changes = 0;
            for (i, row) in t.rows.iter().enumerate() {
                let signal = step(row[0] - missing[0]) - step(row[0] - missing[1]);
                near(control[i] * factor, signal, 2e-10);
                if (!on && signal > 0.6) || (on && signal < 0.4) {
                    on = !on;
                    changes += 1;
                }
                near(output[i], if on { 0.5 } else { 0.75 }, 1e-12);
            }
            assert_eq!(changes, 2);
        }
    }
}

#[test]
fn singular_control_is_diagnosed_instead_of_sampling_a_placeholder() {
    for (line, gate) in [
        (
            format!("{OPEN}\n{RC}"),
            "W1 out 0 Vstep key\n.model key CSW(IT=10m RON=50 ROFF=150)",
        ),
        (
            format!("{SHORT}\n{LG}"),
            "S1 out 0 a 0 key\n.model key SW(VT=.5 RON=50 ROFF=150)",
        ),
    ] {
        let deck =
            format!("Guard\n{line}\nVs rail 0 1\nR1 rail out 50\n{gate}\n.tran 125n 2u\n.end");
        let err = compile(&deck).and_then(|p| p.transient(None)).unwrap_err();
        assert!(
            format!("{err:?}").contains("unbounded switch control"),
            "{err:?}"
        );
    }
}

#[test]
fn an_omitted_row_still_commits_switch_memory() {
    // At 250 ns the line current is unbounded, but the gate is finite.
    // It turns on then returns to the hold band before the next report.
    let deck = format!(
        "Memory\n{OPEN}\n{RC}\nVg g 0 PULSE(.5 1 250n 0 0 50n 4u)\nVs rail 0 1\nR1 rail out 50\nS1 out 0 g 0 key\n.model key SW(VT=.5 VH=.1 RON=50 ROFF=150)\n.tran 125n 2u 0 125n\n.end"
    );
    let (t, missing) = detailed(&deck);
    assert_eq!(missing.len(), 2);
    let output = t.column("V(out)").unwrap();
    let gate = t.column("V(g)").unwrap();
    for (i, row) in t.rows.iter().enumerate() {
        near(gate[i], 0.5, 1e-12);
        near(
            output[i],
            if row[0] < missing[0] { 0.75 } else { 0.5 },
            1e-12,
        );
    }
}
