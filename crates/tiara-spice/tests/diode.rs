use tiara_spice::{Circuit, Complex64 as C, DiodeModel, Element::*, Error, Sweep};

const VT: f64 = 1.380_649e-23 * 300.15 / 1.602_176_634e-19;
const GMIN: f64 = 1e-12;

fn close(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() <= 1e-9_f64.mul_add(expected.abs(), 1e-13),
        "{actual:e} != {expected:e}"
    );
}

#[test]
fn constructed_forward_bias_and_ac_use_the_same_internal_junction() -> Result<(), Error> {
    for injection in [1e-6_f64, 1e-3, 0.2] {
        let model = DiodeModel {
            saturation_current: 2e-12,
            emission: 1.6,
            resistance: 5.,
            capacitance: 20e-12,
            transit_time: 5e-9,
            ..DiodeModel::default()
        };
        let scale = model.emission * VT;
        let vj = scale * (injection / model.saturation_current).ln_1p();
        let current = GMIN.mul_add(vj, injection);
        let rail = (1000. + model.resistance).mul_add(current, vj);
        let circuit = Circuit::new([
            ("Drive", "in", "0", Voltage(rail)),
            ("R", "in", "out", Resistor(1000.)),
            ("LED", "out", "0", Diode(model)),
        ])?;
        let point = circuit.op()?;
        close(point.current("LED")?, current);
        close(point.current("Drive")?, -current);
        close(point.voltage("out")?, model.resistance.mul_add(current, vj));
        let slope = (injection + model.saturation_current) / scale;
        let g = slope + GMIN;
        let cj = if vj < 0.5 {
            model.capacitance / (1. - vj).sqrt()
        } else {
            model.capacitance * std::f64::consts::SQRT_2 * (0.5 + vj)
        };
        for hz in [0., 1e6, 100e6] {
            let ac = circuit.ac(hz, &[("Drive", C::ONE)])?;
            let y = C::new(
                g,
                std::f64::consts::TAU * hz * model.transit_time.mul_add(slope, cj),
            );
            let z = model.resistance + C::ONE / y;
            let expected = z / (1000. + z);
            close(ac.voltage("out")?.re, expected.re);
            close(ac.voltage("out")?.im, expected.im);
            close(ac.current("LED")?.re, -ac.current("Drive")?.re);
            close(ac.current("LED")?.im, -ac.current("Drive")?.im);
        }
    }
    Ok(())
}

#[test]
fn reverse_breakdown_and_ordinary_bias_satisfy_kcl_over_a_sweep() -> Result<(), Error> {
    let model = DiodeModel {
        breakdown: Some(5.),
        resistance: 10.,
        ..DiodeModel::default()
    };
    let circuit = Circuit::new([
        ("V", "in", "0", Voltage(0.)),
        ("R", "in", "out", Resistor(1000.)),
        ("D", "out", "0", Diode(model)),
    ])?;
    for sample in circuit.dc("V", Sweep::linear(-10., 2., 0.125)?)? {
        let (input, p) = sample?;
        let current = p.current("D")?;
        let terminal = p.voltage("out")?;
        close(current, (input - terminal) / 1000.);
        let vj = (-model.resistance).mul_add(current, terminal);
        close(model.junction(vj)?.current, current);
        if input < -7. {
            assert!((-5.2..-5.).contains(&vj));
        }
    }
    close(circuit.op()?.voltage("out")?, 0.);
    Ok(())
}

#[test]
fn invalid_models_floating_networks_and_numerical_failure_return_errors() -> Result<(), Error> {
    let model = DiodeModel::default();
    for invalid in [
        DiodeModel {
            emission: 0.,
            ..model
        },
        DiodeModel {
            resistance: -1.,
            ..model
        },
        DiodeModel {
            grading: 1.,
            ..model
        },
        DiodeModel {
            capacitance: f64::NAN,
            ..model
        },
    ] {
        assert!(matches!(
            Circuit::new([("D", "in", "0", Diode(invalid))]),
            Err(Error::InvalidValue(_))
        ));
    }
    let floating = Circuit::new([
        ("D", "a", "b", Diode(model)),
        ("V", "circuit", "0", Voltage(2.)),
    ])?;
    assert!(matches!(floating.op(), Err(Error::Singular(_))));
    let extreme = Circuit::new([
        ("D", "a", "0", Diode(model)),
        ("V", "a", "0", Voltage(100.)),
    ])?;
    assert!(matches!(
        extreme.op(),
        Err(Error::NonFinite | Error::NoConvergence(_))
    ));
    Ok(())
}

