//! An ideal voltage source makes the exact answer independent of Newton.
use std::num::NonZeroU32;
use tiara_spice::{
    Circuit, DiodeModel,
    Element::{Diode, Resistor, Voltage},
    Error,
};

fn clamped(volts: f64, attempts: u32) -> Result<f64, Error> {
    let model = DiodeModel {
        saturation_current: 1e-6,
        junction_shunt: 0.,
        ..DiodeModel::default()
    };
    let circuit = Circuit::new([
        ("V1", "x", "0", Voltage(volts)),
        ("Dtest", "x", "0", Diode(model)),
    ])?
    .with_iteration_limit(
        NonZeroU32::new(attempts).ok_or_else(|| Error::InvalidValue("attempts".into()))?,
    );
    circuit.op()?.current("V1")
}

#[test]
fn the_last_permitted_newton_trial_can_converge() -> Result<(), Error> {
    // At zero bias the initial guess is exact. A 1 mV clamp needs one
    // voltage correction and then a second solve with the correct tangent.
    assert!(clamped(0., 1)?.abs() < 1e-20);
    assert_eq!(clamped(1e-3, 1), Err(Error::NoConvergence("Dtest".into())));
    let vt = 1.380_649e-23 * 300.15 / 1.602_176_634e-19;
    let current = 1e-6 * (1e-3_f64 / vt).exp_m1();
    for attempts in [2, 3, 150] {
        assert!((clamped(1e-3, attempts)? + current).abs() < 1e-20);
    }
    Ok(())
}

#[test]
fn each_linear_solve_is_independent_of_the_limit() -> Result<(), Error> {
    let circuit = Circuit::new([
        ("V", "in", "0", Voltage(5.)),
        ("R1", "in", "out", Resistor(3000.)),
        ("R2", "out", "0", Resistor(2000.)),
    ])?
    .with_iteration_limit(NonZeroU32::MIN);
    for _ in 0..3 {
        assert!((circuit.op()?.voltage("out")? - 2.).abs() < 1e-14);
    }
    Ok(())
}
