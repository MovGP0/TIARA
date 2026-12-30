//! Independent temperature and equilibrium checks for Gummel-Poon devices.
use tiara_spice::{
    BipolarModel, BipolarParameters, BipolarTemperature, Circuit, Complex64 as C, Element::*,
    Error, Polarity,
};

const K: f64 = 1.380_649e-23;
const Q: f64 = 1.602_176_634e-19;
const BOTH: [(Polarity, f64); 2] = [(Polarity::Npn, 1.), (Polarity::Pnp, -1.)];

fn near(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() <= 3e-9 * expected.abs().max(1e-8),
        "{actual:e} expected {expected:e}"
    );
}

fn transport(polarity: Polarity) -> BipolarParameters {
    BipolarParameters {
        model: BipolarModel {
            polarity,
            kelvin: 310.,
            saturation_current: 2e-15,
            forward_beta: 80.,
            reverse_beta: 4.,
            forward_emission: 1.04,
            reverse_emission: 1.11,
            emitter_leakage: 3e-12,
            collector_leakage: 7e-12,
            emitter_leak_emission: 1.5,
            collector_leak_emission: 2.,
            ..BipolarModel::default()
        },
        ..BipolarParameters::default()
    }
}

// Vary each junction independently. NF and NR occur in voltage exponents,
// NE and NC in both voltage and temperature exponents.
fn expected(t: f64, be: f64, bc: f64) -> [f64; 3] {
    let vt = K * t / Q;
    let ratio = t / 310.;
    let factor = ratio.powf(2.5) * (1.08 * Q / K * (1. / 310. - 1. / t)).exp();
    let gain = ratio.powf(-0.75);
    let diffusion = |v: f64, emission: f64| 2e-15 * factor * (v / (emission * vt)).exp_m1();
    let leakage =
        |v: f64, emission: f64| factor.powf(1. / emission) * (v / (emission * vt)).exp_m1() / gain;
    let forward = diffusion(be, 1.04);
    let reverse = diffusion(bc, 1.11);
    let base_e = 3e-12_f64.mul_add(leakage(be, 1.5), be.mul_add(1e-12, forward / (80. * gain)));
    let base_c = 7e-12_f64.mul_add(leakage(bc, 2.), bc.mul_add(1e-12, reverse / (4. * gain)));
    [
        forward - reverse - base_c,
        base_e + base_c,
        reverse - forward - base_e,
    ]
}

#[test]
fn signed_forward_reverse_and_leakage_balance_at_both_polarities() -> Result<(), Error> {
    let law = BipolarTemperature {
        activation_energy: 1.08,
        saturation_exponent: 2.5,
        gain_exponent: -0.75,
        ..BipolarTemperature::default()
    };
    for (polarity, sign) in BOTH {
        let nominal = transport(polarity);
        assert_eq!(law.at(&nominal, 310.)?, nominal);
        for kelvin in [370., 245., 310., 370.] {
            let model = law.at(&nominal, kelvin)?.model;
            let circuit = Circuit::new([
                ("Vc", "c", "0", Voltage(0.)),
                ("Vb", "b", "0", Voltage(0.)),
                ("Ve", "e", "0", Voltage(0.)),
                ("Q", "c", "e", Bipolar("b", model)),
            ])?;
            for (be, bc) in [
                (0.55, -2.),
                (-1., 0.55),
                (0., 0.),
                (0.52, 0.51),
                (-1., -2.),
                (0.6, 0.),
                (0., 0.6),
            ] {
                let p = circuit.op_with(&[("Vc", -sign * bc), ("Ve", -sign * be)])?;
                let currents = p.bipolar_currents("Q")?;
                for ((i, want), source) in currents
                    .into_iter()
                    .zip(expected(kelvin, be, bc))
                    .zip(["Vc", "Vb", "Ve"])
                {
                    near(i, sign * want);
                    near(-p.current(source)?, sign * want);
                }
                near(currents.iter().sum(), 0.);
            }
        }
    }
    Ok(())
}

