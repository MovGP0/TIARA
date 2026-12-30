//! Individual resistor temperatures change thermal powers while the
//! network remains at its already evaluated resistance values.
use tiara_spice::{Circuit, Element::*, Error};

#[test]
fn separate_sweeps_can_assign_resistor_temperatures_without_changing_gain() -> Result<(), Error> {
    let c = Circuit::new([
        ("I", "0", "out", Current(0.)),
        ("R1", "out", "0", Resistor(1100.)),
        ("R2", "out", "0", Resistor(2050.)),
    ])?;
    let ambient = c.noise("I", "out", "0")?;
    let mut hot = c.noise("I", "out", "0")?;
    hot.set_resistor_temperature("R1", 400.15)?;
    hot.set_resistor_temperature("R2", 350.15)?;
    for invalid in [0., -1., f64::NAN, f64::INFINITY] {
        assert!(hot.set_resistor_temperature("R1", invalid).is_err());
    }
    for name in ["I", "R3"] {
        assert!(hot.set_resistor_temperature(name, 300.).is_err());
    }
    let a = ambient.at(1.)?;
    let b = hot.at(1.)?;
    let equivalent = 1100. * 2050. / 3150.;
    let temperature = (400.15_f64.mul_add(2050., 350.15 * 1100.)) / 3150.;
    assert_eq!(a.gain, b.gain);
    for (p, t) in [(a, 300.15), (b, temperature)] {
        let expected = 4. * 1.380_649e-23 * t * equivalent;
        assert!((p.output_density.powi(2) / expected - 1.).abs() < 1e-12);
    }
    Ok(())
}

#[test]
fn sub_floor_resistor_uses_physical_r_and_temperature() -> Result<(), Error> {
    let c = Circuit::new([
        ("I", "0", "out", Current(0.)),
        ("R", "out", "0", Resistor(2e-14)),
    ])?;
    let mut sweep = c.noise("I", "out", "0")?;
    sweep.set_resistor_temperature("R", 100.)?;
    let expected = 4. * 1.380_649e-23 * 100. * 2e-14;
    assert!((sweep.at(1e3)?.output_density.powi(2) / expected - 1.).abs() < 1e-12);
    Ok(())
}

#[test]
fn tiny_thermal_amplitudes_survive_power_underflow() -> Result<(), Error> {
    let c = Circuit::new([
        ("I", "0", "out", Current(0.)),
        ("R", "out", "0", Resistor(1.)),
    ])?;
    let mut sweep = c.noise("I", "out", "0")?;
    sweep.set_resistor_temperature("R", 1e-310)?;
    let expected = (4. * 1.380_649e-23_f64).sqrt() * 1e-155;
    assert!((sweep.at(1.)?.output_density / expected - 1.).abs() < 1e-12);
    Ok(())
}

#[test]
fn ambient_is_local_and_never_replaces_a_fixed_temperature() -> Result<(), Error> {
    let c = Circuit::new([
        ("I", "0", "out", Current(0.)),
        ("R1", "out", "0", Resistor(1e3)),
        ("R2", "out", "0", Resistor(1e3)),
    ])?;
    let mut sweep = c.noise("I", "out", "0")?;
    sweep.set_resistor_temperature("R1", 250.)?;
    for ambient in [400., 310.] {
        sweep.set_ambient_temperature(ambient)?;
        for invalid in [0., -1., f64::NAN, f64::INFINITY] {
            assert!(sweep.set_ambient_temperature(invalid).is_err());
        }
        let point = sweep.at(50.)?;
        let expected = 4. * 1.380_649e-23 * 500. * (250. + ambient) / 2.;
        assert!((point.output_density.powi(2) / expected - 1.).abs() < 1e-12);
    }
    let fresh = c.noise("I", "out", "0")?.at(50.)?;
    let expected = 4. * 1.380_649e-23 * 500. * 300.15;
    assert!((fresh.output_density.powi(2) / expected - 1.).abs() < 1e-12);
    Ok(())
}
