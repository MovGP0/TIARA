//! Direct Abel integrals of the piecewise-linear boundary, before any
//! measurable reflection. This reference does not use companion weights.
use super::{
    Capacitor, Circuit, Current, DistributedLine, Error, Inductor, Integration, LG, PI, RC, Voltage,
};
use tiara_spice::{DiodeModel, Element::Diode, GEAR_HISTORY, GearStep};

fn reference(samples: &[(f64, f64)], t: f64) -> (f64, f64) {
    // A unit step followed by ramps of slope m on [a,b]. Integrate
    // K = 1/sqrt(pi t) once for current and twice for stored charge.
    let mut charge = 2. * t.sqrt();
    let mut current = t.sqrt().recip();
    for pair in samples.windows(2) {
        let [(start, left), (end, right)] = [pair[0], pair[1]];
        let slope = (right - left) / (end - start);
        let x = (t - start).sqrt();
        let y = (t - end).sqrt();
        charge = (4. / 3. * slope).mul_add(x.powi(3) - y.powi(3), charge);
        current = (2. * slope).mul_add(x - y, current);
    }
    (charge / PI.sqrt(), current / PI.sqrt())
}

fn reports() -> impl Iterator<Item = f64> {
    (1..=80).map(|i| {
        let j = f64::from(i);
        1e-4 * 0.01_f64.mul_add(j.sin(), j)
    })
}

fn near(value: f64, expected: f64, tolerance: f64) {
    assert!(
        (value - expected).abs() < tolerance,
        "{value:e} vs {expected:e}"
    );
}

#[test]
fn nonuniform_gear_preserves_charge_and_dual_flux() -> Result<(), Error> {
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
    for order in 2..=6 {
        let mut volts = rc.transient_with_ic(Integration::Gear(order), &[])?;
        let mut amps = lg.transient_with_ic(Integration::Gear(order), &[])?;
        volts.launch_lines(&[])?;
        amps.launch_lines(&[])?;
        let mut samples = vec![(0., 1.)];
        for t in reports() {
            let v = volts.step(t, &[])?;
            let i = amps.step(t, &[])?;
            let u = v.voltage("a")?;
            samples.push((t, u));
            let (q, current) = reference(&samples, t);
            near(0.5 * (1. - u), q, 2e-12);
            near(-0.5 * i.current("L")?, q, 2e-12);
            near(i.line_currents("cab")?[0], u, 2e-12);
            near(v.line_currents("cab")?[0], current, 2e-10);
            near(v.current("C")?, current, 2e-10);
            near(i.voltage("a")?, current, 2e-10);
        }
    }
    Ok(())
}

#[test]
fn reversed_parallel_branches_share_one_current_correction() -> Result<(), Error> {
    for flipped in [false, true] {
        let mut devices = [
            ("V", "in", "0", Voltage(1.)),
            ("C1", "in", "a", Capacitor(0.125)),
            ("C2", "a", "in", Capacitor(0.375)),
            ("cab", "a", "0", DistributedLine(["b", "0"], RC)),
        ];
        if flipped {
            devices.reverse();
        }
        let circuit = Circuit::new(devices)?;
        for rule in [
            Integration::BackwardEuler,
            Integration::Trapezoidal,
            Integration::Gear(6),
        ] {
            let mut run = circuit.transient_with_ic(rule, &[])?;
            run.launch_lines(&[])?;
            let mut samples = vec![(0., 1.)];
            for t in reports() {
                let v = run.step(t, &[])?;
                let u = v.voltage("a")?;
                samples.push((t, u));
                let (q, current) = reference(&samples, t);
                near(0.5 * (1. - u), q, 2e-12);
                near(v.line_currents("cab")?[0], current, 2e-10);
                near(v.current("C1")?, current / 4., 2e-10);
                near(v.current("C2")?, -0.75 * current, 2e-10);
                near(v.current("V")?, -current, 2e-10);
            }
        }
    }
    Ok(())
}

#[test]
fn parallel_diode_keeps_conduction_and_shares_the_instantaneous_slope() -> Result<(), Error> {
    let model = DiodeModel {
        capacitance: 0.3,
        grading: 0.5,
        saturation_current: 1e-14,
        junction_shunt: 0.01,
        ..Default::default()
    };
    let circuit = Circuit::new([
        ("V", "in", "0", Voltage(1.)),
        ("D", "a", "in", Diode(model)),
        ("C", "in", "a", Capacitor(0.2)),
        ("cab", "a", "0", DistributedLine(["b", "0"], RC)),
    ])?;
    for rule in [
        Integration::BackwardEuler,
        Integration::Trapezoidal,
        Integration::Gear(5),
    ] {
        let mut run = circuit.transient_with_ic(rule, &[])?;
        run.launch_lines(&[])?;
        let mut samples = vec![(0., 1.)];
        for t in reports() {
            let v = run.step(t, &[])?;
            let u = v.voltage("a")?;
            samples.push((t, u));
            let (_, current) = reference(&samples, t);
            let junction = model.junction(u - 1.)?;
            let slope = (current + junction.current) / (0.2 + junction.capacitance);
            near(v.current("C")?, 0.2 * slope, 2e-8);
            near(
                v.current("D")?,
                (-junction.capacitance).mul_add(slope, junction.current),
                2e-8,
            );
            near(v.current("C")? - v.current("D")?, current, 2e-8);
            near(-v.current("V")?, current, 2e-8);
        }
    }
    Ok(())
}

