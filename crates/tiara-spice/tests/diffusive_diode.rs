//! Diode charge constraints at diffusive RC and dual LG line edges.
use tiara_spice::{
    Circuit, DiodeModel,
    Element::{Current, Diode, DistributedLine, Resistor, Vccs, Voltage},
    Error, Integration, Rlgc,
};

const RC: Rlgc = Rlgc {
    length: 1.,
    resistance: 1.,
    capacitance: 1.,
    inductance: 0.,
    conductance: 0.,
};

const LG: Rlgc = Rlgc {
    length: 1.,
    resistance: 0.,
    capacitance: 0.,
    inductance: 1.,
    conductance: 1.,
};

fn diode(rs: f64, cj: f64, tt: f64) -> DiodeModel {
    DiodeModel {
        resistance: rs,
        capacitance: cj,
        transit_time: tt,
        saturation_current: 1e-3,
        junction_shunt: 0.,
        ..DiodeModel::default()
    }
}

fn transport(m: DiodeModel, v: f64) -> f64 {
    m.saturation_current
        * (v / (1.380_649e-23 * m.kelvin / 1.602_176_634e-19 * m.emission)).exp_m1()
}

#[test]
fn biased_rc_line_holds_both_voltages_and_integrates_the_load_charge() -> Result<(), Error> {
    for (rs, cj, tt) in [(0., 0.2, 0.), (0.5, 0.2, 0.1), (0.5, 0., 0.), (0., 0., 0.1)] {
        let model = diode(rs, cj, tt);
        let circuit = Circuit::new([
            ("V", "in", "0", Voltage(0.5)),
            ("Rs", "in", "a", Resistor(1.)),
            ("cab", "a", "0", DistributedLine(["b", "0"], RC)),
            ("D", "b", "0", Diode(model)),
        ])?;
        let mut run = circuit.transient(Integration::Trapezoidal)?;
        let left = run.step(0.25, &[("V", 0.5)])?;
        let right = run.settle_lines(&[("V", 1.)])?;
        for n in ["a", "b"] {
            assert!((right.voltage(n)? - left.voltage(n)?).abs() < 1e-13);
        }
        assert!((right.current("D")? - left.current("D")?).abs() < 1e-13);
        let [near, far] = right.line_currents("cab")?;
        assert!((far + right.current("D")?).abs() < 1e-12);
        assert!((near - (1. - right.voltage("a")?)).abs() < 1e-12);
        // The first Euler interval must integrate the displacement current.
        let dt = 0.125;
        let next = run.step(0.25 + dt, &[("V", 1.)])?;
        let (i, v0) = (
            next.current("D")?,
            rs.mul_add(-right.current("D")?, right.voltage("b")?),
        );
        let v = rs.mul_add(-i, next.voltage("b")?);
        let charge = |v: f64| tt.mul_add(transport(model, v), 2. * cj * (1. - (1. - v).sqrt()));
        assert!(v > v0 && v < 0.5);
        assert!(
            dt.mul_add(transport(model, v) - i, charge(v) - charge(v0))
                .abs()
                < 1e-11
        );
    }
    Ok(())
}

#[test]
fn lg_current_step_splits_between_resistor_and_series_resistance() -> Result<(), Error> {
    for rs in [0., 0.25, 1.] {
        let model = diode(rs, 0.3, 0.);
        let circuit = Circuit::new([
            ("I", "0", "a", Current(0.1)),
            ("R", "a", "0", Resistor(2.)),
            ("tx", "a", "0", DistributedLine(["0", "0"], LG)),
            ("D", "a", "0", Diode(model)),
        ])?;
        let mut run = circuit.transient(Integration::Trapezoidal)?;
        let left = run.step(0.5, &[("I", 0.1)])?;
        let right = run.settle_lines(&[("I", 0.6)])?;
        let (dv, di) = (
            right.voltage("a")? - left.voltage("a")?,
            right.current("D")? - left.current("D")?,
        );
        assert!((right.line_currents("tx")?[0] - left.line_currents("tx")?[0]).abs() < 1e-13);
        assert!(rs.mul_add(-di, dv).abs() < 1e-12 && (dv / 2. + di - 0.5).abs() < 1e-12);
        let point = run.step(0.625, &[("I", 0.6)])?;
        let i = point.current("D")?;
        let v = rs.mul_add(-i, point.voltage("a")?);
        assert!((i + point.line_currents("tx")?[0] + point.voltage("a")? / 2. - 0.6).abs() < 1e-12);
        assert!(v > 0. && v < 0.5);
        assert!(
            0.125_f64
                .mul_add(transport(model, v) - i, 0.6 * (1. - (1. - v).sqrt()))
                .abs()
                < 1e-11
        );
    }
    Ok(())
}