#[test]
fn diode_displacement_current_uses_accepted_charge_history_and_restart() -> Result<(), Error> {
    use tiara_spice::Integration::{BackwardEuler, Trapezoidal};
    let model = DiodeModel {
        capacitance: 1e-9,
        transit_time: 5e-9,
        ..DiodeModel::default()
    };
    let circuit = Circuit::new([
        ("Drive", "a", "0", Voltage(0.1)),
        ("D", "a", "0", Diode(model)),
    ])?;
    for method in [BackwardEuler, Trapezoidal] {
        let mut sim = circuit.transient(method)?;
        let mut previous = model.junction(0.1)?;
        let mut displacement = 0.;
        let mut time = 0.;
        for (index, v) in [0.2, 0.54, 0.57, 0.1].into_iter().enumerate() {
            if index == 2 {
                sim.restart();
                assert!(sim.step(time + 1e-6, &[("Drive", 100.)]).is_err());
            }
            let now = model.junction(v)?;
            let trap = index != 0 && index != 2 && method == Trapezoidal;
            let delta = (now.charge - previous.charge) / 1e-6;
            displacement = if trap {
                2.0_f64.mul_add(delta, -displacement)
            } else {
                delta
            };
            time += 1e-6;
            let p = sim.step(time, &[("Drive", v)])?;
            close(p.current("D")?, now.current + displacement);
            close(p.current("D")?, -p.current("Drive")?);
            previous = now;
        }
    }
    let mut resumed = circuit.resume_transient(Trapezoidal, 1e-6, [("D", 0.3, 1e-6)])?;
    let p = resumed.step(2e-6, &[("Drive", 0.3)])?;
    close(p.current("D")?, model.junction(0.3)?.current - 1e-6);
    Ok(())
}

#[test]
fn antiparallel_junctions_obey_kcl_and_odd_symmetry_under_large_steps() -> Result<(), Error> {
    let d = DiodeModel {
        resistance: 2.,
        ..DiodeModel::default()
    };
    let c = Circuit::new([
        ("drive", "in", "0", Voltage(0.)),
        ("R", "in", "a", Resistor(1000.)),
        ("A", "a", "0", Diode(d)),
        ("B", "0", "a", Diode(d)),
    ])?;
    let mut samples = Vec::new();
    for sample in c.dc("drive", Sweep::linear(-100., 100., 5.)?)? {
        let (input, p) = sample?;
        let v = p.voltage("a")?;
        close((input - v) / 1000., p.current("A")? - p.current("B")?);
        samples.push(v);
    }
    for (a, b) in samples.iter().zip(samples.iter().rev()) {
        close(*a, -*b);
    }
    Ok(())
}

#[test]
fn trial_integrator_offsets_apply_to_junction_charge_without_mutating_bias() -> Result<(), Error> {
    let d = DiodeModel {
        capacitance: 1e-9,
        grading: 0.,
        ..Default::default()
    };
    let c = Circuit::new([
        ("V", "in", "0", Voltage(-1.)),
        ("D", "in", "0", Diode(d)),
        ("C", "in", "0", Capacitor(3e-9)),
        ("L", "out", "0", Inductor(2e-6)),
        ("R", "in", "out", Resistor(10.)),
    ])?;
    let slope = 1e6;
    let j = d.junction(-1.)?;
    let step = c.transient_point(slope, &[("D", 2e-4), ("C", 1e-4), ("L", 0.5)])?;
    close(
        step.current("D")?,
        slope.mul_add(j.charge, j.current) + 2e-4,
    );
    close(step.current("C")?, slope.mul_add(-3e-9, 1e-4));
    close(step.current("L")?, (-1. - 0.5) / slope.mul_add(2e-6, 10.));
    close(c.op()?.current("D")?, j.current);
    for offsets in [
        vec![("D", 1.), ("D", 2.)],
        vec![("R", 1.)],
        vec![("missing", 1.)],
        vec![("C", f64::NAN)],
    ] {
        assert!(c.transient_point(slope, &offsets).is_err());
    }
    for k in [0., -1., f64::INFINITY] {
        assert!(c.transient_point(k, &[]).is_err());
    }
    Ok(())
}

#[test]
fn reverse_diffusion_slope_and_current_follow_the_same_exponential() -> Result<(), Error> {
    for emission in [1., 1.7] {
        let model = DiodeModel {
            saturation_current: 1e-7,
            emission,
            ..DiodeModel::default()
        };
        let scale = emission * VT;
        for multiple in [-2.999_999, -3., -3.000_001, -4., -8., -12.] {
            let v = scale * multiple;
            let state = model.junction(v)?;
            let forward = model.saturation_current * multiple.exp();
            let physical = (-GMIN).mul_add(v, state.current);
            assert!(((physical + model.saturation_current) / forward - 1.).abs() < 1e-10);
            let slope = state.conductance - GMIN;
            assert!((slope * scale / forward - 1.).abs() < 1e-12);
            let h = scale * 1e-4;
            let plus = model.junction(v + h)?.current;
            let minus = model.junction(v - h)?.current;
            assert!(((plus - minus) / (2. * h * state.conductance) - 1.).abs() < 5e-7);
        }
    }
    Ok(())
}
