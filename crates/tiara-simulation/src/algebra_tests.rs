use super::{Expression, FREQUENCY, Ratio, Term, transfer};
use crate::dc_solver::Error;
use crate::spice_netlist::{Analysis, Netlist};
use std::collections::BTreeMap;

fn a_netlist(lines: &[&str]) -> Netlist {
    Netlist {
        title: "Test".to_owned(),
        lines: lines.iter().map(|it| (*it).to_owned()).collect(),
        wanting: Vec::new(),
        asking: Some(Analysis::OperatingPoint),
    }
}

fn values(pairs: &[(&str, f64)]) -> BTreeMap<String, f64> {
    pairs
        .iter()
        .map(|(name, value)| ((*name).to_owned(), *value))
        .collect()
}

#[test]
fn a_divider_comes_back_with_both_resistors_named() {
    let found = transfer(&a_netlist(&["V1 1 0 1", "R1 1 2 1k", "R2 2 0 1k"]), "2").unwrap();
    // Both names stand in the answer, and nothing else does.
    let mut symbols = found.above.symbols();
    symbols.extend(found.below.symbols());
    symbols.sort();
    symbols.dedup();
    assert_eq!(symbols, ["R1", "R2"]);
    assert!(!symbols.contains(&FREQUENCY.to_owned()));
}

#[test]
fn the_algebra_gives_the_same_answer_as_the_numbers() {
    // The strongest check: put the component values into the symbolic
    // answer and see that it comes to what the numeric solver says.
    // Un-cancelled factors cannot hide from this.
    let circuit = a_netlist(&["V1 1 0 1", "R1 1 2 1k", "R2 2 0 3k"]);
    let found = transfer(&circuit, "2").unwrap();

    let worked_out = found.at(&values(&[("R1", 1000.0), ("R2", 3000.0)]));
    let numerically = crate::dc_solver::operating_point(&circuit)
        .unwrap()
        .column("V(2)")
        .unwrap()[0];
    assert!(
        (worked_out - numerically).abs() < 1e-9,
        "{worked_out} against {numerically}"
    );
}

#[test]
fn an_rc_carries_s_and_both_component_names() {
    let found = transfer(&a_netlist(&["V1 1 0 1", "R1 1 2 1k", "C1 2 0 1u"]), "2").unwrap();
    let mut symbols = found.above.symbols();
    symbols.extend(found.below.symbols());
    symbols.sort();
    symbols.dedup();
    assert!(symbols.contains(&"R1".to_owned()), "{symbols:?}");
    assert!(symbols.contains(&"C1".to_owned()), "{symbols:?}");
    assert!(symbols.contains(&FREQUENCY.to_owned()), "{symbols:?}");
}

#[test]
fn an_rc_has_the_shape_the_algebra_says_it_should() {
    // H(s) = 1 / (1 + s·R1·C1). Two things follow exactly, and both
    // are checked rather than the answer being eyeballed.
    let found = transfer(&a_netlist(&["V1 1 0 1", "R1 1 2 1k", "C1 2 0 1u"]), "2").unwrap();

    // Well below the corner, all of it passes: H tends to 1 as s tends
    // to nothing. Asked just off zero rather than at it - eliminating
    // the matrix leaves a factor of s in both halves, so exactly at
    // zero the ratio is nothing over nothing. That factor cancels and
    // changes no answer anywhere else; it is the same one `symbolic`
    // strikes out as a pole and a zero standing together.
    let just_off = values(&[("R1", 1000.0), ("C1", 1e-6), (FREQUENCY, 1e-3)]);
    let passes = found.at(&just_off);
    assert!((passes - 1.0).abs() < 1e-5, "{passes}");

    // And somewhere in it is a term carrying all three together,
    // which is what makes the corner depend on the product R·C.
    let carries_all = found
        .below
        .0
        .iter()
        .chain(found.above.0.iter())
        .any(|term| {
            term.powers.contains_key("R1")
                && term.powers.contains_key("C1")
                && term.powers.contains_key(FREQUENCY)
        });
    assert!(carries_all, "{}", found.written());
}

