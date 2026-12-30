//! Physical port voltages of coupled lines, derived independently of the solver.
use num_complex::Complex64;
use std::f64::consts::TAU;
use tiara_simulation::editable_netlist::{TransientRun, compile};

// Equal source and load resistances leave the even and odd modes independent.
// The even mode sees L11+L12 = 480 nH and C11+C12 = 75 pF, giving
// Z = sqrt(L/C) = 80 ohms and delay = sqrt(LC) = 6 ns per unit.
// The odd mode sees 160 nH and 100 pF, hence 40 ohms and 4 ns per unit.
const PAIR: &str = r"One driven trace
Vin in 0 DC 0 AC 1 PULSE(0 1 1.125n 0 0 30n 60n)
Rs in a 50
Rq b 0 50
P1 a b 0 x y 0 Pair
Rx x 0 50
Ry y 0 50
.model pair CPL LENGTH=1
+ R=0 0 0
+ L=320n 160n 320n
+ G=0 0 0
+ C=87.5p -12.5p 87.5p
.tran .25n 20n 0 .2n
.end";

fn near(got: f64, expected: f64) {
    // Same absolute tolerance as the editor's ideal-line tests for a 1 V step.
    assert!(
        (got - expected).abs() < 2e-10,
        "got {got}, expected {expected}"
    );
}

fn wave(deck: &str) -> tiara_simulation::simulator::Table {
    let TransientRun::Results(table) = compile(deck)
        .and_then(|p| p.transient(None))
        .unwrap_or_else(|e| panic!("{e:?}"))
    else {
        panic!("missing transient result")
    };
    table
}

#[test]
fn dc_preserves_each_differential_voltage_across_separate_returns() {
    let deck = r"Independent returns
Vnear n 0 2
Vfar f 0 -3
Vin in n 1
Rs in a 25
Rq b n 50
P1 a b n x y f cable
Rx x f 75
Ry y f 50
.model cable CPL LENGTH=1 L=320n 160n 320n C=87.5p -12.5p 87.5p
.end";
    let nodes = compile(deck).unwrap().dc_nodal_voltages().unwrap();
    // With no series loss or leakage the DC drop is entirely in Rs and Rx.
    let divider = 75. / (25. + 75.);
    for (name, volts) in [
        ("a", 2. + divider),
        ("b", 2.),
        ("x", -3. + divider),
        ("y", -3.),
    ] {
        near(
            nodes.iter().find(|row| row.node == name).unwrap().volts,
            volts,
        );
    }
}

fn check_phasors(deck: &str, hz: f64, expected: [Complex64; 2]) {
    let nodes = compile(deck)
        .and_then(|p| p.ac_nodal_voltages(hz))
        .unwrap_or_else(|e| panic!("{e:?}"));
    for (name, phasor) in ["x", "y"].into_iter().zip(expected) {
        let node = nodes
            .iter()
            .find(|row| row.node == name)
            .unwrap_or_else(|| panic!("missing node {name}"));
        let value = Complex64::from_polar(node.magnitude, node.phase_degrees.to_radians());
        near(value.re, phasor.re);
        near(value.im, phasor.im);
    }
}

#[test]
fn ac_superposes_both_loaded_modes_with_the_instance_length() {
    for (suffix, length) in [("", 1.), (" LEN=.75", 0.75)] {
        let deck = PAIR.replace("0 Pair", &format!("0 Pair{suffix}"));
        for hz in [25e6, 125e6, 250e6] {
            // The lossless two-port ABCD matrix gives Vin / Vload =
            // 2 cos(theta) + j (Z/R + R/Z) sin(theta) for equal terminations R.
            let mode = |z: f64, delay: f64| {
                let (s, c) = (TAU * hz * length * delay).sin_cos();
                1_f64 / Complex64::new(2. * c, (z / 50. + 50. / z) * s)
            };
            let even = mode(80., 6e-9);
            let odd = mode(40., 4e-9);
            check_phasors(&deck, hz, [(even + odd) / 2., (even - odd) / 2.]);
        }
    }
}

