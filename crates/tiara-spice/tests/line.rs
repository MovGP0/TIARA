//! Lossless two-port checks against traveling waves, TIARA-klgf.31.
use tiara_spice::{
    Circuit, Complex64 as C,
    Element::{Line, Resistor, Voltage},
    Error, TransmissionLine,
};
const TD: f64 = 2e-9;
const Z: f64 = 50.;
const fn line() -> TransmissionLine<'static> {
    TransmissionLine {
        far: ["b", "ref"],
        impedance: Z,
        delay: TD,
    }
}
fn terminated(load: Option<f64>) -> Result<Circuit<'static>, Error> {
    let mut parts = vec![
        ("Vin", "in", "0", Voltage(1.)),
        ("Rs", "in", "a", Resistor(Z)),
        ("Vref", "ref", "0", Voltage(3.)),
        ("T", "a", "0", Line(line())),
    ];
    match load {
        Some(0.) => parts.push(("short", "b", "ref", Voltage(0.))),
        Some(r) => parts.push(("RL", "b", "ref", Resistor(r))),
        None => (),
    }
    Circuit::new(parts)
}
fn near(v: impl Into<C>, want: impl Into<C>) {
    let (a, b) = (v.into(), want.into());
    assert!((a - b).norm() < 1e-11, "{a} expected {b}");
}
#[test]
fn differential_dc_and_wave_equations() -> Result<(), Error> {
    for (load, gamma) in [
        (Some(Z), 0.),
        (None, 1.),
        (Some(0.), -1.),
        (Some(150.), 0.5),
    ] {
        let circuit = terminated(load)?;
        let dc = circuit.op()?;
        let level = f64::midpoint(1., gamma);
        near(dc.voltage("a")?, level);
        near(dc.voltage("b")?, level + 3.);
        let [input, output] = dc.line_currents("T")?;
        near(input, (1. - level) / Z);
        near(output, -input);
        near(dc.current("T")?, input);
        for f in [0., 50e6, 125e6, 250e6, 500e6] {
            let p = circuit.ac(f, &[("Vin", C::ONE), ("Vref", C::new(0., 2.))])?;
            let e = C::from_polar(1., -std::f64::consts::TAU * f * TD);
            let a = p.voltage("a")?;
            let b = p.voltage("b")? - p.voltage("ref")?;
            near(a, 0.5 * (1. + gamma * e * e));
            near(b, level * e);
            let [ia, ib] = p.line_currents("T")?;
            near(ia, (1. - a) / Z);
            near(a - Z * ia, e * (b + Z * ib));
            near(b - Z * ib, e * (a + Z * ia));
            near((a * ia.conj() + b * ib.conj()).re, 0.);
        }
    }
    Ok(())
}
#[test]
fn reversed_and_exchanged_ports_preserve_reciprocity() -> Result<(), Error> {
    let c = Circuit::new([
        ("V", "in", "0", Voltage(1.)),
        ("R", "in", "a", Resistor(Z)),
        (
            "T",
            "0",
            "b",
            Line(TransmissionLine {
                far: ["a", "0"],
                ..line()
            }),
        ),
        ("load", "b", "0", Resistor(Z)),
    ])?;
    let p = c.ac(125e6, &[("V", C::ONE)])?;
    near(p.voltage("b")?, C::new(0., 0.5));
    near(p.line_currents("T")?[1], 0.01);
    Ok(())
}
#[test]
fn invalid_parameters_floating_returns_and_open_resonance() -> Result<(), Error> {
    for (impedance, delay) in [
        (0., TD),
        (Z, -TD),
        (Z, 0.),
        (f64::NAN, TD),
        (Z, f64::INFINITY),
    ] {
        assert!(
            matches!(Circuit::new([("T","a","0",Line(TransmissionLine{impedance,delay,..line()}))]),Err(Error::InvalidValue(name)) if name=="T")
        );
    }
    let floating = Circuit::new([("R", "a", "0", Resistor(Z)), ("T", "a", "0", Line(line()))])?;
    assert!(matches!(floating.op(), Err(Error::Singular(_))));
    let open = Circuit::new([(
        "T",
        "a",
        "0",
        Line(TransmissionLine {
            far: ["b", "0"],
            ..line()
        }),
    )])?;
    for hz in [0., 250e6, 500e6] {
        assert!(matches!(open.ac(hz, &[]), Err(Error::Singular(_))));
    }
    near(open.ac(125e6, &[])?.voltage("b")?, 0.);
    Ok(())
}

#[test]
fn continuous_waves_keep_bias_and_failed_steps_do_not_advance_the_line() -> Result<(), Error> {
    use tiara_spice::Integration::Trapezoidal;
    let c = terminated(Some(Z))?;
    let mut sim = c.transient(Trapezoidal)?;
    let v = |p: &tiara_spice::Point<'_, f64>| p.voltage("b").map(|x| x - 3.);
    near(v(&sim.step(TD / 2., &[("Vin", 2.)])?)?, 0.5);
    assert!(sim.step(TD * 2., &[("Vin", 9.)]).is_err());
    near(v(&sim.step(TD, &[("Vin", 3.)])?)?, 0.5);
    let mut copy = sim.clone();
    near(v(&sim.step(TD * 1.25, &[("Vin", 3.)])?)?, 0.75);
    near(v(&sim.step(TD * 1.5, &[("Vin", 3.)])?)?, 1.);
    near(v(&copy.step(TD * 2., &[("Vin", 3.)])?)?, 1.5);
    assert!(c.transient_point(1e9, &[]).is_err());
    Ok(())
}

#[test]
fn accepted_delay_knots_have_two_limits() -> Result<(), Error> {
    let mut h = tiara_spice::LineHistory::new(TD, [1., 2.])?;
    h.record(0., [1., 2.], false)?;
    h.record(TD / 2., [3., 4.], true)?;
    h.record(TD / 2., [9., 10.], true)?;
    h.record(TD, [9., 10.], false)?;
    let t = TD * 1.5;
    let (at, jump) = h.next_event(0.).ok_or(Error::NonFinite)?;
    assert!(jump && (at - t).abs() < 1e-22);
    for (time, right, want) in [
        (TD * 1.25, true, 3.),
        (t, false, 4.),
        (t, true, 10.),
        (TD * 1.75, false, 10.),
    ] {
        near(h.incoming(time, right)?[0], want);
    }
    assert!(h.incoming(TD * 2.1, true).is_err());
    assert!(h.record(TD * 0.9, [0.; 2], true).is_err());
    Ok(())
}
