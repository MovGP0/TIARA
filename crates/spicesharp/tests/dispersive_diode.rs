//! Junction charge and KCL at a lossy line's leading edge.
use spicesharp::{
    Circuit, DiodeModel,
    Element::{Diode, DistributedLine, Resistor, Voltage},
    Error, Integration, Rlgc, Waveform,
};

const LINE: Rlgc = Rlgc {
    length: 1.,
    inductance: 1.,
    capacitance: 1.,
    resistance: 1.,
    conductance: 0.,
};

fn cable(model: DiodeModel) -> Result<Circuit<'static>, Error> {
    Circuit::new([
        ("V", "in", "0", Voltage(0.)),
        ("Rs", "in", "a", Resistor(1.)),
        ("line", "a", "0", DistributedLine(["b", "0"], LINE)),
        ("D", "b", "0", Diode(model)),
    ])
}

fn transport(model: DiodeModel, intrinsic: f64) -> f64 {
    let thermal = 1.380_649e-23 * model.kelvin / 1.602_176_634e-19;
    model.saturation_current * (intrinsic / (thermal * model.emission)).exp_m1()
}

#[test]
fn charge_holds_at_the_front_then_integrates_the_displacement_current() -> Result<(), Error> {
    for (capacitance, transit_time) in [(0.2, 0.), (0., 0.1), (0.2, 0.1)] {
        for resistance in [0., 0.75] {
            let model = DiodeModel {
                resistance,
                capacitance,
                transit_time,
                saturation_current: 0.001,
                junction_shunt: 0.,
                ..DiodeModel::default()
            };
            let c = cable(model)?;
            let pulse = Waveform::pulse(0., 1., 0., 0., 0., 4., 8.)?;
            let mut run = c.transient(Integration::Trapezoidal)?;
            let left = run.advance_waveforms(1., 0.25, &[("V", &pulse)])?;
            assert!(left.current("D")?.abs() < 1e-14);
            let edge = run.settle_lines(&[("V", 1.)])?;
            // Thevenin voltage at the first front is the 1 V step times
            // exp(-1/2), in series with the unit wave impedance and Rs.
            let expected = (-0.5_f64).exp() / (1. + resistance);
            assert!((edge.current("D")? - expected).abs() < 1e-12);
            assert!(resistance.mul_add(-expected, edge.voltage("b")?).abs() < 1e-12);

            let dt = 1. / 128.;
            let next = run.step(1. + dt, &[("V", 1.)])?;
            let i = next.current("D")?;
            let v = resistance.mul_add(-i, next.voltage("b")?);
            assert!(v > 0. && v < 0.5);
            // Integrate C(V)=C0/sqrt(1-V) and add TT times the transport
            // current. The first interval after the edge uses Euler.
            let conduction = transport(model, v);
            let depletion = 2. * capacitance * (1. - (1. - v).sqrt());
            let charge = transit_time.mul_add(conduction, depletion);
            assert!(dt.mul_add(conduction - i, charge).abs() < 1e-10);
        }
    }
    Ok(())
}

#[test]
fn static_diode_solves_shockley_at_the_front_instead_of_clamping() -> Result<(), Error> {
    let model = DiodeModel {
        saturation_current: 1e-5,
        resistance: 0.25,
        junction_shunt: 0.,
        ..DiodeModel::default()
    };
    let c = cable(model)?;
    let mut run = c.transient(Integration::BackwardEuler)?;
    run.launch_lines(&[("V", 1.)])?;
    run.step(1., &[("V", 1.)])?;
    let edge = run.settle_lines(&[("V", 1.)])?;
    let i = edge.current("D")?;
    let v = edge.voltage("b")?;
    assert!((v + i - (-0.5_f64).exp()).abs() < 1e-12);
    let intrinsic = model.resistance.mul_add(-i, v);
    assert!(intrinsic > 0.);
    assert!((transport(model, intrinsic) - i).abs() < 1e-7);
    Ok(())
}

#[test]
fn transit_only_initial_bias_survives_saturation_and_reverse_current() -> Result<(), Error> {
    let model = DiodeModel {
        transit_time: 0.1,
        resistance: 0.5,
        ..DiodeModel::default()
    };
    let c = cable(model)?;
    for v in [-4., -2., 0.1] {
        let mut run = c.transient_with_ic(Integration::Gear(2), &[("D", v)])?;
        let edge = run.settle_lines(&[])?;
        // The empty line supplies zero incident voltage at the far end.
        let i = edge.current("D")?;
        assert!((i + v / (1. + model.resistance)).abs() < 1e-12);
        assert!((edge.voltage("b")? + i).abs() < 1e-12);
    }
    Ok(())
}