#[test]
fn asymmetric_matched_pair_transports_nonorthogonal_voltage_modes() {
    let deck = r"Unequal traces
V1 a 0 DC 0 AC 1
V2 b 0 DC 0
P1 a b 0 x y 0 pair
Rx x 0 100
Ry y 0 50
Rxy x y 100
.model pair CPL LENGTH=1 L=500n 0 250n C=225p -175p 275p
.end";
    // Load admittance Y = [[2,-1],[-1,3]] / 100 S satisfies Y L Y = C.
    // A forward wave therefore sees no reflection and dV/dz = -j w L Y V.
    // L Y = [[10,-5],[-2.5,7.5]] ns has modes (1,1) and (1,-1/2)
    // with delays 5 and 12.5 ns. The drive (1,0) excites them in ratio 1:2.
    for hz in [10e6, 50e6, 100e6] {
        let fast = Complex64::from_polar(1. / 3., -TAU * hz * 5e-9);
        let slow = Complex64::from_polar(2. / 3., -TAU * hz * 12.5e-9);
        check_phasors(deck, hz, [fast + slow, fast - slow / 2.]);
    }
}

#[test]
fn near_and_far_crosstalk_include_reflections_at_both_ends() {
    let table = wave(PAIR);
    assert_eq!(table.rows.len(), 81);
    let [driven, quiet, through, coupled] =
        ["V(a)", "V(b)", "V(x)", "V(y)"].map(|name| table.column(name).unwrap());
    for (i, row) in table.rows.iter().enumerate() {
        // The drive is half even and half odd. At each end the returning
        // wave adds (1 + rho) times its amplitude to the terminal voltage,
        // then sends rho times its amplitude back across the line.
        let mode = |z: f64, delay: f64| {
            let rho = (50. - z) / (50. + z);
            let launched = 0.5 * z / (50. + z);
            let mut ports = [if row[0] >= 1.125e-9 { launched } else { 0. }, 0.];
            let mut incoming = launched;
            let mut at = 1.125e-9 + delay;
            // Even the fastest mode needs 21.125 ns for five flights.
            for end in [1, 0, 1, 0] {
                if at > row[0] {
                    break;
                }
                ports[end] = (1. + rho).mul_add(incoming, ports[end]);
                incoming *= rho;
                at += delay;
            }
            ports
        };
        let [ae, xe] = mode(80., 6e-9);
        let [ao, xo] = mode(40., 4e-9);
        near(driven[i], ae + ao);
        near(quiet[i], ae - ao);
        near(through[i], xe + xo);
        near(coupled[i], xe - xo);
    }
}

#[test]
fn adaptive_grid_lands_on_each_modal_front() {
    let deck = PAIR
        .replace("0 Pair", "0 Pair LEN=.875")
        .replace(".25n 20n 0 .2n", "0 7n");
    let table = wave(&deck);
    let y = table.column("V(y)").unwrap();
    let front = |z: f64| 0.5 * z / (50. + z) * 100. / (50. + z);
    let odd = -front(40.);
    for (delay, before, after) in [(4e-9, 0., odd), (6e-9, odd, odd + front(80.))] {
        let arrival = 0.875_f64.mul_add(delay, 1.125e-9);
        let k = table
            .rows
            .iter()
            .position(|row| (row[0] - arrival).abs() < 1e-21)
            .unwrap();
        assert!(k > 0);
        near(y[k - 1], before);
        near(y[k], after);
    }
}

