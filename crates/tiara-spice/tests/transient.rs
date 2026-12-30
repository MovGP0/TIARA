use tiara_spice::{
    Circuit,
    Element::*,
    Error,
    Integration::{BackwardEuler, Trapezoidal},
};

fn close(value: f64, expected: f64, tolerance: f64) {
    assert!(
        (value - expected).abs() <= tolerance,
        "got {value:e}, expected {expected:e}"
    );
}

#[test]
fn discontinuity_preserves_charge_and_restarts_at_the_last_accepted_time() -> Result<(), Error> {
    let circuit = Circuit::new([
        ("V", "in", "0", Voltage(0.0)),
        ("R", "in", "out", Resistor(1.0)),
        ("C", "out", "0", Capacitor(1.0)),
    ])?;
    let mut run = circuit.transient(Trapezoidal)?;
    let first = run.step(1.0, &[("V", 4.0)])?.voltage("out")?;
    close(first, 4.0 / 2.0, 1e-14);
    run.restart();
    assert!(run.step(1.0, &[]).is_err());
    // Backward Euler for a half-second discharge, then trapezoidal for 1 s.
    let second = run.step(1.5, &[])?.voltage("out")?;
    close(second, first / 1.5, 1e-14);
    close(run.step(2.5, &[])?.voltage("out")?, second / 3.0, 1e-14);
    Ok(())
}

#[test]
fn restored_history_matches_a_continuous_lc_run() -> Result<(), Error> {
    let circuit = Circuit::new([
        ("C", "out", "0", Capacitor(0.25)),
        ("L", "out", "0", Inductor(2.0)),
    ])?;
    let mut run = circuit.transient_with_ic(Trapezoidal, &[("C", 1.0)])?;
    let p = run.step(0.25, &[])?;
    let v = p.voltage("out")?;
    let mut resumed = circuit.resume_transient(
        Trapezoidal,
        0.25,
        [("C", v, p.current("C")?), ("L", p.current("L")?, v)],
    )?;
    assert_eq!(resumed.step(0.5, &[])?, run.step(0.5, &[])?);
    assert!(circuit.resume_transient(Trapezoidal, -1.0, []).is_err());
    assert!(
        circuit
            .resume_transient(Trapezoidal, 0.5, [("L", 0.0, f64::NAN)])
            .is_err()
    );
    Ok(())
}

#[test]
fn rc_step_converges_to_exponential_and_conserves_current() -> Result<(), Error> {
    let circuit = Circuit::new([
        ("V", "in", "0", Voltage(0.0)),
        ("R", "in", "out", Resistor(1000.0)),
        ("C", "out", "0", Capacitor(1e-6)),
    ])?;
    for (method, tol) in [(BackwardEuler, 1e-3), (Trapezoidal, 3e-6)] {
        let mut sim = circuit.transient(method)?;
        for k in 1..=2000 {
            let time = f64::from(k) * 1e-6;
            let p = sim.step(time, &[("V", 5.0)])?;
            close(p.voltage("out")?, 5.0 * (1.0 - (-time / 1e-3).exp()), tol);
            close(p.current("C")?, -p.current("V")?, 1e-13);
        }
    }
    Ok(())
}

#[test]
fn initial_voltage_and_inductor_current_decay_with_the_correct_polarity() -> Result<(), Error> {
    let circuit = Circuit::new([
        ("C", "cap", "0", Capacitor(2e-6)),
        ("R1", "cap", "0", Resistor(500.0)),
        ("L", "coil", "0", Inductor(0.1)),
        ("R2", "coil", "0", Resistor(100.0)),
    ])?;
    let mut sim = circuit.transient_with_ic(Trapezoidal, &[("C", 4.0), ("L", 0.02)])?;
    for k in 1..=1000 {
        let time = f64::from(k) * 1e-6;
        let p = sim.step(time, &[])?;
        let decay = (-time / 1e-3).exp();
        close(p.voltage("cap")?, 4.0 * decay, 3e-6);
        close(p.current("L")?, 0.02 * decay, 2e-8);
        close(p.voltage("coil")?, -2.0 * decay, 2e-6);
        close(p.current("C")?, -p.current("R1")?, 1e-13);
    }
    Ok(())
}

#[test]
fn lc_tank_exchanges_energy_and_rejected_steps_do_not_advance_history() -> Result<(), Error> {
    let c = 1e-6;
    let l = 1e-3;
    let circuit = Circuit::new([
        ("L", "out", "0", Inductor(l)),
        ("C", "out", "0", Capacitor(c)),
    ])?;
    let mut sim = circuit.transient_with_ic(Trapezoidal, &[("C", 1.0)])?;
    let dt = std::f64::consts::TAU * (l * c).sqrt() / 4000.0;
    for k in 1..=4000 {
        let t = f64::from(k) * dt;
        assert!(sim.step(t, &[("C", 9.0)]).is_err());
        let p = sim.step(t, &[])?;
        assert!(sim.step(t, &[]).is_err());
        let voltage = p.voltage("out")?;
        let current = p.current("L")?;
        close(voltage, (t / (l * c).sqrt()).cos(), 4e-6);
        close(
            (l * current).mul_add(current, c * voltage * voltage),
            c,
            3e-12,
        );
    }
    Ok(())
}

#[test]
fn dc_bias_is_distinct_from_zero_initial_conditions_and_steps_can_vary() -> Result<(), Error> {
    let c = Circuit::new([
        ("V", "in", "0", Voltage(1.0)),
        ("R", "in", "out", Resistor(2.0)),
        ("C", "out", "0", Capacitor(0.5)),
    ])?;
    let mut biased = c.transient(BackwardEuler)?;
    let mut empty = c.transient_with_ic(BackwardEuler, &[])?;
    close(biased.step(1.0, &[])?.voltage("out")?, 1.0, 1e-12);
    close(empty.step(1.0, &[])?.voltage("out")?, 0.5, 1e-12);
    close(
        empty.step(3.0, &[])?.voltage("out")?,
        1.0 - 0.5 / 3.0,
        1e-12,
    );
    assert!(c.transient_with_ic(BackwardEuler, &[("R", 1.0)]).is_err());
    assert!(
        c.transient_with_ic(BackwardEuler, &[("C", 1.0), ("C", 2.0)])
            .is_err()
    );
    Ok(())
}

#[test]
fn charge_overflow_rejects_the_step_without_changing_history() -> Result<(), Error> {
    let c = Circuit::new([
        ("V", "in", "0", Voltage(0.0)),
        ("C", "in", "0", Capacitor(4.0)),
    ])?;
    let mut sim = c.transient(BackwardEuler)?;
    assert_eq!(sim.step(8.0, &[("V", 1e308)]), Err(Error::NonFinite));
    close(sim.step(8.0, &[("V", 2.0)])?.current("C")?, 1.0, 1e-12);
    Ok(())
}
