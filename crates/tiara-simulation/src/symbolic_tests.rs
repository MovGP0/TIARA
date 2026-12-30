use super::{Polynomial, Ratio, poles_and_zeros, roots, transfer};
use crate::dc_solver::Error;
use crate::spice_netlist::{Analysis, Netlist};

fn a_netlist(lines: &[&str]) -> Netlist {
    Netlist {
        title: "Test".to_owned(),
        lines: lines.iter().map(|it| (*it).to_owned()).collect(),
        asking: Some(Analysis::OperatingPoint),
        ..Netlist::default()
    }
}

#[test]
fn dense_limit_counts_source_branches_in_both_symbolic_solvers() {
    let mut deck = a_netlist(&["V1 rail 0 1"]);
    for i in 1..tiara_spice::MAX_DENSE_UNKNOWNS {
        deck.lines.push(format!("R{i} n{i} rail 1k"));
    }
    for error in [
        transfer(&deck, "rail").unwrap_err(),
        crate::algebra::transfer(&deck, "rail").unwrap_err(),
    ] {
        assert!(matches!(error, Error::Beyond(reason) if reason.contains("dense solver limit")));
    }
}

#[test]
fn a_divider_of_resistors_has_no_s_in_it_at_all() {
    let found = transfer(&a_netlist(&["V1 1 0 1", "R1 1 2 1k", "R2 2 0 1k"]), "2").unwrap();
    // Half, and a constant: no powers of s anywhere.
    let (above, _) = found.above.at(0.0, 0.0);
    let (below, _) = found.below.at(0.0, 0.0);
    assert!((above / below - 0.5).abs() < 1e-9);
    assert_eq!(found.above.degree(), Some(0));
    assert_eq!(found.below.degree(), Some(0));
}

#[test]
fn an_rc_low_pass_has_one_pole_where_the_time_constant_says() {
    // H(s) = 1 / (1 + sRC), so the pole is at -1/(RC) = -1000.
    let found = transfer(&a_netlist(&["V1 1 0 1", "R1 1 2 1k", "C1 2 0 1u"]), "2").unwrap();
    let (poles, zeros) = poles_and_zeros(&found).unwrap();

    assert_eq!(poles.len(), 1);
    assert!(zeros.is_empty());
    // A root the elimination leaves carried three times cannot be
    // known to the last figure - the arithmetic that finds it works on
    // differences that have cancelled - so it is checked to a part in
    // ten thousand, and comes back far better than that.
    assert!((poles[0].real + 1000.0).abs() < 0.1, "{:?}", poles[0]);
    assert!(poles[0].imaginary.abs() < 0.1, "{:?}", poles[0]);
}

#[test]
fn an_rc_high_pass_has_a_zero_at_nothing_as_well_as_its_pole() {
    // Taking the output across the resistor instead: H(s) = sRC/(1+sRC),
    // one pole at -1/(RC) and one zero at the origin.
    let found = transfer(&a_netlist(&["V1 1 0 1", "C1 1 2 1u", "R1 2 0 1k"]), "2").unwrap();
    let (poles, zeros) = poles_and_zeros(&found).unwrap();

    assert_eq!(poles.len(), 1);
    assert_eq!(zeros.len(), 1);
    assert!((poles[0].real + 1000.0).abs() < 0.1, "{:?}", poles[0]);
    // The zero sits at the origin, where a high pass passes nothing.
    assert!(zeros[0].real.abs() < 0.1, "{:?}", zeros[0]);
    assert!(zeros[0].imaginary.abs() < 0.1, "{:?}", zeros[0]);
}

#[test]
fn an_lc_pair_rings_at_the_frequency_it_should() {
    // A series LC into ground resonates at 1/sqrt(LC), and with a
    // little resistance the poles are a complex pair at about that.
    let found = transfer(
        &a_netlist(&["V1 1 0 1", "R1 1 2 1", "L1 2 3 1m", "C1 3 0 1u"]),
        "3",
    )
    .unwrap();
    let (poles, _) = poles_and_zeros(&found).unwrap();

    assert_eq!(poles.len(), 2);
    let ringing = 1.0 / (1e-3_f64 * 1e-6).sqrt();
    let found_at = poles[0].imaginary.abs();
    assert!(
        (found_at - ringing).abs() < ringing * 0.01,
        "{found_at} against {ringing}"
    );
    // And they are a conjugate pair, as the poles of a real circuit are.
    assert!((poles[0].real - poles[1].real).abs() < 1e-6);
    assert!((poles[0].imaginary + poles[1].imaginary).abs() < 1e-6);
}

#[test]
fn the_transfer_function_agrees_with_the_frequency_sweep() {
    // Two ways of asking the same question: the algebra worked out
    // here, and the numbers worked out by the AC solver.
    let circuit = a_netlist(&["V1 1 0 AC 1", "R1 1 2 1k", "C1 2 0 1u"]);
    let found = transfer(&circuit, "2").unwrap();

    let at = 1.0 / (std::f64::consts::TAU * 1e-3);
    let angular = std::f64::consts::TAU * at;
    let (above_real, above_imaginary) = found.above.at(0.0, angular);
    let (below_real, below_imaginary) = found.below.at(0.0, angular);
    let size = above_real.hypot(above_imaginary) / below_real.hypot(below_imaginary);

    let swept =
        crate::ac_solver::ac_sweep(&circuit, crate::spice_netlist::Sweep::Linear, 1, at, at)
            .unwrap();
    let numerically = swept.column("V(2)").unwrap()[0];
    assert!(
        (size - numerically).abs() < 1e-9,
        "{size} against {numerically}"
    );
}