#[test]
fn three_uncoupled_conductors_keep_distinct_delays_and_a_quiet_middle_trace() {
    let deck = r"Three independently matched lines
Vin in 0 PULSE(0 1 1.125n 0 0 20n 40n)
Ra in a 50
Rb b 0 60
Rc in c 80
P1 a b c 0 x y z 0 bundle
Rx x 0 50
Ry y 0 60
Rz z 0 80
.model bundle CPL LENGTH=1
+ L=250n 0 0 360n 0 640n
+ C=100p 0 0 100p 0 100p
.tran .25n 12n
.end";
    let table = wave(deck);
    assert_eq!(table.rows.len(), 49);
    // Z = sqrt(L/C) and delay = Z C. Each matched pair divides the drive by two.
    for (label, z) in [("V(x)", 50_f64), ("V(z)", 80.)] {
        for (row, value) in table.rows.iter().zip(table.column(label).unwrap()) {
            near(
                value,
                if row[0] >= z.mul_add(100e-12, 1.125e-9) {
                    0.5
                } else {
                    0.
                },
            );
        }
    }
    for value in table.column("V(y)").unwrap() {
        near(value, 0.);
    }
}

#[test]
fn nonpassive_matrices_are_rejected_on_their_own_source_line() {
    // A mutual term at or above the diagonal magnitude gives a zero or
    // negative eigenvalue even though the diagonal entries are positive.
    for (old, bad) in [
        ("160n", "320n"),
        ("160n", "321n"),
        ("-12.5p", "-87.5p"),
        ("-12.5p", "-90p"),
    ] {
        let deck = PAIR.replace(old, bad);
        let err = compile(&deck).unwrap_err();
        let field = &deck[err.bytes.clone()];
        assert!(!field.is_empty());
        let line = deck[..err.bytes.start].lines().count();
        assert_eq!(
            line,
            deck.lines().position(|s| s.contains(bad)).unwrap() + 1,
            "{err:?}"
        );
    }
}

#[test]
fn current_steps_flow_through_physical_ports_with_a_held_inductor() {
    let deck = r"Current source with no shunt at a
I1 0 a PULSE(0 1m 1.125n 0 0 30n 60n)
Rb b 0 50
P1 a b 0 x y 0 pair
Rx x 0 50
Ry y 0 50
L1 tail 0 1u
R1 tail 0 1k
.model pair CPL LENGTH=1 L=320n 160n 320n C=87.5p -12.5p 87.5p
.tran .25n 4n
.end";
    let table = wave(deck);
    // Before the first arrival V = Z I, Z11=(80+40)/2, Z12=(80-40)/2.
    // Ib = -Vb/50, hence Vb=20 Ia/(1+60/50).
    let quiet = 20. * 1e-3 / (1. + 60. / 50.);
    for (node, expected) in [
        ("a", 60e-3 - 20. * quiet / 50.),
        ("b", quiet),
        ("x", 0.),
        ("y", 0.),
    ] {
        let value = table.column(&format!("V({node})")).unwrap();
        near(*value.last().unwrap(), expected);
    }
}

#[test]
fn finite_rise_time_propagates_both_corners_on_each_mode() {
    let deck = PAIR.replace("1.125n 0 0", "1.125n 1n 1n");
    let table = wave(&deck);
    // Each front has the ramp shape of the incident step until a reflected
    // wave has had time to traverse the shortest line three times.
    let values = table.column("V(y)").unwrap();
    for (row, value) in table
        .rows
        .iter()
        .zip(values)
        .take_while(|(r, _)| r[0] < 13e-9)
    {
        let front = |delay: f64, z: f64| {
            ((row[0] - delay - 1.125e-9) / 1e-9).clamp(0., 1.) * 50. * z / (50. + z).powi(2)
        };
        near(value, front(6e-9, 80.) - front(4e-9, 40.));
    }
}

#[test]
fn lost_return_and_open_ended_trace_are_distinct() {
    let deck = PAIR.replace("Ry y 0 50", "* y open");
    let nodes = compile(&deck).unwrap().dc_nodal_voltages().unwrap();
    assert_eq!(nodes.len(), 5);
    let floating = deck
        .replace("x y 0 Pair", "x y ref Pair")
        .replace("Rx x 0", "Rx x ref");
    let err = compile(&floating).unwrap().dc_nodal_voltages().unwrap_err();
    assert!(err.message.contains("Singular"), "{err:?}");
    assert!(matches!(&floating[err.bytes], "x" | "y" | "ref"));
}

