//! Adaptive transient tests from closed-form circuit equations.
use std::f64::consts::TAU;
use tiara_spice::{Circuit, Element::*, Error, Integration::*, TransientAccuracy, Waveform};

fn dual() -> Result<Circuit<'static>, Error> {
    // Equal RC and L/R time constants of 1 ms.
    Circuit::new([
        ("V", "in", "0", Voltage(0.)),
        ("R", "in", "x", Resistor(1000.)),
        ("C", "x", "0", Capacitor(1e-6)),
        ("RL", "in", "y", Resistor(100.)),
        ("L", "y", "0", Inductor(0.1)),
    ])
}

#[test]
fn tighter_tolerances_reduce_rc_and_rl_decay_error() -> Result<(), Error> {
    let c = dual()?;
    for method in [
        BackwardEuler,
        Trapezoidal,
        Gear(2),
        Gear(3),
        Gear(4),
        Gear(5),
        Gear(6),
    ] {
        let start = c.transient_with_ic(method, &[("C", 1.), ("L", -0.01)])?;
        let mut previous = 1_f64;
        for relative in [1e-3, 1e-6] {
            let mut run = start.clone();
            let accuracy = TransientAccuracy {
                relative,
                ..TransientAccuracy::default()
            };
            let result = run.advance_adaptive(0.002, 0.002, &[], accuracy)?;
            let v = result.point.voltage("x")?;
            let i = result.point.current("L")?;
            let err = (v - (-2_f64).exp()).abs();
            // Doubling a full Gear trial after two accepted half steps
            // can force repeated order-one retries on smooth decay.
            assert!((1..32).contains(&result.rejected_trials));
            assert_eq!(run.time().to_bits(), 0.002_f64.to_bits());
            assert!(100_f64.mul_add(i, v).abs() < 1e-10);
            let bound = if method == BackwardEuler {
                0.25 * relative.sqrt()
            } else {
                10. * relative
            };
            assert!(err < previous && err < bound, "{method:?}: {err:e}");
            previous = err;
        }
    }
    Ok(())
}

#[test]
fn one_full_cycle_resolves_phase_and_energy_in_an_lc_tank() -> Result<(), Error> {
    let c = Circuit::new([
        ("L", "out", "0", Inductor(1e-3)),
        ("C", "out", "0", Capacitor(1e-6)),
    ])?;
    let period = TAU * 1e-9_f64.sqrt();
    for method in [Trapezoidal, Gear(2), Gear(6)] {
        let mut run = c.transient_with_ic(method, &[("C", 1.)])?;
        let result = run.advance_adaptive(
            period,
            period,
            &[],
            TransientAccuracy {
                relative: 1e-7,
                ..TransientAccuracy::default()
            },
        )?;
        let v = result.point.voltage("out")?;
        let i = result.point.current("L")?;
        let energy = v.mul_add(v, 1000. * i * i);
        assert!(result.rejected_trials > 0);
        assert!((v - 1.).abs() < 1e-4 && i.abs() < 1e-5);
        assert!((energy - 1.).abs() < 1e-4);
    }
    Ok(())
}

#[test]
fn sinusoidal_zero_crossings_cannot_hide_a_whole_period() -> Result<(), Error> {
    let c = dual()?;
    let sine = Waveform::sine(0., 1., 1000., 0., 0., 0.)?;
    let mut run = c.transient(Trapezoidal)?;
    let result =
        run.advance_adaptive(0.001, 0.001, &[("V", &sine)], TransientAccuracy::default())?;
    // At one period, v=(exp(-t/tau)-1) w*tau/(1+(w*tau)^2).
    let exact = (-1_f64).exp_m1() * TAU / TAU.mul_add(TAU, 1.);
    assert!(result.accepted_steps >= 16);
    assert!((result.point.voltage("x")? - exact).abs() < 1e-4);
    assert!((result.point.current("L")? - exact / 100.).abs() < 1e-6);
    Ok(())
}

#[test]
fn rejected_edge_trials_leave_no_charge_in_the_following_pulse() -> Result<(), Error> {
    let c = dual()?;
    let pulse = Waveform::pulse(0., 1., 0.001, 0., 0., 0.001, f64::INFINITY)?;
    let expected = (1. - (-1_f64).exp()) * (-1_f64).exp();
    for method in [Trapezoidal, Gear(4)] {
        let mut run = c.transient(method)?;
        let result =
            run.advance_adaptive(0.003, 0.003, &[("V", &pulse)], TransientAccuracy::default())?;
        assert!(result.rejected_trials > 0);
        assert!((result.point.voltage("x")? - expected).abs() < 2e-4);
        assert!((result.point.current("L")? - expected / 100.).abs() < 2e-6);
    }
    Ok(())
}

#[test]
fn invalid_controls_and_exhausted_resolution_preserve_the_old_state() -> Result<(), Error> {
    let c = dual()?;
    let mut run = c.transient_with_ic(Gear(3), &[("C", 1.)])?;
    run.step(0.001, &[])?;
    let mut saved = run.clone();
    let default = TransientAccuracy::default();
    for bad in [
        TransientAccuracy {
            relative: 1.,
            ..default
        },
        TransientAccuracy {
            voltage: 0.,
            ..default
        },
        TransientAccuracy {
            current: f64::NAN,
            ..default
        },
    ] {
        assert!(run.advance_adaptive(1., 1., &[], bad).is_err());
    }
    let next = f64::from_bits(run.time().to_bits() + 1);
    assert!(run.advance_adaptive(next, 1., &[], default).is_err());
    assert_eq!(run.step(0.002, &[])?, saved.step(0.002, &[])?);
    Ok(())
}

#[test]
fn full_step_rejection_retries_from_the_same_charge_and_flux() -> Result<(), Error> {
    // For normalized time x=h/tau the Euler estimates are 1/(1+x)
    // and 1/(1+x/2)^2. The relative difference is (x/(2+x))^2.
    // 0.25 fails 0.5%, 0.125 passes but cannot trigger step growth.
    let c = dual()?;
    let mut run = c.transient_with_ic(BackwardEuler, &[("C", 1.), ("L", -0.01)])?;
    let mut reference = run.clone();
    let result = run.advance_adaptive(
        0.00025,
        0.00025,
        &[],
        TransientAccuracy {
            relative: 0.005,
            ..TransientAccuracy::default()
        },
    )?;
    assert_eq!((result.rejected_trials, result.accepted_steps), (1, 4));
    let end = 0.00025_f64;
    let half = end * 0.5;
    for time in [half * 0.5, half, half.midpoint(end)] {
        reference.step(time, &[])?;
    }
    assert_eq!(result.point, reference.step(end, &[])?);
    assert_eq!(run.step(0.0003, &[])?, reference.step(0.0003, &[])?);
    Ok(())
}