#[test]
fn parallel_rc_junction_takes_the_current_step_unless_isolated_by_a_lead() -> Result<(), Error> {
    for rs in [0., 0.25] {
        for step in [-0.1, 0.1] {
            let c = Circuit::new([
                ("I", "0", "a", Current(0.)),
                ("cab", "a", "0", DistributedLine(["b", "0"], RC)),
                ("D", "a", "0", Diode(diode(rs, 0.2, 0.1))),
                ("R", "b", "0", Resistor(2.)),
            ])?;
            let mut run = c.transient_with_ic(Integration::Gear(2), &[])?;
            let p = run.settle_lines(&[("I", step)])?;
            // At high frequency the junction's 1/s impedance is
            // smaller than the line's 1/sqrt(s), unless Rs intervenes.
            let expected = if rs == 0. { step } else { 0. };
            assert!(p.voltage("a")?.abs() < 1e-13);
            assert!((p.current("D")? - expected).abs() < 1e-13);
            let [near, far] = p.line_currents("cab")?;
            assert!((near + expected - step).abs() < 1e-13 && far.abs() < 1e-13);
        }
    }
    Ok(())
}

#[test]
fn inconsistent_drive_and_singular_controls_do_not_commit_line_history() -> Result<(), Error> {
    for controlled in [false, true] {
        let c = Circuit::new([
            ("V", "a", "0", Voltage(0.)),
            ("cab", "a", "0", DistributedLine(["b", "0"], RC)),
            (
                "D",
                if controlled { "b" } else { "a" },
                "0",
                Diode(diode(0., 0.2, 0.)),
            ),
            (
                "load",
                "b",
                "0",
                if controlled {
                    Vccs("a", "0", 0.01)
                } else {
                    Resistor(1.)
                },
            ),
        ])?;
        let mut run = c.transient(Integration::Trapezoidal)?;
        run.step(0.25, &[])?;
        let mut clean = run.clone();
        let drives = [("V", 1.)];
        assert!(run.settle_lines(&drives).is_err());
        assert!(run.launch_lines(&drives).is_err());
        for t in [0.3, 0.5, 2.] {
            let a = run.step(t, &[])?;
            let b = clean.step(t, &[])?;
            assert_eq!(a.current("D")?.to_bits(), b.current("D")?.to_bits());
            assert_eq!(
                a.line_currents("cab")?.map(f64::to_bits),
                b.line_currents("cab")?.map(f64::to_bits)
            );
        }
    }
    Ok(())
}

#[test]
fn singular_launch_with_a_diode_load_only_publishes_finite_samples() -> Result<(), Error> {
    for (model, from, to, source) in [(RC, "a", "0", Voltage(0.)), (LG, "0", "a", Current(0.))] {
        for cj in [0., 0.2] {
            let c = Circuit::new([
                ("input", from, to, source),
                ("cab", "a", "0", DistributedLine(["b", "0"], model)),
                ("D", "b", "0", Diode(diode(0.5, cj, 0.))),
            ])?;
            let mut run = c.transient(Integration::BackwardEuler)?;
            let mut clean = run.clone();
            let drive = [("input", 0.1)];
            assert!(
                matches!(run.settle_lines(&drive),Err(Error::InvalidValue(msg)) if msg.contains("singular diffusive step"))
            );
            run.launch_lines(&drive)?;
            clean.launch_lines(&drive)?;
            for time in [1e-6, 0.05, 0.1, 0.2] {
                let p = run.step(time, &drive)?;
                let q = clean.step(time, &drive)?;
                assert_eq!(p.current("D")?.to_bits(), q.current("D")?.to_bits());
                assert!((p.line_currents("cab")?[1] + p.current("D")?).abs() < 1e-12);
                if time < 1e-5 {
                    assert!(p.current("D")?.abs() < 1e-10);
                } else {
                    assert!(p.current("D")? > 0.);
                }
            }
        }
    }
    Ok(())
}

#[test]
fn external_launch_requires_a_held_voltage_for_a_dynamic_junction() -> Result<(), Error> {
    let c = |d| {
        Circuit::new([
            ("V", "in", "0", Voltage(1.)),
            ("D", "a", "in", d),
            ("cab", "a", "0", DistributedLine(["b", "0"], RC)),
        ])
    };
    let junction = Diode(diode(0., 0.1, 0.));
    let mut history = c(junction)?
        .dispersive_history(None)?
        .ok_or(Error::NonFinite)?;
    assert!(
        matches!(history.launch(c(junction)?, &[]), Err(Error::InvalidValue(msg)) if msg.contains("D needs held storage"))
    );
    let response = history.launch_with_sample(c(Voltage(0.))?, &[])?;
    assert!(response.point.is_none());
    let cancelled = history.launch_with_sample(c(Voltage(0.))?, &[("V", 0.)])?;
    let point = cancelled.point.ok_or(Error::NonFinite)?;
    assert!(point.voltage("a")?.abs() < 1e-14);
    Ok(())
}
