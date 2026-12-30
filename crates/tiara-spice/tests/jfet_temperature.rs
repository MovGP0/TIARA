//! Temperature, junction charge and one-sided noise from independent laws.
use tiara_spice::{
    Channel, Circuit, Complex64,
    Element::{Current, Jfet, Voltage},
    Error, JfetModel, JfetTemperature,
};
const K: f64 = 1.380_649e-23;
const Q: f64 = 1.602_176_634e-19;
const BOTH: [(Channel, f64); 2] = [(Channel::N, 1.), (Channel::P, -1.)];

fn near(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() <= 3e-9 * expected.abs().max(1e-27),
        "{actual:e} expected {expected:e}"
    );
}

#[test]
fn shared_gate_potential_and_two_distinct_depletion_charges() -> Result<(), Error> {
    let law = JfetTemperature {
        activation_energy: 0.87,
        saturation_exponent: 2.5,
        threshold_slope: 0.002,
        beta_exponent: -1.5,
        ..Default::default()
    };
    for (channel, s) in BOTH {
        let nominal = JfetModel {
            channel,
            kelvin: 310.,
            emission: 1.3,
            pb: 0.82,
            cgs: 2e-12,
            cgd: 3e-12,
            ..Default::default()
        };
        assert_eq!(law.at(&nominal, 310.)?, nominal);
        for t in [240., 370., 240.] {
            let m = law.at(&nominal, t)?;
            let ratio = t / 310.;
            near(m.vto, (t - 310.).mul_add(0.002, -2.));
            near(m.beta, 1e-4 / ratio.powf(1.5));
            let eg = 0.87 * Q / (1.3 * K);
            near(
                m.saturation_current,
                1e-14 * ratio.powf(2.5) * (eg * (1. / 310. - 1. / t)).exp(),
            );
            // Eliminate the reference-temperature voltage between the two silicon laws.
            let gap = |x: f64| 1.16 - 7.02e-4 * x.powi(2) / (x + 1108.);
            let potential = (3. * K * t / Q)
                .mul_add(-ratio.ln(), ratio.mul_add(nominal.pb - gap(310.), gap(t)));
            near(m.pb, potential);
            let base = (3. * K * 300.15 / Q).mul_add(
                (310. / 300.15_f64).ln(),
                (310. / 300.15_f64)
                    .recip()
                    .mul_add(nominal.pb - gap(310.), 1.115_087_7),
            );
            let correction = |v: f64, x: f64| 0.0002_f64.mul_add(x - 300.15, 1.5) - 0.5 * v / base;
            let factor = correction(potential, t) / correction(nominal.pb, 310.);
            for (cap, bias, actual) in [
                (2e-12, -0.5, m.gate_charges(-0.5 * s, -s)?[0]),
                (3e-12, -1., m.gate_charges(-0.5 * s, -s)?[1]),
            ] {
                near(
                    actual,
                    s * 2. * factor * cap * potential * (1. - (1. - bias / potential).sqrt()),
                );
            }
            let single = law.at(&JfetModel { cgs: 0., ..nominal }, t)?;
            near(single.cgd, m.cgd);
            near(single.pb, m.pb);
        }
    }
    Ok(())
}

#[test]
fn grounded_channel_gate_admittance_and_two_carrier_streams() -> Result<(), Error> {
    for (channel, sign) in BOTH {
        for n in [0., 4.] {
            let kelvin = 350.;
            let vt = K * kelvin / Q;
            let is = 1e-8_f64;
            let v = -n * vt;
            let flux = (-n).exp();
            let current = 2. * is.mul_add(flux - 1., 1e-12 * v);
            let m = JfetModel {
                channel,
                kelvin,
                saturation_current: is,
                ..Default::default()
            };
            let circuit = Circuit::new([
                ("I", "0", "g", Current(sign * current)),
                ("J", "0", "0", Jfet("g", m)),
            ])?;
            near(circuit.op()?.voltage("g")?, sign * v);
            let admittance = 2. * (is / vt).mul_add(flux, 1e-12);
            let response = circuit.noise("I", "g", "0")?.at(1e3)?;
            near(response.gain.re, 1. / admittance);
            near(
                response.output_density,
                (4. * Q * is * (1. + flux)).sqrt() / admittance,
            );
        }
    }
    Ok(())
}

#[test]
fn equilibrium_includes_channel_and_both_leads_at_the_actual_temperature() -> Result<(), Error> {
    for t in [250., 350.] {
        let m = JfetModel {
            kelvin: t,
            rd: 10.,
            rs: 5.,
            beta: 0.005,
            saturation_current: 1e-20,
            ..Default::default()
        };
        let c = Circuit::new([("I", "0", "d", Current(0.)), ("J", "d", "0", Jfet("0", m))])?;
        let p = c.noise("I", "d", "0")?.at(1e3)?;
        // dId/dVds=2 beta |VTO|. Tiny numerical shunts are below this check's tolerance.
        let thermal = 4. * K * t;
        near(p.gain.re, 65.);
        near(p.output_density.powi(2), thermal * 65.);
        for (i, r) in [(0, 50.), (3, 10.), (4, 5.)] {
            near(p.contributions[i].density.powi(2), thermal * r);
        }
    }
    Ok(())
}

#[test]
fn nonideal_gate_has_an_ac_slope_and_equilibrium_noise_but_no_assumed_biased_noise()
-> Result<(), Error> {
    let m = JfetModel {
        kelvin: 350.,
        emission: 2.,
        saturation_current: 1e-8,
        ..Default::default()
    };
    let scale = 2. * K * 350. / Q;
    let gate = Circuit::new([("I", "0", "g", Current(0.)), ("J", "0", "0", Jfet("g", m))])?;
    let p = gate.noise("I", "g", "0")?.at(1.)?;
    let g = 2e-8 / scale;
    near(p.output_density, (4. * K * 350. * g).sqrt() / (g + 2e-12));
    let driven = Circuit::new([
        ("V", "g", "0", Voltage(-scale)),
        ("J", "0", "0", Jfet("g", m)),
    ])?;
    near(
        -driven.ac(1., &[("V", Complex64::ONE)])?.current("V")?.re,
        g.mul_add((-1_f64).exp(), 2e-12),
    );
    assert!(matches!(
        driven.noise("V", "g", "0"),
        Err(Error::UnsupportedNoise(..))
    ));
    Ok(())
}

#[test]
fn invalid_local_or_unrepresentable_models_fail() {
    let m = JfetModel::default();
    let law = JfetTemperature::default();
    for t in [0., -1., f64::NAN, f64::INFINITY, 0.1] {
        assert!(law.at(&m, t).is_err());
    }
    for bad in [
        JfetTemperature {
            activation_energy: -1.,
            ..law
        },
        JfetTemperature {
            beta_percent: Some(1e8),
            ..law
        },
        JfetTemperature {
            threshold_slope: f64::NAN,
            ..law
        },
    ] {
        assert!(bad.at(&m, 400.).is_err());
    }
}