#[test]
fn gain_override_and_lead_coefficients_are_independent() -> Result<(), Error> {
    let mut nominal = transport(Polarity::Npn);
    let model = &mut nominal.model;
    model.collector_resistance = 20.;
    model.emitter_resistance = 10.;
    model.base_resistance = 80.;
    model.minimum_base_resistance = Some(5.);
    model.half_resistance_current = 1e-4;
    let law = BipolarTemperature {
        collector: [1e-3, 1e-5],
        emitter: [-1e-3, 1e-5],
        base: [2e-3, 0.],
        minimum_base: [-2e-3, 0.],
        half_current: [0., 2e-5],
        forward_gain: Some([3e-3, 1e-5]),
        gain_exponent: 2.,
        ..BipolarTemperature::default()
    };
    for (t, rc, re, rb, rbm, beta) in [
        (260., 19.5, 10.75, 72., 5.5, 70.),
        (360., 21.5, 9.75, 88., 4.5, 94.),
    ] {
        let m = law.at(&nominal, t)?.model;
        near(m.collector_resistance, rc);
        near(m.emitter_resistance, re);
        near(m.base_resistance, rb);
        near(m.minimum_base_resistance.unwrap_or_default(), rbm);
        near(m.half_resistance_current, 1.05e-4);
        near(m.forward_beta, beta);
        near(m.reverse_beta, 4. * (t / 310.).powi(2));
    }
    Ok(())
}

#[test]
fn hot_leads_and_junctions_obey_nyquist_at_equilibrium() -> Result<(), Error> {
    for (polarity, _) in BOTH {
        let mut nominal = transport(polarity);
        let m = &mut nominal.model;
        m.forward_emission = 1.;
        m.reverse_emission = 1.;
        m.collector_resistance = 30.;
        m.base_resistance = 40.;
        m.emitter_resistance = 50.;
        m.saturation_current = 1e-4;
        let law = BipolarTemperature {
            activation_energy: 0.,
            saturation_exponent: 0.,
            collector: [0.002, 0.],
            ..BipolarTemperature::default()
        };
        for kelvin in [245., 390.] {
            let effective = law.at(&nominal, kelvin)?;
            let circuit = Circuit::new([
                ("I", "b", "c", Current(0.)),
                ("Q", "c", "0", Bipolar("b", effective.model)),
            ])?;
            let noise = circuit.noise("I", "c", "b")?.at(1e3)?;
            assert_eq!(noise.contributions.len(), 6);
            let delta = 1e-9;
            let voltage = |i| -> Result<f64, Error> {
                let p = circuit.op_with(&[("I", i)])?;
                Ok(p.voltage("c")? - p.voltage("b")?)
            };
            let resistance = (voltage(delta)? - voltage(-delta)?) / (2. * delta);
            let z = circuit.ac(1e3, &[("I", C::ONE)])?.voltage("c")?
                - circuit.ac(1e3, &[("I", C::ONE)])?.voltage("b")?;
            near(z.re, resistance);
            near(noise.output_density.powi(2) / (4. * K * kelvin), resistance);
        }
    }
    Ok(())
}

#[test]
fn depletion_uses_the_silicon_gap_and_each_junctions_grading() -> Result<(), Error> {
    let mut nominal = BipolarParameters::default();
    nominal.dynamics.cje = 1e-9;
    nominal.dynamics.cjc = 2e-9;
    nominal.dynamics.mje = 0.25;
    nominal.dynamics.mjc = 0.5;
    nominal.substrate.cjs = 4e-9;
    nominal.substrate.mjs = 0.4;
    let t = 350.;
    let hot = BipolarTemperature::default().at(&nominal, t)?;
    let gap = |v: f64| 1.16 - 7.02e-4 * v * v / (v + 1108.);
    let r = t / 300.15;
    let potential = (3. * K * t / Q).mul_add(-r.ln(), r.mul_add(0.75 - gap(300.15), gap(t)));
    for (v, c, grading, scale) in [
        (hot.dynamics.vje, hot.dynamics.cje, 0.25, 1e-9),
        (hot.dynamics.vjc, hot.dynamics.cjc, 0.5, 2e-9),
        (hot.substrate.vjs, hot.substrate.cjs, 0.4, 4e-9),
    ] {
        near(v, potential);
        let relative = 400e-6_f64.mul_add(t - 300.15, -(potential - 0.75) / 0.75);
        assert!((c / scale - f64::mul_add(grading, relative, 1.)).abs() < 2e-7);
    }
    Ok(())
}

#[test]
fn reject_zero_kelvin_nonpositive_leads_and_numeric_loss() {
    let mut nominal = BipolarParameters::default();
    nominal.model.base_resistance = 100.;
    let law = BipolarTemperature {
        base: [-0.01, 0.],
        ..BipolarTemperature::default()
    };
    for t in [-1., 0., 1., 400.15, f64::INFINITY, f64::NAN] {
        assert!(law.at(&nominal, t).is_err());
    }
}
