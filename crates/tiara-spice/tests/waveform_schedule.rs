//! Automatic source corner handling and passive circuit solutions.
use tiara_spice::{Circuit, Element::*, Error, Integration::*, Waveform};

fn close(value: f64, want: f64, tol: f64) {
    assert!((value - want).abs() < tol, "{value} vs {want}");
}

fn network() -> Result<Circuit<'static>, Error> {
    Circuit::new([
        ("V", "in", "0", Voltage(0.)),
        ("R", "in", "x", Resistor(1000.)),
        ("C", "x", "0", Capacitor(1e-6)),
        ("RL", "in", "y", Resistor(100.)),
        ("L", "y", "0", Inductor(0.1)),
    ])
}

#[test]
fn a_triangle_between_reports_reaches_both_storage_elements() -> Result<(), Error> {
    let c = network()?;
    let wave = Waveform::pwl([(0., 0.), (1e-3, 0.), (1.1e-3, 1.), (1.2e-3, 0.), (2e-3, 0.)])?;
    // The triangular source is a sum of three offset ramps. Integrate
    // exp(-(t-s)/tau) * V(s) / tau to the observation time of 2 ms.
    let target = 10. * (-1_f64).exp() * 0.1_f64.exp_m1().powi(2);
    for method in [BackwardEuler, Trapezoidal, Gear(4)] {
        let mut run = c.transient(method)?;
        let mut coarse = run.clone();
        let p = coarse.advance_waveforms(0.002, 0.002, &[("V", &wave)])?;
        assert!(p.voltage("x")? > 0. && p.current("L")? > 0.);
        let out = run.advance_waveforms(0.002, 3e-6, &[("V", &wave)])?;
        close(out.voltage("x")?, target, 1e-4);
        close(out.current("L")?, target / 100., 1e-6);
    }
    Ok(())
}

#[test]
fn square_pulse_is_integrated_from_the_left_then_restarts() -> Result<(), Error> {
    let c = network()?;
    let wave = Waveform::pulse(0., 1., 0.001, 0., 0., 0.001, 0.003)?;
    for method in [BackwardEuler, Trapezoidal, Gear(6)] {
        let mut run = c.transient(method)?;
        let mut at = |time| run.advance_waveforms(time, 1., &[("V", &wave)]);
        close(at(0.001)?.voltage("x")?, 0., 1e-12);
        let edge = at(0.002)?;
        close(edge.voltage("in")?, 1., 1e-12);
        close(edge.voltage("x")?, 0.5, 1e-12);
        close(at(0.003)?.voltage("x")?, 0.25, 1e-12);
    }
    Ok(())
}

#[test]
fn no_step_skips_a_short_pulse_or_merges_neighbouring_pwl_edges() -> Result<(), Error> {
    let c = network()?;
    let width = 1e-12;
    let wave = Waveform::pulse(0., 1., 0.001, 0., 0., width, f64::INFINITY)?;
    let line = Waveform::pwl([
        (0.001, 0.),
        (0.001 + width, 1.),
        (2_f64.mul_add(width, 0.001), 0.),
    ])?;
    for source in [&wave, &line] {
        let mut run = c.transient(BackwardEuler)?;
        let out = run.advance_waveforms(0.002, 0.002, &[("V", source)])?;
        // Width << tau. One 1 ps charging step, then one tau of Euler decay.
        close(out.voltage("x")?, 0.5 * width / 0.001, 1e-15);
    }
    Ok(())
}

#[test]
fn periodic_edges_remain_distinct_after_many_cycles() -> Result<(), Error> {
    let c = network()?;
    let period = 0.1;
    let delay = 0.03;
    let wave = Waveform::pulse(0., 1., delay, 0., 0., 0.012, period)?;
    for k in [3_f64, 17., 1e6] {
        let base = k.mul_add(period, delay);
        let mut run = c.resume_transient(Gear(2), base - 0.01, [])?;
        let p = run.advance_waveforms(base + 0.012, 0.1, &[("V", &wave)])?;
        close(p.voltage("x")?, 12. / 13., 2e-9);
        let after = run.advance_waveforms(base + 0.013, 0.1, &[("V", &wave)])?;
        close(after.voltage("x")?, 6. / 13., 1e-8);
    }
    Ok(())
}

#[test]
fn ramp_reversal_restarts_the_capacitor_derivative() -> Result<(), Error> {
    let c = Circuit::new([("V", "x", "0", Voltage(0.)), ("C", "x", "0", Capacitor(2.))])?;
    let ramp = Waveform::pwl([(0., 0.), (1., 3.), (2., 2.)])?;
    for method in [Trapezoidal, Gear(4)] {
        let mut run = c.transient(method)?;
        let p = run.advance_waveforms(1.5, 0.125, &[("V", &ramp)])?;
        close(p.current("C")?, -2., 1e-12);
    }
    Ok(())
}

#[test]
fn invalid_limits_and_late_errors_roll_back_the_whole_advance() -> Result<(), Error> {
    let c = network()?;
    let mut run = c.transient(Gear(3))?;
    let mut original = run.clone();
    let wave = Waveform::pwl([(0., 0.), (0.25, -1e308), (0.5, 1e308)])?;
    for limit in [0., -1., 1e-9, f64::NAN, f64::INFINITY] {
        assert!(run.advance_waveforms(1., limit, &[]).is_err());
    }
    assert!(run.advance_waveforms(1., 0.1, &[("V", &wave)]).is_err());
    assert_eq!(run.time().to_bits(), 0_f64.to_bits());
    assert_eq!(
        run.step(0.001, &[("V", 1.)])?,
        original.step(0.001, &[("V", 1.)])?
    );
    Ok(())
}

#[test]
fn jumps_must_respect_voltage_loops_and_current_cutsets() -> Result<(), Error> {
    let wave = Waveform::pulse(0., 1., 1., 0., 0., 1., f64::INFINITY)?;
    for (source, storage) in [(Voltage(0.), Capacitor(1.)), (Current(0.), Inductor(1.))] {
        let c = Circuit::new([("U", "x", "0", source), ("X", "x", "0", storage)])?;
        let mut run = c.transient_with_ic(Gear(2), &[])?;
        assert!(
            matches!(run.advance_waveforms(1.5,1.5,&[("U",&wave)]),Err(Error::InvalidValue(why)) if why.contains("jump"))
        );
        assert_eq!(run.time().to_bits(), 0_f64.to_bits());
    }
    // A common-mode jump on both terminals leaves capacitor voltage alone.
    let c = Circuit::new([
        ("A", "x", "0", Voltage(0.)),
        ("B", "y", "0", Voltage(0.)),
        ("C", "x", "y", Capacitor(1.)),
    ])?;
    let mut run = c.transient(Trapezoidal)?;
    let p = run.advance_waveforms(1.5, 1.5, &[("A", &wave), ("B", &wave)])?;
    close(p.current("C")?, 0., 1e-12);
    Ok(())
}
