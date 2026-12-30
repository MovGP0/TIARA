//! Physical invariants and independent Level 1 temperature calculations.
use tiara_spice::{
    Channel, Circuit, Complex64,
    Element::{Current, Mos1, Voltage},
    Error, Mos1Capacitances, Mos1Geometry, Mos1Model,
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
fn gap(t: f64) -> f64 {
    1.16 - 7.02e-4 * t * t / (t + 1108.)
}

#[test]
fn signed_threshold_and_three_paths_to_process_gain() -> Result<(), Error> {
    for (channel, s) in BOTH {
        for (kp, tox, gain) in [
            (Some(50e-6), 20e-9, 50e-6),
            (None, 0., 20e-6),
            (None, 20e-9, 0.06 * 3.9 * 8.854_187_818_8e-12 / 20e-9),
        ] {
            let nominal = Mos1Model {
                channel,
                vto: s * 0.8,
                kp,
                tox,
                kelvin: 310.,
                phi: 0.64,
                gamma: 0.5,
                js: 1e-4,
                ..Default::default()
            };
            assert_eq!(nominal.at_temperature(310.)?, nominal);
            for t in [260., 360., 260.] {
                let m = nominal.at_temperature(t)?;
                let r = t / 310.;
                let shift = (s * 0.5).mul_add(gap(310.) - gap(t), 0.8);
                let phi = (3. * K / Q * t).mul_add(-r.ln(), r.mul_add(0.64 - gap(310.), gap(t)));
                let threshold = 0.5_f64.mul_add(phi - 0.64 + phi.sqrt() - 0.8, shift);
                let ratio = ((gap(310.) / 310. - gap(t) / t) * Q / K).exp();
                near(m.js, 1e-4 * ratio);
                near(m.saturation_current, 1e-14 * ratio);
                near(m.phi, phi);
                near(m.vto, s * threshold);
                // Differentiate the channel by stepping the gate. Drain leakage cancels.
                let drain = |u: f64| -> Result<f64, Error> {
                    let c = Circuit::new([
                        ("D", "d", "0", Voltage(s * 2.)),
                        ("G", "g", "0", Voltage(s * (threshold + u))),
                        ("M", "d", "0", Mos1("g", "0", m)),
                    ])?;
                    Ok(c.op()?.mos1_currents("M")?[0])
                };
                near(drain(1.)? - drain(0.)?, s * gain * 0.5 / r.powf(1.5));
            }
        }
    }
    Ok(())
}

#[test]
fn reverse_bias_charge_integral_matches_ac_current_for_unequal_grading() -> Result<(), Error> {
    for (channel, s) in BOTH {
        let nominal = Mos1Model {
            channel,
            kelvin: 310.,
            vto: s,
            geometry: Mos1Geometry {
                area: [1e-12, 3e-12],
                perimeter: [2e-6, 1e-6],
                multiplier: 2.,
                ..Default::default()
            },
            capacitances: Mos1Capacitances {
                pb: 0.75,
                cbd: Some(2e-12),
                cj: 1.,
                cjsw: 5e-7,
                mj: 0.5,
                mjsw: 0.33,
                ..Default::default()
            },
            ..Default::default()
        };
        for t in [270., 350.] {
            let m = nominal.at_temperature(t)?;
            let r = t / 310.;
            let pb = r.mul_add(0.75 - gap(310.), gap(t)) - 3. * K * t * r.ln() / Q;
            let base = 300.15_f64.mul_add(
                (3. * K / Q).mul_add((310. / 300.15_f64).ln(), (0.75 - gap(310.)) / 310.),
                1.115_087_7,
            );
            let factor = |x: f64, v: f64, mj: f64| {
                mj.mul_add(0.0004_f64.mul_add(x - 300.15, 1.) - v / base, 1.)
            };
            for (index, drain, source, bottom, wall) in
                [(4, 3., 0., 2e-12, 1e-12), (3, 0., 3., 3e-12, 0.5e-12)]
            {
                let mut charge = 0.;
                let mut capacitance = 0.;
                let a = 1. + 3. / pb;
                for (c, mj) in [(bottom, 0.5), (wall, 0.33)] {
                    let zero = 2. * c * factor(t, pb, mj) / factor(310., 0.75, mj);
                    charge += zero * pb * (1. - a.powf(1. - mj)) / (1. - mj);
                    capacitance = zero.mul_add(a.powf(-mj), capacitance);
                }
                let delta =
                    m.charge_changes([0.; 3], [-s * source, s * (drain - source), -s * source])?;
                near(delta[index], s * charge);
                let circuit = Circuit::new([
                    ("D", "d", "0", Voltage(s * drain)),
                    ("S", "s", "0", Voltage(s * source)),
                    ("M", "d", "s", Mos1("0", "0", m)),
                ])?;
                let hz = 1e6;
                let (lead, i) = if index == 4 { ("D", 0) } else { ("S", 2) };
                let currents = circuit
                    .ac(hz, &[(lead, Complex64::ONE)])?
                    .mos1_currents("M")?;
                let imag = std::f64::consts::TAU * hz * capacitance;
                near(currents[i].im, imag);
                near(currents[3].im, -imag);
            }
        }
    }
    Ok(())
}

#[test]
fn equilibrium_channel_and_leads_obey_nyquist_even_with_zero_gm() -> Result<(), Error> {
    for t in [250., 350.] {
        let m = Mos1Model {
            kelvin: t,
            vto: -1.,
            kp: Some(200e-6),
            rd: Some(20.),
            rs: Some(10.),
            saturation_current: 1e-20,
            geometry: Mos1Geometry {
                multiplier: 2.,
                ..Default::default()
            },
            ..Default::default()
        };
        let circuit = Circuit::new([
            ("I", "0", "d", Current(0.)),
            ("M", "d", "0", Mos1("0", "0", m)),
        ])?;
        let p = circuit.noise("I", "d", "0")?.at(1e3)?;
        // Refer each independent noise source to the open drain. Numerical
        // shunts attenuate the signal but have no thermal fluctuations.
        let shunt = 1e-12 + 2e-20 * Q / (K * t);
        let source = 1. / (5_f64.mul_add(shunt, 1.));
        let path = 5_f64.mul_add(source, 2500.);
        let drain = 1. / (path.mul_add(shunt, 1.));
        near(p.gain.re, path.mul_add(drain, 10.));
        for (i, r) in [
            (0, 2500. * drain * drain),
            (3, 10.),
            (4, 5. * (drain * source).powi(2)),
        ] {
            near(p.contributions[i].density.powi(2), 4. * K * t * r);
        }
    }
    Ok(())
}

#[test]
fn rejects_impossible_effective_parameters() {
    let m = Mos1Model::default();
    for t in [-1., 0., f64::NAN, f64::INFINITY, 1., 900.] {
        assert!(m.at_temperature(t).is_err());
    }
    let low = Mos1Model {
        capacitances: Mos1Capacitances {
            pb: 0.05,
            cbs: Some(1e-12),
            ..Default::default()
        },
        ..m
    };
    assert!(low.at_temperature(375.).is_err());
}
