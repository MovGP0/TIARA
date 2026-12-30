//! Input-referred checks isolate base-current flicker from all other sources.
use tiara_spice::{BipolarModel, Circuit, Element::*, Error, NoiseKind, Polarity};
const VT: f64 = 1.380_649e-23 * 300.15 / 1.602_176_634e-19;
const BOTH: [(Polarity, f64); 2] = [(Polarity::Npn, 1.), (Polarity::Pnp, -1.)];

#[test]
fn intrinsic_base_current_includes_both_junctions_and_leakage() -> Result<(), Error> {
    for (polarity, sign) in BOTH {
        let model = BipolarModel {
            polarity,
            saturation_current: 1e-14,
            forward_beta: 100.,
            reverse_beta: 2.,
            emitter_leakage: 3e-16,
            collector_leakage: 2e-15,
            emitter_leak_emission: 1.,
            collector_leak_emission: 1.,
            flicker_coefficient: 1e-12,
            flicker_exponent: 1.5,
            ..BipolarModel::default()
        };
        for (drive, collector) in [(0.6, 2.), (-0.2, -0.75), (0.5, 0.), (-1., 1.)] {
            let c = Circuit::new([
                ("Vin", "in", "0", Voltage(sign * drive)),
                ("R", "in", "b", Resistor(1e3)),
                ("Vc", "c", "0", Voltage(sign * collector)),
                ("I", "0", "b", Current(0.)),
                ("Q", "c", "0", Bipolar("b", model)),
            ])?;
            let base = sign * c.op()?.voltage("b")?;
            let be = (base / VT).exp_m1();
            let bc = ((base - collector) / VT).exp_m1();
            let ib = 4e-16_f64.mul_add(be, 7e-15 * bc).abs();
            let sweep = c.noise("I", "b", "0")?;
            for hz in [1., 10., 1e4] {
                let p = sweep.at(hz)?;
                let flicker = &p.contributions[4];
                assert_eq!(flicker.kind, NoiseKind::Flicker);
                let power = (flicker.density / p.gain.norm()).powi(2);
                assert!((power * hz / (1e-12 * ib * ib.sqrt()) - 1.).abs() < 1e-10);
            }
        }
    }
    Ok(())
}

#[test]
fn reverse_shunts_and_zero_bias_generate_no_excess_flicker() -> Result<(), Error> {
    for drive in [0., -2.] {
        let model = BipolarModel {
            saturation_current: 1e-24,
            forward_beta: 2.,
            reverse_beta: 2.,
            flicker_coefficient: 1e-12,
            ..BipolarModel::default()
        };
        let c = Circuit::new([
            ("Vin", "in", "0", Voltage(drive)),
            ("R", "in", "b", Resistor(1e3)),
            ("I", "0", "b", Current(0.)),
            ("Q", "0", "0", Bipolar("b", model)),
        ])?;
        let p = c.noise("I", "b", "0")?.at(1.)?;
        let density = p.contributions[4].density / p.gain.norm();
        if drive == 0. {
            assert_eq!(density.to_bits(), 0_f64.to_bits());
        } else {
            // Physical reverse Ib is -IS. The shunt current is 12
            // orders of magnitude larger and must never be subtracted
            // from a rounded total to recover this tiny current.
            assert!((density / 1e-18 - 1.).abs() < 1e-10);
        }
    }
    Ok(())
}

#[test]
fn ideal_voltage_source_shorts_flicker_only_at_the_intrinsic_base() -> Result<(), Error> {
    for rb in [0., 100., 1e3] {
        let model = BipolarModel {
            saturation_current: 1e-14,
            forward_beta: 100.,
            reverse_beta: 2.,
            base_resistance: rb,
            flicker_coefficient: 1e-12,
            ..BipolarModel::default()
        };
        let c = Circuit::new([
            ("Vin", "b", "0", Voltage(0.6)),
            ("Vcc", "rail", "0", Voltage(5.)),
            ("R", "rail", "out", Resistor(100.)),
            ("Q", "out", "0", Bipolar("b", model)),
        ])?;
        let p = c.noise("Vin", "out", "0")?.at(1.)?;
        let density = p.contributions[4].density;
        if rb == 0. {
            assert_eq!(density.to_bits(), 0_f64.to_bits());
        } else {
            let b = rb.mul_add(c.op()?.current("Vin")?, 0.6);
            let ib = 1e-16_f64.mul_add((b / VT).exp_m1(), -5e-15);
            // The input voltage excites the intrinsic base via RB. An
            // equivalent Norton current is Vin/RB.
            let expected = rb * p.gain.norm() * (1e-12 * ib).sqrt();
            assert!((density / expected - 1.).abs() < 1e-9);
        }
    }
    Ok(())
}
