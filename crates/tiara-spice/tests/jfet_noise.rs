//! Independent gradual-channel and terminal checks for TIARA-klgf.40.
use tiara_spice::{Channel, Circuit, Complex64 as C, Element::*, Error, JfetModel, NoiseKind};
const K4: f64 = 4. * 1.380_649e-23 * 300.15;
const BOTH: [(Channel, f64); 2] = [(Channel::N, 1.), (Channel::P, -1.)];

fn near(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() <= 3e-9 * expected.abs().max(1e-28),
        "{actual:e} vs {expected:e}"
    );
}

#[test]
fn square_channel_limits_are_continuous_in_both_directions() -> Result<(), Error> {
    for (channel, sign) in BOTH {
        for reverse in [false, true] {
            let (drain, source) = if reverse { ("0", "out") } else { ("out", "0") };
            let model = JfetModel {
                channel,
                lambda: 0.02,
                ..JfetModel::default()
            };
            for drop in [0_f64, 1e-12, 0.2, 0.999_999, 1., 1.5, 4.] {
                // At Vgs=-1 and Vto=-2, the conducting end has 1 V overdrive.
                let end = (1. - drop).max(0.);
                let beta = model.beta * model.lambda.mul_add(drop, 1.);
                let branch = beta * (-end).mul_add(end, 1.);
                let current = 0.001_f64.mul_add(drop, branch) + 1e-12_f64.mul_add(1. + drop, 1e-14);
                let c = Circuit::new([
                    ("Vg", "g", "0", Voltage(-sign)),
                    ("I", "0", "out", Current(sign * current)),
                    ("R", "out", "0", Resistor(1000.)),
                    ("J", drain, source, Jfet("g", model)),
                ])?;
                assert!(sign.mul_add(-drop, c.op()?.voltage("out")?).abs() < 1e-10);
                let n = c.noise("I", "out", "0")?.at(1e3)?;
                assert_eq!(n.contributions[1].kind, NoiseKind::Channel);
                let measured = n.contributions[1].density / n.gain.norm();
                // Closed form for h proportional to u. Gamma runs from
                // one at zero drain drop to 2/3 at pinch-off.
                let gamma = (2. / 3.) * (1. + end * end / (1. + end));
                near(measured.powi(2), K4 * 2. * beta * gamma);
            }
        }
    }
    Ok(())
}

#[test]
fn cubic_channel_saturation_cutoff_and_negative_local_conductivity() -> Result<(), Error> {
    let device = |gate, b| {
        Circuit::new([
            ("Vg", "g", "0", Voltage(gate)),
            ("V", "in", "0", Voltage(4.)),
            ("R", "in", "out", Resistor(1e3)),
            ("I", "0", "out", Current(0.)),
            (
                "J",
                "out",
                "0",
                Jfet(
                    "g",
                    JfetModel {
                        b,
                        ..JfetModel::default()
                    },
                ),
            ),
        ])
    };
    let cubic = device(-1., 0.)?;
    let p = cubic.noise("I", "out", "0")?.at(10.)?;
    // For b=0, Vto=-2 and Pb=1, h(u)=beta*u². Integral ratio
    // (1/5)/(1/3)=3/5 with unit overdrive and pinched-off drain.
    near(
        (p.contributions[1].density / p.gain.norm()).powi(2),
        K4 * 1e-4 * 0.6,
    );
    let cutoff = device(-3., 1.)?;
    let off = cutoff.noise("I", "out", "0")?.at(10.)?;
    near(off.contributions[1].density, 0.);
    // B greater than one can give negative local conductivity when
    // the built-in potential is much smaller than the overdrive.
    let bad = Circuit::new([
        ("V", "out", "0", Voltage(0.)),
        (
            "Jbad",
            "out",
            "0",
            Jfet(
                "0",
                JfetModel {
                    b: 5.,
                    pb: 0.01,
                    ..JfetModel::default()
                },
            ),
        ),
    ])?;
    assert!(
        matches!(bad.noise("V","out","0"),Err(Error::UnsupportedNoise(name,_)) if name=="Jbad")
    );
    Ok(())
}

#[test]
fn tied_channel_ends_give_two_independent_gate_sources_filtered_by_both_capacitances()
-> Result<(), Error> {
    let saturation = 1e-9;
    let vt = 1.380_649e-23 * 300.15 / 1.602_176_634e-19;
    for (channel, sign) in BOTH {
        let model = JfetModel {
            channel,
            saturation_current: saturation,
            cgs: 10e-12,
            cgd: 5e-12,
            ..JfetModel::default()
        };
        let c = Circuit::new([
            ("I", "0", "g", Current(0.)),
            ("J", "0", "0", Jfet("g", model)),
        ])?;
        for hz in [1., 1e6] {
            let p = c.noise("I", "g", "0")?.at(hz)?;
            let slope = saturation / vt;
            let y = (2. * (slope + 1e-12)).hypot(std::f64::consts::TAU * hz * 15e-12);
            near(p.output_density, (K4 * 2. * slope).sqrt() / y);
            near(p.contributions[0].density, 0.);
            near(p.contributions[1].density, p.contributions[2].density);
        }
        let biased = Circuit::new([
            ("V", "in", "0", Voltage(-sign)),
            ("R", "g", "in", Resistor(1e3)),
            ("I", "0", "g", Current(0.)),
            ("J", "0", "0", Jfet("g", model)),
        ])?;
        let p = biased.noise("I", "g", "0")?.at(10.)?;
        for term in &p.contributions[2..] {
            near(
                (term.density / p.gain.norm()).powi(2),
                2. * 1.602_176_634e-19 * saturation,
            );
        }
    }
    Ok(())
}