#[test]
fn a_part_with_no_transfer_function_is_refused_by_name() {
    for (line, named) in [("D1 2 0 D", "a diode"), ("Q1 2 3 0 BC547", "a transistor")] {
        let found = transfer(&a_netlist(&["V1 1 0 1", "R1 1 2 1k", line]), "2");
        assert_eq!(found, Err(Error::Beyond(named.to_owned())));
    }
}

#[test]
fn a_node_the_circuit_has_not_got_is_refused_by_name() {
    let found = transfer(&a_netlist(&["V1 1 0 1", "R1 1 0 1k"]), "9");
    assert_eq!(found, Err(Error::Beyond("9".to_owned())));
}

#[test]
fn the_roots_of_a_known_polynomial_are_the_ones_it_has() {
    // (s - 2)(s + 3) = -6 + s + s^2
    let found = roots(&Polynomial(vec![-6.0, 1.0, 1.0])).unwrap();
    let mut real: Vec<f64> = found.iter().map(|it| it.real).collect();
    real.sort_by(f64::total_cmp);
    assert!((real[0] + 3.0).abs() < 1e-9, "{real:?}");
    assert!((real[1] - 2.0).abs() < 1e-9, "{real:?}");
}

#[test]
fn a_polynomial_with_no_roots_to_find_gives_none() {
    assert!(roots(&Polynomial::of(5.0)).unwrap().is_empty());
    assert!(roots(&Polynomial::zero()).unwrap().is_empty());
}

#[test]
fn a_ratio_of_nothing_is_nothing() {
    assert!(Ratio::zero().is_zero());
    assert!(!Ratio::of(1.0).is_zero());
}

#[test]
fn a_damped_rlc_transfer_has_finite_poles_at_the_physical_decay_and_ringing_rates() {
    let ratio = transfer(
        &a_netlist(&["V1 1 0 1", "R1 1 2 10", "L1 2 3 1m", "C1 3 0 1u"]),
        "3",
    )
    .unwrap();
    let (poles, zeros) = poles_and_zeros(&ratio).unwrap();
    assert_eq!(poles.len(), 2, "{poles:?}; {ratio:?}");
    assert!(zeros.is_empty(), "{zeros:?}; {ratio:?}");
    let real = -10.0_f64 / (2.0 * 1e-3);
    let imaginary = real.mul_add(-real, 1.0 / (1e-3 * 1e-6)).sqrt();
    for pole in &poles {
        assert!(
            pole.real.is_finite() && pole.imaginary.is_finite(),
            "{poles:?}; {ratio:?}"
        );
        assert!((pole.real - real).abs() < real.abs() * 1e-3, "{poles:?}");
        assert!(
            (pole.imaginary.abs() - imaginary).abs() < imaginary * 1e-3,
            "{poles:?}"
        );
    }
}

#[test]
fn root_positions_are_consistent_across_small_and_large_variable_scales() {
    for scale in [1e-100_f64, 1e-9, 1.0, 1e9, 1e100] {
        let polynomial = Polynomial(vec![2.0 * scale * scale, 3.0 * scale, 1.0]);
        let mut found = roots(&polynomial).unwrap();
        found.sort_by(|one, two| one.real.total_cmp(&two.real));
        assert_eq!(found.len(), 2);
        for (root, expected) in found.iter().zip([-2.0 * scale, -scale]) {
            assert!(
                ((root.real - expected) / scale).abs() < 1e-8,
                "{scale}: {found:?}"
            );
            assert!((root.imaginary / scale).abs() < 1e-8, "{scale}: {found:?}");
        }
    }
}

#[test]
fn exact_zero_root_multiplicity_and_unrepresentable_root_errors_are_preserved() {
    let found = roots(&Polynomial(vec![0.0, 0.0, -2.0, 1.0])).unwrap();
    assert_eq!(found.len(), 3);
    assert_eq!(
        found
            .iter()
            .filter(|root| **root
                == super::Root {
                    real: 0.0,
                    imaginary: 0.0
                })
            .count(),
        2
    );
    assert!(found.iter().any(|root| (root.real - 2.0).abs() < 1e-9));
    assert_eq!(
        roots(&Polynomial(vec![1.0, f64::NAN])),
        Err(super::RootError::NonFiniteCoefficients)
    );
    assert_eq!(
        roots(&Polynomial(vec![1e300, 1e-300])),
        Err(super::RootError::UnrepresentableScale)
    );
}

#[test]
fn exact_rational_cancellation_keeps_nearby_but_distinct_factors() {
    let one = Ratio {
        above: Polynomial(vec![1.0, 1.0]),
        below: Polynomial(vec![2.0, 1.0]),
    };
    let other = Ratio {
        above: Polynomial(vec![1.0, 1.0 + 1e-8]),
        below: Polynomial(vec![2.0, 1.0]),
    };
    let ratio = one.over(&other);
    let expected = 3.0 / (3.0 + 2e-8);
    let value = ratio.above.at(2.0, 0.0).0 / ratio.below.at(2.0, 0.0).0;
    assert!((value - expected).abs() < 1e-12);
    assert!((value - 1.0).abs() > 1e-10);
}

#[test]
fn slow_high_pass_pole_does_not_cancel_its_zero_at_the_origin() {
    let ratio = transfer(&a_netlist(&["V1 1 0 1", "C1 1 2 1", "R1 2 0 1G"]), "2").unwrap();
    let (poles, zeros) = poles_and_zeros(&ratio).unwrap();
    assert_eq!(poles.len(), 1);
    assert_eq!(
        zeros,
        [super::Root {
            real: 0.0,
            imaginary: 0.0
        }]
    );
    assert!(((poles[0].real + 1e-9) / 1e-9).abs() < 1e-8, "{poles:?}");
}
