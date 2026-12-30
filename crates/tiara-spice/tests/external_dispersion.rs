//! Check externally scheduled line histories with independent port returns.
use tiara_spice::{
    Circuit,
    Element::{DistributedLine, Resistor, Voltage},
    Error, Integration, Rlgc,
};

const T: f64 = 5e-9;
const Z: f64 = 50.;
fn cable(r: f64, g: f64) -> Rlgc {
    Rlgc {
        length: 1.,
        resistance: r,
        inductance: Z * T,
        conductance: g,
        capacitance: T / Z,
    }
}
fn build(source: f64, model: Rlgc, reverse: bool) -> Result<Circuit<'static>, Error> {
    let (near, far) = if reverse {
        (["b", "ref"], ["a", "0"])
    } else {
        (["a", "0"], ["b", "ref"])
    };
    Circuit::new([
        ("V", "in", "0", Voltage(source)),
        ("ref", "ref", "0", Voltage(3.)),
        ("Rs", "in", "a", Resistor(Z)),
        ("line", near[0], near[1], DistributedLine(far, model)),
        ("Rl", "b", "ref", Resistor(Z)),
    ])
}

#[test]
fn matched_step_has_a_causal_attenuated_front_in_either_direction() -> Result<(), Error> {
    for (r, g) in [(25., 0.), (0., 0.02), (20., 0.002)] {
        let model = cable(r, g);
        let delay = model.dispersive_delay().ok_or(Error::NonFinite)?;
        assert!((delay / T - 1.).abs() < 1e-14);
        for reverse in [true, false] {
            let base = build(0.25, model, reverse)?;
            let bias = base.op()?;
            let initial = bias.voltage("b")?;
            let mut h = base
                .dispersive_history(Some(&bias))?
                .ok_or(Error::NonFinite)?;
            let start = build(1.25, model, reverse)?
                .with_dispersive_inputs(&h, 0.)?
                .op()?;
            h.accept(&start, true)?;
            let (time, corner, jump) = h.boundary(2. * T);
            assert!(corner && jump);
            assert_eq!(time.to_bits(), delay.to_bits());
            let left = build(1.25, model, reverse)?
                .with_dispersive_inputs(&h, time)?
                .transient_point(time.recip(), &[])?;
            assert!((left.voltage("b")? - initial).abs() < 2e-13);
            h.accept(&left, corner)?;
            let right = build(1.25, model, reverse)?
                .with_dispersive_inputs(&h, time)?
                .op()?;
            let front = 0.5 * (-0.5 * (g.mul_add(Z, r / Z))).exp();
            assert!((right.voltage("b")? - initial - front).abs() < 2e-13);
            assert!(right.current("ref")?.abs() < 1e-14);
            h.accept(&right, true)?;
        }
    }
    Ok(())
}

#[test]
fn caller_and_internal_scheduler_agree_on_ramps_after_retries() -> Result<(), Error> {
    let model = cable(3., 0.02);
    let base = build(0.25, model, true)?;
    let mut run = base.transient(Integration::Trapezoidal)?;
    let mut h = base
        .dispersive_history(Some(&base.op()?))?
        .ok_or(Error::NonFinite)?;
    let delay = model.dispersive_delay().ok_or(Error::NonFinite)?;
    for i in 1..=16 {
        let (t, corner, _) = h.boundary(f64::from(i) * delay / 4.);
        let source = (t / delay).mul_add(0.25, 0.25);
        let dt = t - h.time();
        let other = build(10., model, true)?
            .with_dispersive_inputs(&h, t)?
            .transient_point(1. / dt, &[])?;
        let mut discarded = h.clone();
        discarded.accept(&other, corner)?;
        let point = build(source, model, true)?
            .with_dispersive_inputs(&h, t)?
            .transient_point(2. / dt, &[])?;
        let expected = run.step(t, &[("V", source)])?;
        for node in ["a", "b"] {
            assert!((point.voltage(node)? - expected.voltage(node)?).abs() < 1e-13);
        }
        h.accept(&point, corner)?;
        assert!(h.accept(&other, false).is_err());
        assert!(discarded.accept(&point, false).is_err());
    }
    Ok(())
}

#[test]
fn refuse_unrelated_state_wrong_analysis_and_missed_arrivals() -> Result<(), Error> {
    let model = cable(12., 0.);
    let base = build(0., model, false)?;
    assert!(
        base.dispersive_history(Some(&build(1., model, false)?.op()?))
            .is_err()
    );
    assert!(
        build(0., cable(0., 0.), false)?
            .dispersive_history(None)?
            .is_none()
    );
    let mut h = base.dispersive_history(None)?.ok_or(Error::NonFinite)?;
    for t in [-T, 2. * T, f64::NAN] {
        assert!(
            build(0., model, false)?
                .with_dispersive_inputs(&h, t)
                .is_err()
        );
    }
    assert!(
        build(0., model, true)?
            .with_dispersive_inputs(&h, T / 2.)
            .is_err()
    );
    assert!(
        build(0., cable(10., 0.), false)?
            .with_dispersive_inputs(&h, T / 2.)
            .is_err()
    );
    let trial = base.with_dispersive_inputs(&h, T / 2.)?;
    assert!(trial.ac(1e6, &[]).is_err());
    assert!(trial.noise("V", "b", "ref").is_err());
    assert!(trial.transient(Integration::Trapezoidal).is_err());
    assert!(trial.op().is_err());
    assert!(trial.transient_trial(T, 2. / T, &[], &[], &[]).is_err());
    let point = trial.transient_point(2. / T, &[])?;
    h.accept(&point, false)?;
    assert!(h.accept(&point, false).is_err());
    assert!(h.hold_until(T / 4.).is_err());
    assert_eq!(h.time().to_bits(), (T / 2.).to_bits());
    Ok(())
}