#[test]
fn embedded_series_resistances_match_explicit_sources_and_complex_gain() -> Result<(), Error> {
    for (channel, sign) in BOTH {
        let bare = JfetModel {
            channel,
            b: 0.65,
            lambda: 0.01,
            cgs: 2e-12,
            cgd: 1e-12,
            ..JfetModel::default()
        };
        let model = JfetModel {
            rd: 70.,
            rs: 45.,
            ..bare
        };
        let common = [
            ("Vg", "g", "0", Voltage(-sign)),
            ("Vd", "in", "0", Voltage(sign * 5.)),
            ("R", "in", "out", Resistor(1e4)),
        ];
        let embedded = Circuit::new(common.into_iter().chain([(
            "J",
            "out",
            "0",
            Jfet("g", model),
        )]))?;
        let explicit = Circuit::new(common.into_iter().chain([
            ("J", "x", "y", Jfet("g", bare)),
            ("RD", "out", "x", Resistor(model.rd)),
            ("RS", "0", "y", Resistor(model.rs)),
        ]))?;
        let analysis = embedded.noise("Vg", "out", "0")?;
        let reference = explicit.noise("Vg", "out", "0")?;
        for hz in [10., 1e6, 1e8] {
            let actual = analysis.at(hz)?;
            let expected = reference.at(hz)?;
            let gain = embedded.ac(hz, &[("Vg", C::ONE)])?.voltage("out")?;
            near(actual.gain.re, gain.re);
            near(actual.gain.im, gain.im);
            near(actual.output_density, expected.output_density);
            assert_eq!(actual.contributions.len(), 6);
            for (term, want) in actual.contributions.iter().zip(&expected.contributions) {
                near(term.density, want.density);
            }
        }
    }
    Ok(())
}

#[test]
fn mixed_doping_thermal_noise_follows_integrated_local_conductivity() -> Result<(), Error> {
    for b in [0.35, 0.65, 1.3] {
        let model = JfetModel {
            b,
            lambda: 0.03,
            ..JfetModel::default()
        };
        let c = Circuit::new([
            ("G", "gate", "0", Voltage(-1.)),
            ("I", "0", "out", Current(1e-3)),
            ("R", "out", "0", Resistor(600.)),
            ("J", "out", "0", Jfet("gate", model)),
        ])?;
        let drop = c.op()?.voltage("out")?;
        assert!((0.3..0.6).contains(&drop));
        let p = c.noise("I", "out", "0")?.at(100.)?;
        // At unit overdrive and pb-vto=3, h/beta = 2bu+(1-b)u².
        // Check the production quadrature against closed antiderivatives.
        let tail = 1. - b;
        let first = |u: f64| u.powi(2) * (tail / 3.).mul_add(u, b);
        let second = |u: f64| {
            u.powi(3)
                * (tail.powi(2) / 5.)
                    .mul_add(u, b * tail)
                    .mul_add(u, 4. * b.powi(2) / 3.)
        };
        let end = 1. - drop;
        let mean = (second(1.) - second(end)) / (first(1.) - first(end));
        let expected = K4 * model.beta * model.lambda.mul_add(drop, 1.) * mean;
        near(
            (p.contributions[1].density / p.gain.norm()).powi(2),
            expected,
        );
    }
    Ok(())
}

#[test]
fn zero_bias_jfet_noise_matches_independently_measured_resistance() -> Result<(), Error> {
    for (channel, _) in BOTH {
        let c = Circuit::new([
            ("I", "0", "out", Current(0.)),
            (
                "J",
                "out",
                "0",
                Jfet(
                    "0",
                    JfetModel {
                        channel,
                        ..JfetModel::default()
                    },
                ),
            ),
        ])?;
        let delta = 1e-9;
        let plus = c.op_with(&[("I", delta)])?.voltage("out")?;
        let minus = c.op_with(&[("I", -delta)])?.voltage("out")?;
        let resistance = (plus - minus) / (2. * delta);
        assert!((resistance / 2500. - 1.).abs() < 1e-8);
        let point = c.noise("I", "out", "0")?.at(1.)?;
        near(point.gain.re, resistance);
        // The numerical shunt affects the measured impedance but has
        // no thermal fluctuations. Its fractional contribution is <3 ppb.
        near(point.output_density, (K4 * resistance).sqrt());
    }
    Ok(())
}
