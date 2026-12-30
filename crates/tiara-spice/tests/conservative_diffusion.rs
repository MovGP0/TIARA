//! Verify stored charge, flux and point currents separately from the step rule.
#[path = "conservative_diffusion/storage.rs"]
mod storage;

use std::f64::consts::PI;
use tiara_spice::{
    Circuit,
    Element::{Capacitor, Current, DistributedLine, Inductor, Voltage},
    Error, Integration, Rlgc,
};

const RC: Rlgc = Rlgc {
    resistance: 1.,
    capacitance: 1.,
    length: 1.,
    inductance: 0.,
    conductance: 0.,
};
const LG: Rlgc = Rlgc {
    inductance: 1.,
    conductance: 1.,
    length: 1.,
    resistance: 0.,
    capacitance: 0.,
};

#[test]
fn first_step_balances_integral_and_reports_point_current() -> Result<(), Error> {
    // Before any measurable reflection, K(t)=1/sqrt(pi*t).
    // For a linear boundary from 1 to u in time h, integral K*u
    // is 2 sqrt(h/pi) (1+2u)/3. In contrast K*u' includes the jump.
    for h in [1e-8_f64, 1e-6, 1e-4] {
        let c = Circuit::new([
            ("source", "in", "0", Voltage(1.)),
            ("cap", "a", "in", Capacitor(0.5)),
            ("cab", "b", "0", DistributedLine(["a", "0"], RC)),
        ])?;
        let mut run = c.transient_with_ic(Integration::BackwardEuler, &[])?;
        run.launch_lines(&[])?;
        let p = run.step(h, &[])?;
        let u = p.voltage("a")?;
        let q = 2. * (h / PI).sqrt() * 2.0_f64.mul_add(u, 1.) / 3.;
        let amps = 2.0_f64.mul_add(u, -1.) / (PI * h).sqrt();
        assert!((0.5_f64.mul_add(1. - u, -q)).abs() < 1e-14);
        for actual in [
            p.line_currents("cab")?[1],
            -p.current("source")?,
            -p.current("cap")?,
        ] {
            assert!(
                (actual - amps).abs() < 2e-11 * amps.abs(),
                "{actual} vs {amps}"
            );
            assert!(actual < 0.6 * q / h);
        }
    }
    Ok(())
}

#[test]
fn repeated_jumps_share_charge_and_flux_at_equilibrium() -> Result<(), Error> {
    let rc = Circuit::new([
        ("V", "in", "0", Voltage(1.)),
        ("C", "in", "a", Capacitor(0.5)),
        ("cab", "a", "0", DistributedLine(["b", "0"], RC)),
    ])?;
    let lg = Circuit::new([
        ("I", "0", "a", Current(1.)),
        ("L", "0", "a", Inductor(0.5)),
        ("cab", "a", "0", DistributedLine(["0", "0"], LG)),
    ])?;
    for method in [
        Integration::BackwardEuler,
        Integration::Trapezoidal,
        Integration::Gear(6),
    ] {
        let mut volts = rc.transient_with_ic(method, &[])?;
        let mut amps = lg.transient_with_ic(method, &[])?;
        for (start, level) in [(0., 1.), (8., -0.25), (16., 0.)] {
            volts.launch_lines(&[("V", level)])?;
            amps.launch_lines(&[("I", level)])?;
            for j in 1..=128 {
                let t = start + f64::from(j) / 16.;
                let v = volts.step(t, &[("V", level)])?;
                let i = amps.step(t, &[("I", level)])?;
                let [near, far] = i.line_currents("cab")?;
                assert!((near - v.voltage("a")?).abs() < 1e-11);
                assert!((far + v.voltage("b")?).abs() < 1e-11);
                assert!((v.current("C")? - v.line_currents("cab")?[0]).abs() < 1e-11);
                assert!((i.voltage("a")? - v.current("C")?).abs() < 1e-11);
                assert!((near - i.current("L")? - level).abs() < 1e-11);
                if j == 128 {
                    // The slowest decaying mode is below exp(-40).
                    assert!((near - level / 3.).abs() < 1e-11, "{near} {level}");
                    assert!((far + level / 3.).abs() < 1e-11);
                }
            }
        }
    }
    Ok(())
}

#[test]
fn external_bias_and_discarded_trial_leave_the_same_charge() -> Result<(), Error> {
    let build = |v, element| {
        Circuit::new([
            ("V", "in", "0", Voltage(v)),
            ("C", "in", "a", element),
            ("cab", "a", "0", DistributedLine(["b", "0"], RC)),
        ])
    };
    let bias = build(0.25, Voltage(0.))?;
    let mut history = bias
        .dispersive_history(Some(&bias.op()?))?
        .ok_or(Error::NonFinite)?;
    history.launch(build(1.25, Voltage(0.))?, &[])?;
    let c = build(1.25, Capacitor(0.5))?;
    let rejected = c
        .with_dispersive_inputs(&history, 0.2)?
        .transient_point(5., &[])?;
    let mut charge = 0.;
    let mut derivative = 0.;
    for k in 1..=160 {
        let t = f64::from(k) / 20.;
        let slope = if k == 1 { 1. } else { 2. } / (t - history.time());
        let next = build(1.25, Capacitor(0.5))?
            .with_dispersive_inputs(&history, t)?
            .transient_point(slope, &[("C", (-slope).mul_add(charge, -derivative))])?;
        history.accept(&next, false)?;
        if k == 1 {
            assert!(history.accept(&rejected, false).is_err());
        }
        charge = 0.5 * (1.25 - next.voltage("a")?);
        derivative = next.current("C")?;
        if k == 160 {
            assert!((next.voltage("b")? - 0.25 - 1. / 3.).abs() < 1e-11);
            assert!((charge - 1. / 3.).abs() < 1e-11);
        }
    }
    Ok(())
}

#[test]
fn imposed_remote_voltage_contributes_to_transferred_charge() -> Result<(), Error> {
    // With both ends prescribed, the near kernel has the constant
    // mode and 2 exp(-n²π²t). The mutual terms alternate in sign.
    // The local input ramps from 1 to u after the step. The remote
    // end steps to a constant b. Sum the algebraic tails using
    // sum(1/n²π²)=1/6, sum((-1)^n/n²π²)=-1/12 and sum(1/n⁴π⁴)=1/90.
    let b = 0.4;
    let h = 0.25_f64;
    let circuit = Circuit::new([
        ("V", "in", "0", Voltage(1.)),
        ("C", "in", "a", Capacitor(0.5)),
        ("cab", "a", "0", DistributedLine(["b", "0"], RC)),
        ("drive", "b", "0", Voltage(b)),
    ])?;
    let mut run = circuit.transient_with_ic(Integration::BackwardEuler, &[])?;
    run.launch_lines(&[])?;
    let end = run.step(h, &[])?;
    let u = end.voltage("a")?;
    let slope = (u - 1.) / h;
    let mut charge = h.mul_add(u.midpoint(1.) - b, u / 3. + b / 6. - slope / 45.);
    let mut amps = slope.mul_add(h + 1. / 3., 1. - b);
    for j in 1..=8 {
        let rate = (PI * f64::from(j)).powi(2);
        let pair = if j % 2 == 0 { 1. - b } else { 1. + b };
        let term = 2. * (-rate * h).exp() * (pair - slope / rate);
        amps += term;
        charge -= term / rate;
    }
    assert!(0.5_f64.mul_add(1. - u, -charge).abs() < 2e-12);
    assert!((end.current("C")? - amps).abs() < 2e-12);
    assert!((end.line_currents("cab")?[0] - amps).abs() < 2e-12);
    Ok(())
}
