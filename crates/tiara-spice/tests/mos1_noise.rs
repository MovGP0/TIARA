//! Independent checks of long-channel terminal and source spectra (TIARA-klgf.41).
use tiara_spice::{
    Channel, Circuit, Complex64 as C, Element::*, Error, Mos1Capacitances, Mos1Geometry, Mos1Model,
    NoiseKind,
};

const BOTH: [(Channel, f64); 2] = [(Channel::N, 1.), (Channel::P, -1.)];
const K4: f64 = 4. * 1.380_649e-23 * 300.15;

fn near(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() <= 1e-8 * expected.abs().max(1e-28),
        "{actual:e} vs {expected:e}"
    );
}

#[test]
fn overdrive_body_effect_and_channel_direction_across_pinch_off() -> Result<(), Error> {
    for (channel, sign) in BOTH {
        for (d, s) in [("out", "0"), ("0", "out")] {
            for multiplier in [1., 3.] {
                let model = Mos1Model {
                    channel,
                    vto: sign * 0.7,
                    kp: Some(50e-6),
                    gamma: 0.4,
                    phi: 0.64,
                    lambda: 0.02,
                    ld: 0.5e-6,
                    geometry: Mos1Geometry {
                        width: 20e-6,
                        length: 3e-6,
                        multiplier,
                        ..Mos1Geometry::default()
                    },
                    ..Mos1Model::default()
                };
                // VSB = 0.17, threshold = 0.7 + 0.4(0.9 - 0.8) = 0.74.
                // Fix the desired drain voltage via DC current into a 1k load.
                for (gate, u) in [(0.5, 0_f64), (1.74, 1.), (2.24, 1.5)] {
                    for v in [0_f64, 1e-10, 0.35, 0.999_999, 1., 1.001, 2.5] {
                        let beta = 50e-6 * 10. * multiplier * 0.02_f64.mul_add(v, 1.);
                        let t = u.min(v);
                        let channel_and_load = (beta * t).mul_add(u - t / 2., v / 1000.);
                        let leakage = 1e-12_f64.mul_add(v + 0.17, multiplier * 1e-14);
                        let current = channel_and_load + leakage;
                        let c = Circuit::new([
                            ("G", "g", "0", Voltage(sign * gate)),
                            ("B", "b", "0", Voltage(-sign * 0.17)),
                            ("I", "0", "out", Current(sign * current)),
                            ("R", "out", "0", Resistor(1000.)),
                            ("M", d, s, Mos1("g", "b", model)),
                        ])?;
                        assert!(sign.mul_add(-v, c.op()?.voltage("out")?).abs() < 1e-10);
                        let p = c.noise("I", "out", "0")?.at(1e3)?;
                        assert_eq!(p.contributions[1].kind, NoiseKind::Channel);
                        let measured = (p.contributions[1].density / p.gain.norm()).powi(2);
                        // Mean and variance of the linear channel profile over
                        // the conducting interval. E[h²]/E[h] = E[h] + var(h)/E[h].
                        let mean = u - t / 2.;
                        let expected = if mean == 0. {
                            0.
                        } else {
                            beta * (mean + t * t / (12. * mean))
                        };
                        near(measured, K4 * expected);
                    }
                }
            }
        }
    }
    Ok(())
}

#[test]
fn zero_drain_bias_obeys_nyquist_with_nonzero_gate_bias() -> Result<(), Error> {
    for (channel, sign) in BOTH {
        let model = Mos1Model {
            channel,
            vto: sign * 0.5,
            kp: Some(1e-3),
            ..Mos1Model::default()
        };
        let c = Circuit::new([
            ("I", "0", "out", Current(0.)),
            ("G", "g", "0", Voltage(sign * 1.5)),
            ("M", "out", "0", Mos1("g", "0", model)),
        ])?;
        let delta = 1e-9;
        let v = |i| c.op_with(&[("I", i)])?.voltage("out");
        let resistance = (v(delta)? - v(-delta)?) / (2. * delta);
        near(resistance, 1000.);
        let p = c.noise("I", "out", "0")?.at(1.)?;
        near(p.output_density, (K4 * resistance).sqrt());
        near(p.contributions[1].density, 0.);
        assert!(p.contributions[2].density > 0.);
    }
    Ok(())
}