#[test]
fn invalid_instances_select_the_bad_model_or_length() {
    for (bad, token, reason) in [
        ("a b 0 x y 0 unknown", "unknown", "Unknown local CPL"),
        ("a 0 x 0 Pair", "Pair", "2 signals"),
        ("a b 0 x y 0 Pair LEN=-2", "-2", "length"),
        ("a b 0 x y 0 Pair LEN=0", "0", "length"),
    ] {
        let deck = PAIR.replace("a b 0 x y 0 Pair", bad);
        let err = compile(&deck).unwrap_err();
        assert!(err.message.contains(reason), "{err:?}");
        assert_eq!(&deck[err.bytes], token);
    }
    let wrong = "Wrong family\nP1 a 0 b 0 Pair\n.model pair LTRA(L=320n C=87.5p LEN=1)\n.end";
    let err = compile(wrong).unwrap_err();
    assert_eq!(&wrong[err.bytes], "Pair");
}

#[test]
fn normalized_cards_round_trip_with_an_instance_length_override() {
    let source = PAIR.replace("0 Pair", "0 pAiR LEN=.5");
    let program = compile(&source).unwrap();
    let deck = format!("Normalized\n{}\n.end", program.netlist.lines.join("\n"));
    let read = compile(&deck).unwrap();
    assert_eq!(read.netlist.lines, program.netlist.lines);
    let response = |p: tiara_simulation::editable_netlist::Program| {
        p.ac_nodal_voltages(25e6)
            .unwrap()
            .into_iter()
            .map(|v| (v.node, v.magnitude, v.phase_degrees))
            .collect::<Vec<_>>()
    };
    assert_eq!(response(program), response(read));
}

#[test]
fn shared_model_preserves_dc_prehistory_and_delays_only_the_change() {
    let deck = r"Two matched traces
V1 a 0 DC 2 PULSE(2 3 1n 0 0 20n 40n)
P1 a 0 x 0 trace LEN=.5
P2 a 0 y 0 TRACE
Rx x 0 50
Ry y 0 50
.model trace CPL(length=1 l=250n c=100p)
.tran .25n 8n
.end";
    let table = wave(deck);
    for (name, delay) in [("V(x)", 2.5e-9), ("V(y)", 5e-9)] {
        for (row, value) in table.rows.iter().zip(table.column(name).unwrap()) {
            let arrival = 1e-9 + delay;
            near(value, if row[0] < arrival - 1e-21 { 2. } else { 3. });
        }
    }
}

#[test]
fn eight_independent_dc_lines_do_not_launch_spurious_fronts() {
    use std::fmt::Write as _;
    let mut deck = String::from("Eight distinct flight times\nVin in 0 1\n");
    let mut inductance = String::new();
    let mut capacitance = String::new();
    for i in 0..8 {
        writeln!(deck, "Ra{i} in a{i} 50\nRb{i} b{i} 0 50").unwrap();
        write!(inductance, " {}n", 250 + i * 7).unwrap();
        capacitance.push_str(" 100p");
        for _ in i + 1..8 {
            inductance.push_str(" 0");
            capacitance.push_str(" 0");
        }
    }
    writeln!(
        deck,
        "P1 a0 a1 a2 a3 a4 a5 a6 a7 0 b0 b1 b2 b3 b4 b5 b6 b7 0 bus"
    )
    .unwrap();
    writeln!(
        deck,
        ".model bus CPL length=1 L={inductance} C={capacitance}\n.tran 0 50n\n.end"
    )
    .unwrap();
    let table = wave(&deck);
    // The shortest flight bounds the adaptive step. With constant bias
    // there are no corners at pairwise sums of different flight times.
    assert!(table.rows.len() < 100);
    assert!(table.columns.iter().all(|c| !c.contains('#')));
    for i in 0..8 {
        for v in table.column(&format!("V(b{i})")).unwrap() {
            near(v, 0.5);
        }
    }
}
