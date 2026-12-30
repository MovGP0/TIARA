//! Direct checks of eligible pivots, independent equations and adjoint noise.
use std::f64::consts::TAU;
use tiara_spice::{Circuit, Complex64, Element::*, Error, Pivoting};

fn close(value: f64, expected: f64) {
    assert!(
        (value - expected).abs() <= 1e-12 * expected.abs(),
        "{value:e} vs {expected:e}"
    );
}

#[test]
fn scaled_selection_never_relaxes_either_absolute_or_relative_bound() -> Result<(), Error> {
    let a = [[2., 1000.], [1., 1.]];
    let choose = |rel, abs| Pivoting::new(rel, abs)?.select("x", 2, |i, j| a[i][j]);
    assert_eq!(choose(None, None)?, 0);
    assert_eq!(choose(Some(0.5), None)?, 1);
    assert_eq!(choose(Some(0.6), None)?, 0);
    assert_eq!(choose(Some(0.4), Some(1.5))?, 0);
    assert_eq!(choose(Some(1.), Some(2.))?, 0);
    assert!(matches!(choose(None, Some(3.)), Err(Error::Pivot(_))));
    assert!(matches!(
        Pivoting::default().select("x", 1, |_, _| 0.),
        Err(Error::Singular(_))
    ));
    assert!(matches!(
        Pivoting::default().select("x", 1, |_, _| f64::NAN),
        Err(Error::NonFinite)
    ));
    for bad in [0., -1., f64::NAN, f64::INFINITY] {
        assert!(Pivoting::new(Some(bad), None).is_err());
        assert!(Pivoting::new(None, Some(bad)).is_err());
    }
    assert!(Pivoting::new(Some(1.01), None).is_err());
    Ok(())
}

#[test]
fn row_scaling_and_noise_transpose_preserve_unit_response() -> Result<(), Error> {
    for relative in [0.4, 0.6, 1.] {
        let c = Circuit::new([
            ("R1", "a", "0", Resistor(0.5)),
            ("G1", "a", "0", Vccs("b", "0", 1000.)),
            ("G2", "b", "0", Vccs("a", "0", 1.)),
            ("R2", "b", "0", Resistor(1.)),
            ("I1", "0", "a", Current(1002.)),
            ("I2", "0", "b", Current(2.)),
        ])?
        .with_pivoting(Pivoting::new(Some(relative), None)?);
        // 2a + 1000b = 1002, a + b = 2.
        let bias = c.op()?;
        close(bias.voltage("a")?, 1.);
        close(bias.voltage("b")?, 1.);
        let unit = c.ac(123., &[("I1", Complex64::ONE)])?;
        let noise = c.noise("I1", "b", "0")?.at(123.)?;
        // A^T z = [0,1] gives [1,-2]/998.
        close(unit.voltage("b")?.re, 1. / 998.);
        close(noise.gain.re, 1. / 998.);
        close(
            noise.output_density.powi(2),
            4. * 1.380_649e-23 * 300.15 * 6. / 998_f64.powi(2),
        );
    }
    Ok(())
}

#[test]
fn absolute_limit_uses_the_modulus_of_the_complex_admittance() -> Result<(), Error> {
    for (limit, accept) in [(0.8, true), (1., false)] {
        let c = Circuit::new([
            ("I", "0", "x", Current(0.)),
            ("R", "x", "0", Resistor(1. / 0.6)),
            ("C", "x", "0", Capacitor(0.6)),
        ])?
        .with_pivoting(Pivoting::new(None, Some(limit))?);
        let hz = 1. / TAU;
        let ac = c.ac(hz, &[("I", Complex64::ONE)]);
        let noise = c.noise("I", "x", "0")?.at(hz);
        if accept {
            let v = ac?.voltage("x")?;
            close(v.re, 1. / 1.2);
            close(v.im, -1. / 1.2);
            close(noise?.gain.im, v.im);
        } else {
            assert!(matches!(ac, Err(Error::Pivot(_))));
            assert!(matches!(noise, Err(Error::Pivot(_))));
        }
    }
    Ok(())
}