#[test]
fn body_sources_keep_their_areas_when_the_channel_reverses() -> Result<(), Error> {
    for (channel, sign) in BOTH {
        // Both diodes are strongly reverse biased. AD uses JS, AS=0
        // selects IS. Only the body node has nonzero AC impedance.
        let model = Mos1Model {
            channel,
            js: 100.,
            saturation_current: 1e-9,
            geometry: Mos1Geometry {
                area: [3e-11, 0.],
                multiplier: 4.,
                ..Mos1Geometry::default()
            },
            ..Mos1Model::default()
        };
        for (d, s) in [("x", "y"), ("y", "x")] {
            let c = Circuit::new([
                ("I", "0", "b", Current(0.)),
                ("R", "b", "0", Resistor(1e3)),
                ("X", "x", "0", Voltage(sign * 2.)),
                ("Y", "y", "0", Voltage(sign * 3.)),
                ("M", d, s, Mos1("y", "b", model)),
            ])?;
            let p = c.noise("I", "b", "0")?.at(1.)?;
            near(p.contributions[1].density, 0.);
            for (term, (kind, sat)) in p.contributions[2..]
                .iter()
                .zip([(NoiseKind::BodySource, 4e-9), (NoiseKind::BodyDrain, 12e-9)])
            {
                assert_eq!(term.kind, kind);
                near(
                    (term.density / p.gain.norm()).powi(2),
                    2. * 1.602_176_634e-19 * sat,
                );
            }
        }
    }
    Ok(())
}

#[test]
fn tied_diffusions_give_two_independent_junctions_with_capacitive_loading() -> Result<(), Error> {
    let vt = 1.380_649e-23 * 300.15 / 1.602_176_634e-19;
    let model = Mos1Model {
        saturation_current: 1e-8,
        capacitances: Mos1Capacitances {
            cbs: Some(1e-12),
            cbd: Some(3e-12),
            ..Mos1Capacitances::default()
        },
        ..Mos1Model::default()
    };
    let c = Circuit::new([
        ("I", "0", "b", Current(0.)),
        ("M", "0", "0", Mos1("0", "b", model)),
    ])?;
    for hz in [1., 1e6] {
        let p = c.noise("I", "b", "0")?.at(hz)?;
        let slope = 2e-8_f64 / vt;
        let y = (slope + 2e-12).hypot(std::f64::consts::TAU * hz * 4e-12);
        near(p.output_density, (K4 * slope).sqrt() / y);
        near(p.contributions[1].density, p.contributions[2].density);
    }
    Ok(())
}

#[test]
fn forward_body_current_reaches_only_the_unclamped_diffusion() -> Result<(), Error> {
    for (channel, sign) in BOTH {
        let model = Mos1Model {
            channel,
            vto: sign,
            saturation_current: 1e-12,
            ..Mos1Model::default()
        };
        // At the driven drain, the only path is the forward diode.
        // The channel is off and the source is tied to the body.
        let c = Circuit::new([
            ("I", "out", "0", Current(sign * 1e-4)),
            ("M", "out", "0", Mos1("0", "0", model)),
        ])?;
        let p = c.noise("I", "out", "0")?.at(100.)?;
        let bias = -sign * c.op()?.voltage("out")?;
        assert!((0.4..0.5).contains(&bias));
        let current = bias.mul_add(-1e-12, 1e-4);
        let charge = 1.602_176_634e-19;
        let power = 2. * charge * current / (2. * charge * bias / K4).tanh();
        near(p.input_density.ok_or(Error::NonFinite)?.powi(2), power);
        near(p.contributions[0].density, 0.);
        near(p.contributions[1].density, 0.);
        near(p.contributions[2].density, p.output_density);
    }
    Ok(())
}

#[test]
fn sheet_and_explicit_lead_resistors_have_the_same_noise_and_gain() -> Result<(), Error> {
    for (channel, sign) in BOTH {
        let bare = Mos1Model {
            channel,
            vto: sign * 0.7,
            kp: Some(1e-3),
            lambda: 0.03,
            tox: 1e-7,
            geometry: Mos1Geometry {
                multiplier: 2.,
                squares: [3., 7.],
                ..Mos1Geometry::default()
            },
            ..Mos1Model::default()
        };
        let model = Mos1Model {
            rsh: 80.,
            rs: Some(70.),
            ..bare
        };
        let common = [
            ("G", "g", "0", Voltage(sign * 1.5)),
            ("V", "in", "0", Voltage(sign * 5.)),
            ("R", "in", "out", Resistor(2000.)),
        ];
        let embedded = Circuit::new(common.into_iter().chain([(
            "M",
            "out",
            "0",
            Mos1("g", "0", model),
        )]))?;
        let explicit = Circuit::new(common.into_iter().chain([
            ("M", "x", "y", Mos1("g", "0", bare)),
            ("RD", "out", "x", Resistor(120.)),
            ("RS", "0", "y", Resistor(35.)),
        ]))?;
        let sweep = embedded.noise("G", "out", "0")?;
        let reference = explicit.noise("G", "out", "0")?;
        for hz in [1., 1e6, 1e9] {
            let p = sweep.at(hz)?;
            let other = reference.at(hz)?;
            let gain = explicit.ac(hz, &[("G", C::ONE)])?.voltage("out")?;
            near(p.gain.re, gain.re);
            near(p.gain.im, gain.im);
            near(p.output_density, other.output_density);
            assert_eq!(p.contributions.len(), 6);
            for (a, b) in p.contributions.iter().zip(&other.contributions) {
                near(a.density, b.density);
            }
        }
    }
    Ok(())
}
