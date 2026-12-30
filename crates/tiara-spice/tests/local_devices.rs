//! Device equations and exported values across nested solver boundaries.
use std::f64::consts::TAU;
use tiara_spice::{Complex64 as C, Definition, DiodeModel, Element::*, Error, Integration};

fn close(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() <= 1e-8 * expected.abs().max(1e-12),
        "{actual:e} expected {expected:e}"
    );
}

#[test]
fn nested_diode_preserves_bias_tangent_and_charge_across_a_source_jump() -> Result<(), Error> {
    let model = DiodeModel {
        resistance: 20.,
        capacitance: 1e-9,
        ..DiodeModel::default()
    };
    let bias = 0.6;
    let junction = model.junction(bias)?;
    let series = 1000. + model.resistance;
    let rail = series.mul_add(junction.current, bias);
    let mut load = Definition::new(["pin"]);
    load.add("sense", "pin", "anode", Voltage(0.));
    load.add("D", "anode", "0", Diode(model));
    let mut board = Definition::new(["supply"]);
    board.add("R", "supply", "tap", Resistor(1000.));
    board.instance("load", &load, ["tap"], []);
    let mut root = Definition::new([]);
    root.add("V", "in", "0", Voltage(rail));
    root.instance("board", &board, ["in"], []);
    let flat = root.expand()?;
    let sensor = flat.component(&["board", "load", "sense"])?;
    let diode = flat.component(&["board", "load", "D"])?;
    let anode = flat.node(&["board", "load", "anode"])?;
    let local = flat.circuit_with_local_solvers(&[&["board"], &["board", "load"]])?;
    let shared = flat.circuit()?;
    let dc = local.op()?;
    close(dc.current(sensor)?, junction.current);
    close(dc.current(diode)?, shared.op()?.current(diode)?);
    close(
        dc.voltage(anode)?,
        model.resistance.mul_add(junction.current, bias),
    );

    let hz = 1e6;
    let y = C::new(junction.conductance, TAU * hz * junction.capacitance);
    let expected = C::ONE / (series + C::ONE / y);
    let ac = local.ac(hz, &[("V", C::ONE)])?;
    let reference = shared.ac(hz, &[("V", C::ONE)])?;
    assert!((ac.current(sensor)? - expected).norm() < 1e-11);
    assert!((ac.voltage(anode)? - reference.voltage(anode)?).norm() < 1e-10);

    // At the right limit the solver adds a branch to hold the intrinsic
    // voltage. Its current then becomes the sum of transport and dQ/dt.
    let mut run = local.transient(Integration::BackwardEuler)?;
    let mut reference = shared.transient(Integration::BackwardEuler)?;
    let off = [("V", 0.)];
    let before = local.local_solver_stats().factorizations;
    let edge = run.settle_lines(&off)?;
    assert!(local.local_solver_stats().factorizations >= before + 2);
    close(edge.current(sensor)?, -bias / series);
    close(
        edge.voltage(anode)?,
        reference.settle_lines(&off)?.voltage(anode)?,
    );
    let mut charge = junction.charge;
    let dt = 1e-7;
    for time in [dt, 2. * dt, 3. * dt] {
        let point = run.step(time, &off)?;
        let current = point.current(sensor)?;
        close(current, reference.step(time, &off)?.current(sensor)?);
        let v = (-model.resistance).mul_add(current, point.voltage(anode)?);
        let now = model.junction(v)?;
        close(current, now.current + (now.charge - charge) / dt);
        charge = now.charge;
    }
    Ok(())
}

#[test]
fn differential_noise_crosses_scopes_in_the_adjoint_direction() -> Result<(), Error> {
    let mut amp = Definition::new(["control"]);
    amp.add("G", "out", "0", Vccs("control", "0", 0.002));
    amp.add("Ro", "out", "0", Resistor(2000.));
    amp.add("C", "out", "0", Capacitor(1e-9));
    let mut board = Definition::new(["pin"]);
    board.add("sense", "pin", "input", Voltage(0.));
    board.add("Ri", "input", "0", Resistor(1000.));
    board.instance("amp", &amp, ["input"], []);
    let mut root = Definition::new([]);
    root.add("I", "0", "in", Current(0.));
    root.instance("board", &board, ["in"], []);
    let flat = root.expand()?;
    let output = flat.node(&["board", "amp", "out"])?;
    let input = flat.node(&["board", "input"])?;
    let local = flat.circuit_with_local_solvers(&[&["board"], &["board", "amp"]])?;
    let shared = flat.circuit()?;
    let cutoff = 1. / (TAU * 2000. * 1e-9);
    let noise = local.noise("I", output, input)?.at(cutoff)?;
    assert_eq!(local.local_solver_stats().factorizations, 2);
    let reference = shared.noise("I", output, input)?.at(cutoff)?;

    // At cutoff Zo = 1000(1-j). The input noise appears at both probes,
    // so its voltage gain is -gm Zo - 1 before squaring.
    let thermal: f64 = 4. * 1.380_649e-23 * 300.15;
    close(noise.gain.re, -3000.);
    close(noise.gain.im, 2000.);
    close(noise.output_density, reference.output_density);
    assert_eq!(noise.contributions.len(), 2);
    let ri = &noise.contributions[0];
    let ro = &noise.contributions[1];
    assert_eq!(ri.name, flat.component(&["board", "Ri"])?);
    assert_eq!(ro.name, flat.component(&["board", "amp", "Ro"])?);
    close(ri.density, (thermal * 1000. * 13.).sqrt());
    close(ro.density, (thermal * 1000.).sqrt());

    // Alternate forward and transposed solves. The nonreciprocal gain
    // stamps different entries in each so they need separate orders.
    let response = local.ac(cutoff, &[("I", C::ONE)])?;
    let gain = response.voltage(output)? - response.voltage(input)?;
    assert!((gain - noise.gain).norm() < 1e-10);
    assert_eq!(local.local_solver_stats().reuses, 0);
    let next = local.noise("I", output, input)?.at(2. * cutoff)?;
    close(next.gain.re, -1800.);
    close(next.gain.im, 1600.);
    assert_eq!(local.local_solver_stats().reuses, 2);
    Ok(())
}
