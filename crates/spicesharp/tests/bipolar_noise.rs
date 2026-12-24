//! Independent Ebers-Moll noise and small-signal checks (TIARA-klgf.39).
use spicesharp::{
    BipolarDynamics, BipolarModel, BipolarSubstrate, Circuit, Complex64 as C, Element::*, Error,
    NoiseKind, Polarity,
};
const Q: f64 = 1.602_176_634e-19;
const KT: f64 = 1.380_649e-23 * 300.15;
const VT: f64 = KT / Q;
const BOTH: [(Polarity, f64); 2] = [(Polarity::Npn, 1.), (Polarity::Pnp, -1.)];

fn near(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() <= 2e-8 * expected.abs().max(1e-30),
        "{actual:e} vs {expected:e}"
    );
}

#[test]
fn diode_connection_cancels_the_shared_current_and_obeys_nyquist() -> Result<(), Error> {
    for (polarity, _) in BOTH {
        let model = BipolarModel {
            polarity,
            saturation_current: 1e-5,
            reverse_beta: 0.1,
            ..BipolarModel::default()
        };
        let c = Circuit::new([
            ("I", "0", "x", Current(0.)),
            ("Q", "x", "0", Bipolar("x", model)),
        ])?
        .with_bipolar_dynamics(
            "Q",
            BipolarDynamics {
                cje: 1e-9,
                cjc: 3e-9,
                tf: 1e-9,
                tr: 2e-9,
                ..BipolarDynamics::default()
            },
        )?;
        let voltage = |i| c.op_with(&[("I", i)])?.voltage("x");
        let delta = 1e-10;
        let r = (voltage(delta)? - voltage(-delta)?) / (2. * delta);
        near(r, VT / (model.saturation_current * 1.01));
        let analysis = c.noise("I", "x", "0")?;
        for hz in [1., 1e5, 1e7] {
            let p = analysis.at(hz)?;
            let z = c.ac(hz, &[("I", C::ONE)])?.voltage("x")?;
            near(p.output_density.powi(2), 4. * KT * z.re);
            assert_eq!(p.contributions.len(), 3);
            near(p.contributions[2].density, 0.);
            near(p.contributions[0].density / p.contributions[1].density, 10.);
        }
    }
    Ok(())
}

#[test]
fn differential_equilibrium_includes_leakage_and_complex_transfer() -> Result<(), Error> {
    // At equilibrium with equal NF and NR the device is reciprocal.
    // Large IS makes the numerical shunt negligible in the measured Z.
    for (polarity, _) in BOTH {
        let model = BipolarModel {
            polarity,
            saturation_current: 2e-5,
            forward_emission: 1.2,
            reverse_emission: 1.2,
            emitter_leakage: 1e-5,
            collector_leakage: 3e-5,
            reverse_beta: 3.,
            forward_early: Some(50.),
            forward_knee: Some(1e-3),
            collector_resistance: 30.,
            base_resistance: 40.,
            emitter_resistance: 50.,
            minimum_base_resistance: Some(10.),
            half_resistance_current: 1e-4,
            ..BipolarModel::default()
        };
        let c = Circuit::new([
            ("I", "b", "c", Current(0.)),
            ("Q", "c", "0", Bipolar("b", model)),
        ])?
        .with_bipolar_dynamics(
            "Q",
            BipolarDynamics {
                cje: 1e-9,
                cjc: 0.1e-9,
                xcjc: 0.3,
                ..BipolarDynamics::default()
            },
        )?
        .with_bipolar_substrate(
            "Q",
            "0",
            BipolarSubstrate {
                cjs: 2e-10,
                ..BipolarSubstrate::default()
            },
        )?;
        for hz in [1., 1e5, 1e7] {
            let p = c.noise("I", "c", "b")?.at(hz)?;
            let ac = c.ac(hz, &[("I", C::ONE)])?;
            let z = ac.voltage("c")? - ac.voltage("b")?;
            near(p.gain.re, z.re);
            near(p.gain.im, z.im);
            near(p.output_density.powi(2), 4. * KT * z.re);
        }
    }
    Ok(())
}

