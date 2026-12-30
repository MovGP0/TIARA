//! Independent flicker tests for model parameters KF and AF.
use tiara_spice::{Circuit, DiodeModel, Element::*, Error, NoiseKind};

#[test]
fn intrinsic_flicker_is_filtered_by_junction_and_not_by_unloaded_lead() -> Result<(), Error> {
    for current in [1e-4, 1e-3] {
        let model = DiodeModel {
            resistance: 50.,
            saturation_current: 1e-12,
            capacitance: 1e-9,
            grading: 0.,
            flicker_coefficient: 4e-15,
            flicker_exponent: 1.5,
            ..DiodeModel::default()
        };
        let c = Circuit::new([
            ("I", "0", "out", Current(current)),
            ("D", "out", "0", Diode(model)),
        ])?;
        let spectrum = c.noise("I", "out", "0")?;
        let voltage = current.mul_add(-model.resistance, c.op()?.voltage("out")?);
        let transport = voltage.mul_add(-1e-12, current);
        let vt = 1.380_649e-23 * 300.15 / 1.602_176_634e-19;
        let conductance = (transport + model.saturation_current) / vt + 1e-12;
        for hz in [1., 100., 1e8] {
            let p = spectrum.at(hz)?;
            let flicker = &p.contributions[1];
            assert_eq!(flicker.kind, NoiseKind::Flicker);
            let slope = conductance.hypot(std::f64::consts::TAU * hz * model.capacitance);
            let power = (flicker.density * slope).powi(2);
            let predicted = 4e-15 * transport * transport.sqrt() / hz;
            assert!((power / predicted - 1.).abs() < 1e-8);
        }
    }
    Ok(())
}

#[test]
fn flicker_does_not_count_artificial_reverse_leakage_or_zero_bias() -> Result<(), Error> {
    for bias in [0., -10.] {
        let model = DiodeModel {
            saturation_current: 1e-24,
            flicker_coefficient: 1e-12,
            ..DiodeModel::default()
        };
        let c = Circuit::new([
            ("V", "in", "0", Voltage(bias)),
            ("R", "in", "out", Resistor(1e3)),
            ("D", "out", "0", Diode(model)),
            ("I", "0", "out", Current(0.)),
        ])?;
        let n = c.noise("I", "out", "0")?.at(1.)?;
        let density = n.contributions[2].density / n.gain.norm();
        if bias == 0. {
            assert_eq!(density.to_bits(), 0_f64.to_bits());
        } else {
            assert!((density / 1e-18 - 1.).abs() < 1e-6);
        }
    }
    Ok(())
}
