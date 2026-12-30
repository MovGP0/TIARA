//! Overlapping runs share circuit definitions and elimination plans only.
use std::{sync::Barrier, thread};
use tiara_spice::{
    Argument, Circuit, Complex64 as C, Definition, Element, Error, Integration, MatrixExecution,
    Point, Switch, SwitchControl, SwitchModel, Transient,
};

fn switched_rc() -> Result<Circuit<'static>, Error> {
    let contact = |node, threshold, hysteresis| {
        Element::Switch(Switch {
            control: SwitchControl::Voltage(node, "0"),
            model: SwitchModel {
                threshold,
                hysteresis,
                on_resistance: 1.,
                off_resistance: 9.,
            },
            initially_on: false,
        })
    };
    Circuit::new([
        ("V", "rail", "0", Element::Voltage(0.)),
        ("gate", "control", "0", Element::Voltage(0.)),
        ("S", "rail", "tap", contact("control", 0., 0.5)),
        ("C", "tap", "0", Element::Capacitor(1.)),
        ("R", "tap", "0", Element::Resistor(2.)),
        ("fault", "source", "0", Element::Voltage(0.)),
        ("pull", "source", "feedback", Element::Resistor(3.)),
        ("trip", "feedback", "0", contact("feedback", 0.5, 0.)),
    ])
}

fn trace(
    run: &mut Transient<'_, 'static>,
    on: bool,
    reject_trial: bool,
) -> Result<Vec<Point<'static, f64>>, Error> {
    let mut previous = 0.;
    let conductance: f64 = if on { 1. } else { 1. / 9. };
    let initial = if on { 1. } else { -1. };
    let mut samples = Vec::new();
    for (time, volts, gate) in [
        (1., 6., initial),
        (2., 3., 0.),
        (3., 0., -0.5),
        (4., -1., 0.5),
    ] {
        let point = run.step(time, &[("V", volts), ("gate", gate)])?;
        // Backward Euler with C/dt = 1 S and load conductance 0.5 S.
        let tap = conductance.mul_add(volts, previous) / (conductance + 1.5);
        assert_eq!(point.switches().is_on("S")?, on);
        assert!((point.voltage("tap")? - tap).abs() < 1e-12);
        assert!((point.current("C")? - (tap - previous)).abs() < 1e-12);
        previous = tap;
        samples.push(point);
        if reject_trial && samples.len() == 1 {
            // At 1 V the feedback node alternates between 0.75 V and 0.25 V.
            // Neither state settles. The attempted gate reversal must roll back.
            assert!(matches!(
                run.step(2., &[("fault", 1.), ("gate", -initial), ("V", -8.)]),
                Err(Error::NoConvergence(_))
            ));
            assert_eq!(run.time().to_bits(), time.to_bits());
        }
    }
    Ok(samples)
}

#[test]
fn rejected_trial_and_hysteresis_stay_local_on_one_shared_circuit() -> Result<(), Error> {
    let serial = switched_rc()?;
    let grouped = switched_rc()?
        .with_parallel_group("bank", ["S", "C", "R", "trip", "pull"], 2)?
        .with_matrix_execution(MatrixExecution::new(true));
    let method = Integration::BackwardEuler;
    let high = trace(&mut serial.transient(method)?, true, false)?;
    let low = trace(&mut serial.transient(method)?, false, false)?;
    let runs = [
        (grouped.transient(method)?, true, high),
        (grouped.transient(method)?, false, low),
    ];
    let start = &Barrier::new(runs.len());
    thread::scope(|scope| {
        for (mut run, on, expected) in runs {
            scope.spawn(move || {
                start.wait();
                assert_eq!(trace(&mut run, on, on), Ok(expected));
            });
        }
    });
    assert!(!grouped.op()?.switches().is_on("S")?);
    Ok(())
}

fn response(board: &Definition<'_>, ohms: f64, grouped: bool) -> Result<Vec<(C, C)>, Error> {
    let flat = board.expand_with([("load", ohms.into())])?;
    let mut circuit = flat.circuit()?;
    if grouped {
        circuit = circuit.with_parallel_group("filter", flat.components(&["X"])?, 2)?;
    }
    let tap = flat.node(&["X", "tap"])?;
    let feed = flat.component(&["X", "R"])?;
    let drive = C::new(1., -2.);
    let mut samples = Vec::new();
    for hz in [10., 100., 1000.] {
        let point = circuit.ac(hz, &[("V", drive)])?;
        let expected = drive / C::new(1., std::f64::consts::TAU * hz * ohms * 1e-6);
        let v = point.voltage(tap)?;
        let i = point.current(feed)?;
        assert!((v - expected).norm() < 1e-12);
        assert!((i - (drive - expected) / ohms).norm() < 1e-12);
        samples.push((v, i));
    }
    Ok(samples)
}

#[test]
fn overlapping_expansions_keep_their_own_model_parameters() -> Result<(), Error> {
    let mut cell = Definition::new(["in"]);
    cell.parameters.declare("r", 1000.)?;
    cell.parametric("R", "in", "tap", |p| Ok(Element::Resistor(p.real("r")?)));
    cell.add("C", "tap", "0", Element::Capacitor(1e-6));
    let mut board = Definition::new([]);
    board.parameters.declare("load", 1000.)?;
    board.add("V", "rail", "0", Element::Voltage(0.));
    board.instance("X", &cell, ["rail"], [("r", Argument::Parent("load"))]);
    let board = &board;
    let cases = [100., 1000., 2000., 10_000.]
        .into_iter()
        .map(|r| Ok((r, response(board, r, false)?)))
        .collect::<Result<Vec<_>, Error>>()?;
    let start = &Barrier::new(cases.len());
    thread::scope(|scope| {
        for (r, expected) in cases {
            scope.spawn(move || {
                start.wait();
                assert_eq!(response(board, r, true), Ok(expected));
            });
        }
    });
    assert!(!board.parameters.given("load")?);
    Ok(())
}
