use super::{Prototype, prototype};

fn loss_db(filter: &Prototype, x: f64) -> f64 {
    let poles = filter
        .poles
        .iter()
        .map(|&(a, b)| a.hypot(b) / a.hypot(x - b));
    let zeros = filter.zeros.iter().map(|z| (x / z).mul_add(-(x / z), 1.));
    -20. * poles.chain(zeros).product::<f64>().abs().log10()
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} expected {b}");
}

#[test]
fn third_order_elliptic_matches_an_equiripple_rational_function() -> Result<(), String> {
    // R(x) = x(x² − 0.84)/(0.36 − 0.2x²). The numerator of R+1
    // factors as (x+1)(x−0.6)², so R touches −1 at 0.6 and reaches
    // +1 at 1. The reciprocal stop band begins at √(0.84 × 1.8).
    let loss = |x: f64| {
        let r = x * x.mul_add(x, -0.84) / 0.2_f64.mul_add(-(x * x), 0.36);
        10. * r.mul_add(r, 1.).log10()
    };
    let edge = (0.84_f64 * 1.8).sqrt();
    let filter = prototype(true, edge, loss(1.), loss(edge))?;
    assert_eq!(filter.poles.len(), 3);
    assert_eq!(filter.zeros.len(), 1);
    close(filter.zeros[0], 1.8_f64.sqrt());
    for x in [0., 0.3, 0.6, 0.84_f64.sqrt(), 1., 1.1, edge, edge / 0.6, 5.] {
        close(loss_db(&filter, x), loss(x));
    }
    Ok(())
}

#[test]
fn inverse_response_matches_the_chebyshev_recurrence() -> Result<(), String> {
    fn chebyshev(n: usize, x: f64) -> f64 {
        let (mut prev, mut value) = (1., x);
        for _ in 1..n {
            (prev, value) = (value, (2. * x).mul_add(value, -prev));
        }
        value
    }
    for n in [1, 3, 5, 7, 9] {
        let loss = |x: f64| {
            let r = chebyshev(n, 2.) / chebyshev(n, 2. / x);
            10. * r.mul_add(r, 1.).log10()
        };
        let filter = prototype(false, 2., loss(1.), loss(2.) - 1.)?;
        assert_eq!(filter.poles.len(), n);
        assert_eq!(filter.zeros.len(), n / 2);
        for z in &filter.zeros {
            close(chebyshev(n, 2. / z), 0.);
        }
        for x in [0.1, 0.75, 1., 1.5, 2., 2.5, 3., 10.] {
            close(loss_db(&filter, x), loss(x));
        }
    }
    Ok(())
}

#[test]
fn reject_too_narrow_or_unresolved_transitions() {
    for elliptic in [true, false] {
        assert!(prototype(elliptic, 1.0001, 0.01, 180.).is_err());
        assert!(prototype(elliptic, 1., 1., 40.).is_err());
        assert!(prototype(elliptic, 2., 0., 40.).is_err());
    }
}
