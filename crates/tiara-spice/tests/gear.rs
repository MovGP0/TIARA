//! Variable step checks derived from interpolation and circuit laws.
use tiara_spice::{Error, GEAR_HISTORY, GearStep};

#[test]
fn irregular_steps_differentiate_each_monomial_through_the_requested_order() -> Result<(), Error> {
    for h in [1.0, 1e-12, 1e9] {
        let intervals = [0.98, 1.01, 0.97, 1.02, 0.99].map(|r| r * h);
        for order in 1..=6_u8 {
            let step = GearStep::new(h, &intervals, order)?;
            assert_eq!(step.order(), usize::from(order));
            // x(t) = (t / h)^n. Evaluate at t = h, with the latest point at zero.
            for n in 1..=i32::from(order) {
                let mut t = 0.0;
                let earlier = intervals.map(|dt| {
                    t -= dt;
                    (t / h).powi(n)
                });
                let derivative = (1.0 - step.held(0.0, &earlier)) / step.interval();
                assert!(h.mul_add(derivative, -f64::from(n)).abs() < 1e-10);
            }
            let charge = 1.3e-15_f64;
            assert_eq!(
                step.held(charge, &[charge; GEAR_HISTORY]).to_bits(),
                charge.to_bits()
            );
        }
    }
    Ok(())
}

#[test]
fn order_recovers_after_a_short_interval_and_ignores_stale_values() -> Result<(), Error> {
    let mut history = [1.; GEAR_HISTORY];
    history[0] = 0.01;
    for order in 1..=6 {
        let step = GearStep::new(1., &history, 6)?;
        assert_eq!(step.order(), order);
        let mut earlier = [f64::NAN; GEAR_HISTORY];
        earlier[..order - 1].fill(42.);
        assert_eq!(step.held(42., &earlier).to_bits(), 42_f64.to_bits());
        history.rotate_right(1);
        history[0] = 1.;
    }
    Ok(())
}

#[test]
fn invalid_order_or_history_cannot_silently_change_the_method() {
    for order in [0, 7, 255] {
        assert!(GearStep::new(1., &[0.; GEAR_HISTORY], order).is_err());
    }
    for h in [0., -1., f64::NAN, f64::INFINITY] {
        assert!(GearStep::new(h, &[0.; GEAR_HISTORY], 2).is_err());
        assert!(GearStep::new(1., &[h, 1., 0., 0., 0.], 2).is_err());
    }
}
