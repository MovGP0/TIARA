use crate::{Circuit, Element, Error, Tolerances};

fn configure(tolerances: Tolerances) -> Result<Circuit<'static>, Error> {
    Circuit::new([("R", "x", "0", Element::Resistor(1e3))])?.with_tolerances(tolerances)
}

#[test]
fn invalid_options_name_the_offending_parameter() {
    let valid = Tolerances {
        relative: Some(0.5),
        voltage: Some(f64::from_bits(1)),
        current: Some(f64::MAX),
    };
    assert!(configure(valid).is_ok());
    for x in [0., -0., -1., f64::INFINITY, f64::NEG_INFINITY, f64::NAN] {
        for (t, name) in [
            (
                Tolerances {
                    relative: Some(x),
                    ..valid
                },
                "RELTOL",
            ),
            (
                Tolerances {
                    current: Some(x),
                    ..valid
                },
                "ABSTOL",
            ),
            (
                Tolerances {
                    voltage: Some(x),
                    ..valid
                },
                "VNTOL",
            ),
        ] {
            assert_eq!(configure(t).unwrap_err(), Error::InvalidValue(name.into()));
        }
    }
    assert!(
        configure(Tolerances {
            relative: Some(1_f64.next_down()),
            ..valid
        })
        .is_ok()
    );
    for x in [1., 2.] {
        assert!(
            configure(Tolerances {
                relative: Some(x),
                ..valid
            })
            .is_err()
        );
    }
}

#[test]
fn default_scales_and_overrides_are_independent() {
    let base = Tolerances::default();
    let step = 1. + 2_f64.powi(-31);
    assert!(!base.voltage_ok(1., step));
    assert!(base.current_ok(1., step));
    assert!(base.voltage_ok(1e-12, 0.));
    assert!(!base.voltage_ok(1e-12_f64.next_up(), 0.));
    let volts = Tolerances {
        voltage: Some(1e-6),
        ..base
    };
    let amps = Tolerances {
        current: Some(1e-6),
        ..base
    };
    assert!(volts.voltage_ok(1e-6, 0.) && !amps.voltage_ok(1e-6, 0.));
    assert!(amps.current_ok(1e-6, 0.) && !volts.current_ok(1e-6, 0.));
    let relative = Tolerances {
        relative: Some(0.5),
        ..base
    };
    assert!(relative.voltage_ok(1., 2.) && !relative.voltage_ok(2., 1.));
    assert!(relative.current_ok(1., 2.) && relative.current_ok(2., 1.));
    assert!(!relative.voltage_ok(1e-12_f64.next_up(), 0.));
    assert!(relative.current_ok(1e-14, -1e-14));
    assert!(!relative.current_ok(2e-13, -2e-13));
}

#[test]
fn exact_binary_thresholds_are_inclusive_for_both_polarities() {
    // At 1024 the relative term is exactly one, independent of sign.
    let tol = Tolerances {
        relative: Some(2_f64.powi(-10)),
        voltage: Some(2_f64.powi(-20)),
        current: Some(2_f64.powi(-30)),
    };
    let upper = 1025. + 2_f64.powi(-20);
    let lower = 1023. - 2_f64.powi(-20);
    let smaller = 1023. - 2_f64.powi(-30);
    for sign in [1., -1.] {
        let reference = sign * 1024.;
        assert!(tol.voltage_ok(sign * upper, reference));
        assert!(tol.voltage_ok(sign * lower, reference));
        assert!(!tol.voltage_ok(sign * upper.next_up(), reference));
        assert!(!tol.voltage_ok(sign * lower.next_down(), reference));
        assert!(tol.current_ok(reference, sign * smaller));
        assert!(tol.current_ok(sign * smaller, reference));
        assert!(!tol.current_ok(reference, sign * smaller.next_down()));
        assert!(!tol.current_ok(sign * smaller.next_down(), reference));
    }
}

#[test]
fn extreme_finite_trials_do_not_mask_nonfinite_inputs() {
    let max = f64::MAX;
    let half = Tolerances {
        relative: Some(0.5),
        voltage: Some(max),
        current: Some(max),
    };
    let wide = Tolerances {
        relative: Some(0.75),
        ..half
    };
    for t in [half, wide, Tolerances::default()] {
        for x in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            for y in [0., max, x] {
                assert!(!t.voltage_ok(x, y) && !t.voltage_ok(y, x));
                assert!(!t.current_ok(x, y) && !t.current_ok(y, x));
            }
        }
        assert!(t.current_ok(max, max) && t.voltage_ok(-max, -max));
    }
    // Both sides overflow. Compare 2 MAX with 1.5 MAX, then 1.5 MAX with 1.75 MAX.
    assert!(!half.voltage_ok(-max, max) && !half.current_ok(max, -max));
    assert!(wide.voltage_ok(-0.5 * max, max) && wide.current_ok(max, -0.5 * max));
    assert!(wide.voltage_ok(0., max) && wide.voltage_ok(max, 0.));
}
