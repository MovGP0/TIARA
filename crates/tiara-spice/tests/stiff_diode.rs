//! The diffusive startup grid can give the junction companion a
//! conductance of hundreds of megasiemens even for a 1 nF device.
use tiara_spice::{
    Circuit, DiodeModel,
    Element::{Current, Diode},
    Error, Integration,
};

#[test]
fn a_small_forced_current_survives_large_history_terms() -> Result<(), Error> {
    let bias: f64 = -0.87;
    let dt = 1e-18;
    let c = 1e-9;
    for resistance in [0., 10.] {
        for current in [-220e-6, 220e-6] {
            let model = DiodeModel {
                resistance,
                capacitance: c,
                ..DiodeModel::default()
            };
            let circuit = Circuit::new([
                ("I", "0", "a", Current(current)),
                ("D", "a", "0", Diode(model)),
            ])?;
            let mut run = circuit.transient_with_ic(Integration::Trapezoidal, &[("D", bias)])?;
            let step = run.step(dt, &[])?;
            assert!((step.current("D")? - current).abs() < 1e-15);
            // Below the knee Q=2C(1-sqrt(1-v)). Invert the initial charge
            // plus I*dt. Reverse leakage and GMIN move v by less than 1e-20 V.
            let root = (1. - bias).sqrt() - current * dt / (2. * c);
            let expected = (-root).mul_add(root, 1.);
            let v = (-resistance).mul_add(current, step.voltage("a")?);
            assert!((v - expected).abs() < 2e-15, "{v} expected {expected}");
        }
    }
    Ok(())
}