#[test]
fn forward_reverse_and_balanced_transport_use_the_sum_of_fluxes() -> Result<(), Error> {
    // Ideal base and emitter drives short the BE source. Infer each
    // remaining source current from the measured collector impedance.
    for (polarity, sign) in BOTH {
        let is = 1e-14;
        for early in [false, true] {
            let model = BipolarModel {
                polarity,
                saturation_current: is,
                reverse_beta: 2.,
                forward_early: early.then_some(25.),
                reverse_early: early.then_some(50.),
                collector_leakage: 2e-15,
                collector_leak_emission: 1.,
                ..BipolarModel::default()
            };
            for (f, r) in [
                (1e10_f64, 1e-10_f64),
                (1e-10, 1e10),
                (1e10, 1e10),
                (1e-10, 1e-10),
                (1., 1e2),
            ] {
                let be = VT * f.ln();
                let bc = VT * r.ln();
                let modulation = if early { 1. - bc / 25. - be / 50. } else { 1. };
                let forward = 1e-12_f64.mul_add(be, is * (f - 1.));
                let reverse = 1e-12_f64.mul_add(bc, is * (r - 1.));
                let base_collector = (2e-15_f64).mul_add(r - 1., reverse / 2.);
                let ic = modulation.mul_add(forward - reverse, -base_collector);
                let current = ic + (be - bc) / 100.;
                let c = Circuit::new([
                    ("V", "b", "0", Voltage(sign * be)),
                    ("I", "0", "c", Current(sign * current)),
                    ("R", "c", "0", Resistor(100.)),
                    ("Q", "c", "0", Bipolar("b", model)),
                ])?;
                assert!(sign.mul_add(bc - be, c.op()?.voltage("c")?).abs() < 1e-10);
                let p = c.noise("I", "c", "0")?.at(1e3)?;
                let power = |i: usize| (p.contributions[i].density / p.gain.norm()).powi(2);
                // Equal forward and reverse flux still produces CE noise.
                near(power(1), 2. * Q * is * (f + r) * modulation);
                near(power(2), 0.);
                near(power(3), 2. * Q * (is / 2. + 2e-15) * (r + 1.));
            }
        }
    }
    Ok(())
}

#[test]
fn each_internal_lead_matches_a_discrete_resistor_at_the_same_bias() -> Result<(), Error> {
    for (polarity, sign) in BOTH {
        let model = BipolarModel {
            polarity,
            saturation_current: 1e-14,
            emitter_leakage: 2e-16,
            emitter_leak_emission: 1.,
            ..BipolarModel::default()
        };
        let series = BipolarModel {
            collector_resistance: 75.,
            base_resistance: 180.,
            emitter_resistance: 20.,
            ..model
        };
        let common = [
            ("Rail", "rail", "0", Voltage(sign * 5.)),
            ("Input", "in", "0", Voltage(sign * 0.62)),
            ("Load", "rail", "out", Resistor(2e3)),
            ("Drive", "in", "base", Resistor(1e3)),
        ];
        let caps = BipolarDynamics {
            cje: 1e-9,
            cjc: 5e-10,
            tf: 1e-9,
            tr: 2e-9,
            ..BipolarDynamics::default()
        };
        let embedded = Circuit::new(common.into_iter().chain([(
            "Q",
            "out",
            "0",
            Bipolar("base", series),
        )]))?
        .with_bipolar_dynamics("Q", caps)?;
        let explicit = Circuit::new(common.into_iter().chain([
            ("Q", "c", "e", Bipolar("b", model)),
            ("Rc", "out", "c", Resistor(75.)),
            ("Rb", "base", "b", Resistor(180.)),
            ("Re", "0", "e", Resistor(20.)),
        ]))?
        .with_bipolar_dynamics("Q", caps)?;
        let a = embedded.noise("Input", "out", "base")?;
        let b = explicit.noise("Input", "out", "base")?;
        for hz in [1., 1e4, 1e6] {
            let p = a.at(hz)?;
            let q = b.at(hz)?;
            let ac = explicit.ac(hz, &[("Input", C::ONE)])?;
            let gain = ac.voltage("out")? - ac.voltage("base")?;
            near(p.gain.re, gain.re);
            near(p.gain.im, gain.im);
            near(p.output_density, q.output_density);
            assert_eq!(p.contributions.len(), 8);
            for (x, y) in p.contributions.iter().zip(&q.contributions) {
                near(x.density, y.density);
            }
            assert_eq!(p.contributions[5].kind, NoiseKind::CollectorResistance);
            assert_eq!(p.contributions[6].kind, NoiseKind::BaseResistance);
            assert_eq!(p.contributions[7].kind, NoiseKind::EmitterResistance);
        }
    }
    Ok(())
}