#[test]
fn an_rlc_retains_all_component_names_and_matches_the_series_filter_formula() {
    let circuit = a_netlist(&["R1 1 2 10", "L1 2 3 1m", "C1 3 0 1u", "V1 1 0 9"]);
    let found = transfer(&circuit, "3").unwrap();
    let mut symbols = found.above.symbols();
    symbols.extend(found.below.symbols());
    symbols.sort();
    symbols.dedup();
    assert_eq!(symbols, ["C1", "L1", "R1", FREQUENCY]);
    for (resistance, inductance, capacitance) in [
        (10.0, 1e-3, 1e-6),
        (47.0, 2.2e-3, 4.7e-6),
        (120.0, 10e-3, 220e-9),
    ] {
        for s in [1.0_f64, 100.0, 10_000.0] {
            let expected = 1.0
                / (s * s * inductance)
                    .mul_add(capacitance, (s * resistance).mul_add(capacitance, 1.0));
            let actual = found.at(&values(&[
                ("R1", resistance),
                ("L1", inductance),
                ("C1", capacitance),
                (FREQUENCY, s),
            ]));
            assert!((actual - expected).abs() < 1e-9, "{actual} vs {expected}");
        }
    }
}

#[test]
fn the_corner_the_algebra_gives_is_the_one_the_sweep_finds() {
    // s·R·C is one at the corner, so the size there is 1/sqrt(2). The
    // algebra says the corner is at 1/(R·C); the sweep is asked at
    // exactly that frequency and agrees.
    let circuit = a_netlist(&["V1 1 0 AC 1", "R1 1 2 1k", "C1 2 0 1u"]);
    let corner = 1.0 / (std::f64::consts::TAU * 1000.0 * 1e-6);
    let swept = crate::ac_solver::ac_sweep(
        &circuit,
        crate::spice_netlist::Sweep::Linear,
        1,
        corner,
        corner,
    )
    .unwrap();
    let size = swept.column("V(2)").unwrap()[0];
    assert!(
        (size - std::f64::consts::FRAC_1_SQRT_2).abs() < 1e-9,
        "{size}"
    );
}

#[test]
fn a_part_with_no_expression_of_its_own_is_refused_by_name() {
    for (line, named) in [("D1 2 0 D", "a diode"), ("Q1 2 3 0 BC547", "a transistor")] {
        let found = transfer(&a_netlist(&["V1 1 0 1", "R1 1 2 1k", line]), "2");
        assert_eq!(found, Err(Error::Beyond(named.to_owned())));
    }
}

#[test]
fn terms_gather_so_that_what_cancels_goes_away() {
    let one = Expression::symbol("R1");
    assert!(one.minus(&one).is_zero());
    assert!((one.plus(&one).0[0].factor - 2.0).abs() < 1e-12);
}

#[test]
fn multiplying_symbols_adds_their_powers() {
    let squared = Term::symbol("R1").times(&Term::symbol("R1"));
    assert_eq!(squared.powers.get("R1"), Some(&2));
    assert_eq!(squared.written(), "R1^2");
}

#[test]
fn an_expression_is_written_the_way_it_would_be_read() {
    let found = Expression(vec![
        Term::of(1.0),
        Term::symbol("R1").times(&Term::symbol("C1")),
    ]);
    assert_eq!(found.written(), "1 + C1·R1");
    assert_eq!(Expression::zero().written(), "0");
    assert_eq!(Ratio::of(2.0).written(), "(2) / (1)");
}

#[test]
fn a_circuit_too_big_to_answer_this_way_says_so_rather_than_trying() {
    // The limit is real and it is reached, rather than being a number
    // written down and never met.
    let mut lines = vec!["V1 1 0 1".to_owned()];
    for at in 1..40 {
        lines.push(format!("R{at} {at} {} 1k", at + 1));
        lines.push(format!("C{at} {} 0 1u", at + 1));
    }
    lines.push("R99 40 0 1k".to_owned());
    let circuit = Netlist {
        title: "Big".to_owned(),
        lines,
        wanting: Vec::new(),
        asking: None,
    };

    match transfer(&circuit, "2") {
        Err(Error::Beyond(what)) => assert!(what.contains("fully symbolic"), "{what}"),
        other => panic!("expected a refusal, got {other:?}"),
    }
}
