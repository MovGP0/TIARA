//! A small resistance needs a current unknown when the voltage drop can round to zero.
use tiara_spice::{
    Circuit, Complex64,
    DcOverride::Resistance,
    Element::{Cccs, Current, Resistor, Voltage},
    Error, MIN_RESISTANCE,
};

fn close(value: f64, expected: f64) {
    assert!(
        (value - expected).abs() <= 2e-13 * expected.abs(),
        "{value:e} versus {expected:e}"
    );
}

#[test]
fn voltage_rounding_does_not_erase_load_current() -> Result<(), Error> {
    for r in [1e-9, 1e-12, 1e-13, 1e-20, 1e-200] {
        let c = Circuit::new([
            ("V", "in", "0", Voltage(1.)),
            ("lead", "in", "out", Resistor(r)),
            ("load", "out", "0", Resistor(1e4)),
        ])?;
        let i = 1. / (1e4 + r);
        let point = c.op()?;
        close(point.voltage("out")?, 1e4 * i);
        close(point.current("V")?, -i);
        close(point.current("lead")?, i);
        close(point.current("load")?, i);
        let ac = c.ac(123., &[("V", Complex64::new(0., -1.))])?;
        close(ac.current("lead")?.im, -i);
        close(ac.current("V")?.im, i);
    }
    Ok(())
}

#[test]
fn override_branches_follow_names_and_are_local_to_each_solve() -> Result<(), Error> {
    let c = Circuit::new([
        ("V", "x", "0", Voltage(5.)),
        ("z", "x", "y", Resistor(3e3)),
        ("a", "y", "ref", Resistor(2e3)),
        ("ground", "ref", "0", Voltage(0.)),
    ])?;
    for scale in [1e-15, MIN_RESISTANCE, 1e3, 1e-30] {
        let point = c.op_at(
            [Resistance("z", 3. * scale), Resistance("a", 2. * scale)],
            None,
        )?;
        close(point.voltage("y")?, 2.);
        close(point.current("V")?, -1. / scale);
        close(point.current("a")?, 1. / scale);
        close(point.current("z")?, 1. / scale);
    }
    close(c.op()?.current("V")?, -1e-3);
    let load = Circuit::new([
        ("I", "0", "x", Current(2.)),
        ("R", "x", "0", Resistor(1e-15)),
    ])?;
    close(
        load.op_at([Resistance("R", 100.)], None)?.voltage("x")?,
        200.,
    );
    close(load.op()?.voltage("x")?, 2e-15);
    Ok(())
}

#[test]
fn branch_noise_follows_thevenin_resistance_and_each_temperature() -> Result<(), Error> {
    // Parallel resistors, probed with a unit current. Each series noise
    // voltage is attenuated by the divider formed with the other resistor.
    let c = Circuit::new([
        ("I", "0", "x", Current(0.)),
        ("ground", "ref", "0", Voltage(0.)),
        ("hot", "x", "ref", Resistor(3e-15)),
        ("cold", "0", "x", Resistor(2e-15)),
    ])?;
    let mut noise = c.noise("I", "x", "0")?;
    noise.set_resistor_temperature("hot", 400.)?;
    noise.set_resistor_temperature("cold", 250.)?;
    let point = noise.at(1000.)?;
    let thermal = 4. * 1.380_649e-23;
    let hot = thermal * 400. * 3e-15 * 0.4 * 0.4;
    let cold = thermal * 250. * 2e-15 * 0.6 * 0.6;
    close(point.gain.re, 1.2e-15);
    close(point.contributions[0].density.powi(2), hot);
    close(point.contributions[1].density.powi(2), cold);
    close(point.output_density.powi(2), hot + cold);
    Ok(())
}

#[test]
fn private_currents_never_become_control_sources_or_ground_paths() -> Result<(), Error> {
    let floating = Circuit::new([
        ("I", "0", "x", Current(1.)),
        ("R", "x", "y", Resistor(1e-15)),
    ])?;
    assert!(matches!(floating.op(), Err(Error::Singular(_))));
    assert!(matches!(
        Circuit::new([
            ("R", "x", "y", Resistor(1e-15)),
            ("F", "x", "0", Cccs("R", 1.))
        ]),
        Err(Error::InvalidControl(_))
    ));
    Ok(())
}

#[test]
fn shunt_voltage_and_source_current_survive_extreme_ratios() -> Result<(), Error> {
    for (lead, load) in [(1., 1e-15), (1e-8, 1e9), (1., 1e16)] {
        let cards = [
            ("V", "in", "0", Voltage(1.)),
            ("lead", "in", "out", Resistor(lead)),
            ("load", "out", "0", Resistor(load)),
        ];
        for order in [cards, [cards[2], cards[1], cards[0]]] {
            let c = Circuit::new(order)?;
            let i = 1. / (lead + load);
            let bias = c.op()?;
            close(bias.current("V")?, -i);
            close(bias.current("lead")?, i);
            close(bias.voltage("out")?, load * i);
            let ac = c.ac(100., &[("V", Complex64::new(0., 1.))])?;
            close(ac.voltage("out")?.im, load * i);
            close(ac.current("V")?.im, -i);
        }
    }
    let c = Circuit::new([
        ("V", "in", "0", Voltage(1.)),
        ("lead", "in", "out", Resistor(1.)),
        ("load", "out", "0", Resistor(1.)),
    ])?;
    let high = c.op_at([Resistance("load", 1e17)], None)?;
    close(high.current("V")?, -1e-17);
    close(high.current("lead")?, 1e-17);
    close(c.op()?.current("V")?, -0.5);
    Ok(())
}

#[test]
fn current_load_at_high_common_mode_preserves_kcl() -> Result<(), Error> {
    for lead in [1e-8, 1e-6, 1., 1e3] {
        let c = Circuit::new([
            ("V", "in", "0", Voltage(1e4)),
            ("R", "in", "out", Resistor(lead)),
            ("I", "out", "0", Current(1e-3)),
        ])?;
        let point = c.op()?;
        close(point.current("R")?, 1e-3);
        close(point.current("V")?, -1e-3);
        let ac = c.ac(
            100.,
            &[
                ("V", Complex64::new(0., 1e4)),
                ("I", Complex64::new(0., 1e-3)),
            ],
        )?;
        close(ac.current("R")?.im, 1e-3);
        close(ac.current("V")?.im, -1e-3);
    }
    Ok(())
}