#[test]
fn two_series_legs_get_the_same_correction_as_their_equivalent_capacitance() -> Result<(), Error> {
    let circuit = Circuit::new([
        ("V", "in", "0", Voltage(1.)),
        ("C1", "in", "a", Capacitor(0.125)),
        ("C2", "in", "mid", Capacitor(0.75)),
        ("C3", "a", "mid", Capacitor(0.75)),
        ("cab", "a", "0", DistributedLine(["b", "0"], RC)),
    ])?;
    let mut run = circuit.transient_with_ic(Integration::Gear(4), &[])?;
    run.launch_lines(&[])?;
    let mut samples = vec![(0., 1.)];
    for t in reports() {
        let v = run.step(t, &[])?;
        let u = v.voltage("a")?;
        samples.push((t, u));
        let (q, current) = reference(&samples, t);
        near(0.5 * (1. - u), q, 2e-12);
        near(v.current("C1")?, 0.25 * current, 2e-10);
        near(v.current("C2")?, 0.75 * current, 2e-10);
        near(v.current("C3")?, -0.75 * current, 2e-10);
    }
    Ok(())
}

#[test]
fn external_gear_history_ignores_discarded_trials_and_survives_compression() -> Result<(), Error> {
    let build = |storage| {
        Circuit::new([
            ("V", "in", "0", Voltage(1.)),
            ("C", "in", "a", storage),
            ("cab", "a", "0", DistributedLine(["b", "0"], RC)),
        ])
    };
    let mut history = build(Capacitor(0.5))?
        .dispersive_history(None)?
        .ok_or(Error::NonFinite)?;
    history.launch(build(Voltage(0.))?, &[])?;
    let mut intervals = [0.; GEAR_HISTORY];
    let mut earlier = [0.; GEAR_HISTORY];
    let mut latest = 0.;
    let mut samples = vec![(0., 1.)];
    for (index, t) in reports().enumerate() {
        let elapsed = t - history.time();
        let trial = |end: f64| {
            let step = GearStep::new(end - history.time(), &intervals, 6)?;
            let slope = step.interval().recip();
            let offset = -slope * step.held(latest, &earlier);
            build(Capacitor(0.5))?
                .with_dispersive_gear_inputs(&history, end, step)?
                .transient_point(slope, &[("C", offset)])
        };
        let rejected = trial(t + elapsed / 2.)?;
        let point = trial(t)?;
        let gear = GearStep::new(elapsed, &intervals, 6)?;
        assert_eq!(gear.order(), (index + 1).min(6));
        assert!(
            build(Capacitor(0.5))?
                .with_dispersive_gear_inputs(&history, t, gear)?
                .transient_point(gear.interval().recip() * 1.01, &[])
                .is_err()
        );
        assert!(
            build(Capacitor(0.5))?
                .with_dispersive_gear_inputs(&history, t + elapsed, gear)
                .is_err()
        );
        history.accept(&point, false)?;
        assert!(history.accept(&rejected, false).is_err());
        intervals.rotate_right(1);
        intervals[0] = elapsed;
        earlier.rotate_right(1);
        earlier[0] = latest;
        let u = point.voltage("a")?;
        latest = 0.5 * (1. - u);
        samples.push((t, u));
        let (q, amps) = reference(&samples, t);
        near(latest, q, 2e-12);
        near(point.current("C")?, amps, 2e-10);
    }
    Ok(())
}

#[test]
fn consistent_edge_splits_only_displacement_and_rejects_conflicting_presets() -> Result<(), Error> {
    let model = DiodeModel {
        capacitance: 0.3,
        junction_shunt: 0.01,
        ..Default::default()
    };
    let junction = model.junction(-0.1)?;
    for swap in [false, true] {
        let mut devices = [
            ("V", "in", "0", Voltage(0.1)),
            ("I", "0", "a", Current(1.)),
            ("D", "a", "in", Diode(model)),
            ("C", "in", "a", Capacitor(0.2)),
            ("cab", "a", "0", DistributedLine(["b", "0"], RC)),
        ];
        if swap {
            devices.swap(2, 3);
        }
        let circuit = Circuit::new(devices)?;
        let preset = |v| circuit.transient_with_ic(Integration::Gear(3), &[("C", 0.1), ("D", v)]);
        let mut wrong = preset(0.1)?;
        assert!(
            matches!(wrong.launch_lines(&[]), Err(Error::InvalidValue(detail)) if detail.contains("inconsistent"))
        );
        near(wrong.time(), 0., f64::EPSILON);
        // An ideal 0.1 V supply balances the initial 0.1 V drop, so
        // the line has no voltage jump and this right limit is finite.
        let mut run = preset(-0.1)?;
        let right = run.settle_lines(&[])?;
        let rate = (1. - junction.current) / (0.2 + junction.capacitance);
        near(right.current("C")?, -0.2 * rate, 1e-12);
        near(
            right.current("D")?,
            junction.capacitance.mul_add(rate, junction.current),
            1e-12,
        );
    }
    Ok(())
}