#[test]
fn operating_point_and_later_steps_preserve_intrinsic_not_terminal_voltage() -> Result<(), Error> {
    let model = DiodeModel {
        capacitance: 0.1,
        transit_time: 0.2,
        resistance: 0.5,
        saturation_current: 1e-5,
        junction_shunt: 0.,
        ..DiodeModel::default()
    };
    let c = Circuit::new([
        ("V", "in", "0", Voltage(1.)),
        ("Rs", "in", "a", Resistor(1.)),
        ("line", "a", "0", DistributedLine(["b", "0"], LINE)),
        ("load", "b", "0", Resistor(1.)),
        ("D", "a", "0", Diode(model)),
    ])?;
    let mut run = c.transient(Integration::Trapezoidal)?;
    let mut before = c.op()?;
    for (time, level) in [(0.125, -1.), (0.25, 0.5)] {
        let after = run.settle_lines(&[("V", level)])?;
        let dv = after.voltage("a")? - before.voltage("a")?;
        let di = after.current("D")? - before.current("D")?;
        assert!(di.abs() > 0.1);
        assert!(model.resistance.mul_add(-di, dv).abs() < 1e-11);
        before = run.step(time, &[("V", level)])?;
    }
    Ok(())
}

#[test]
fn conflicting_ideal_voltage_does_not_launch_a_wave() -> Result<(), Error> {
    let c = Circuit::new([
        ("V", "a", "0", Voltage(0.)),
        ("line", "a", "0", DistributedLine(["b", "0"], LINE)),
        ("load", "b", "0", Resistor(1.)),
        (
            "D",
            "a",
            "0",
            Diode(DiodeModel {
                capacitance: 0.1,
                ..DiodeModel::default()
            }),
        ),
    ])?;
    let mut run = c.transient(Integration::Trapezoidal)?;
    let mut reference = run.clone();
    assert!(matches!(
        run.launch_lines(&[("V", 1.)]),
        Err(Error::Singular(_))
    ));
    for time in [0.25, 0.75, 1., 1.25] {
        let retry = run.step(time, &[])?;
        let clean = reference.step(time, &[])?;
        assert_eq!(retry.voltage("b")?.to_bits(), clean.voltage("b")?.to_bits());
        assert!(!run.line_jump());
    }
    Ok(())
}

#[test]
fn reversed_diode_with_parallel_load_returns_the_signed_reflection() -> Result<(), Error> {
    let model = DiodeModel {
        capacitance: 0.3,
        resistance: 0.25,
        ..DiodeModel::default()
    };
    let c = Circuit::new([
        ("V", "in", "0", Voltage(-1.)),
        ("Rs", "in", "a", Resistor(1.)),
        ("line", "a", "0", DistributedLine(["b", "0"], LINE)),
        ("load", "b", "0", Resistor(2.)),
        ("D", "0", "b", Diode(model)),
    ])?;
    let mut run = c.transient(Integration::Trapezoidal)?;
    let pulse = Waveform::pulse(-1., -2., 0.25, 0., 0., 4., 8.)?;
    let sources = [("V", &pulse)];
    let left = run.advance_waveforms(1.25, 0.125, &sources)?;
    let right = run.settle_lines(&[("V", -2.)])?;
    let dv = right.voltage("b")? - left.voltage("b")?;
    let di = right.current("D")? - left.current("D")?;
    let loss = (-0.5_f64).exp();
    assert!(di > 0. && dv < 0.);
    assert!(model.resistance.mul_add(di, dv).abs() < 1e-12);
    // The line sees the parallel load and the reversed branch.
    assert!(1.5_f64.mul_add(dv, loss - di).abs() < 1e-12);
    let before = run.advance_waveforms(2.25, 0.125, &sources)?;
    let after = run.settle_lines(&[("V", -2.)])?;
    let returned = after.voltage("a")? - before.voltage("a")?;
    let reflection = dv + loss / 2.;
    assert!(reflection.mul_add(-loss, returned).abs() < 1e-12);
    Ok(())
}

#[test]
fn diffusive_diode_and_bipolar_edges_remain_explicit_errors() -> Result<(), Error> {
    let rc = Rlgc {
        inductance: 0.,
        ..LINE
    };
    for (line, load, reason) in [
        (rc, Diode(DiodeModel::default()), "diffusive"),
        (
            rc,
            spicesharp::Element::Bipolar("0", spicesharp::BipolarModel::default()),
            "diffusive",
        ),
    ] {
        let c = Circuit::new([
            ("V", "a", "0", Voltage(0.)),
            ("line", "a", "0", DistributedLine(["b", "0"], line)),
            ("Q1", "b", "0", load),
        ])?;
        let mut run = c.transient_with_ic(Integration::Trapezoidal, &[])?;
        assert!(
            matches!(run.launch_lines(&[("V", 1.)]), Err(Error::InvalidValue(msg)) if msg.contains(reason))
        );
    }
    Ok(())
}
