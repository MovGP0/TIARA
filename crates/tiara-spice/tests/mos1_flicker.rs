//! Check intrinsic MOS flicker independently of load and white spectrum.
use tiara_spice::{
    Channel, Circuit, Element::*, Error, Mos1Flicker, Mos1Geometry, Mos1Model, NoiseKind,
};
const LAWS: [Mos1Flicker; 4] = [
    Mos1Flicker::Length,
    Mos1Flicker::Area,
    Mos1Flicker::Transconductance,
    Mos1Flicker::SpiceSharp,
];
const MU0: f64 = 1.256_637_061_27e-6;
const EPS0: f64 = 1. / (MU0 * 299_792_458. * 299_792_458.);

fn fixture(law: Mos1Flicker) -> Mos1Model {
    Mos1Model {
        vto: 1.,
        kp: Some(100e-6),
        ld: 0.5e-6,
        tox: 100e-9,
        geometry: Mos1Geometry {
            width: 20e-6,
            length: 3e-6,
            ..Default::default()
        },
        flicker_coefficient: 1e-22,
        flicker_exponent: 1.5,
        flicker_law: Some(law),
        // Large enough to corrupt a calculation based on terminal current.
        saturation_current: 1e-5,
        ..Default::default()
    }
}

#[test]
fn current_probe_separates_channel_flicker_from_leakage_and_transfer() -> Result<(), Error> {
    for (channel, sign) in [(Channel::N, 1.), (Channel::P, -1.)] {
        for (d, s) in [("out", "0"), ("0", "out")] {
            for law in LAWS {
                for (width, length, tox, m, u) in [
                    (20., 2., 100., 1., 1.),
                    (40., 2., 100., 1., 1.),
                    (20., 4., 100., 1., 1.),
                    (20., 2., 200., 1., 1.),
                    (20., 2., 100., 3., 1.),
                    (20., 2., 100., 1., 0.5),
                    (20., 2., 100., 1., 0.),
                ] {
                    let mut model = fixture(law);
                    model.channel = channel;
                    model.vto = sign;
                    model.tox = tox * 1e-9;
                    model.geometry.width = width * 1e-6;
                    model.geometry.length = (length + 1.) * 1e-6;
                    model.geometry.multiplier = m;
                    let c = Circuit::new([
                        ("V", "rail", "0", Voltage(sign * 5.)),
                        ("G", "g", "0", Voltage(sign * (1. + u))),
                        ("R", "rail", "out", Resistor(100.)),
                        ("I", "0", "out", Current(0.)),
                        ("M", d, s, Mos1("g", "0", model)),
                    ])?;
                    assert!(sign * c.op()?.voltage("out")? > u);
                    let sweep = c.noise("I", "out", "0")?;
                    let gm = 100e-6 * (width / length) * u;
                    let id = gm * u / 2.;
                    let area = width * length * 1e-12;
                    let cox = 3.9 * EPS0 / (tox * 1e-9);
                    for hz in [0.1, 1., 100., 1e6] {
                        let p = sweep.at(hz)?;
                        let source = &p.contributions[2];
                        assert_eq!(source.kind, NoiseKind::Flicker);
                        let measured = (source.density / p.gain.norm()).powi(2);
                        let wanted = m * 1e-22 / cox
                            * match law {
                                Mos1Flicker::Length => {
                                    id * id.sqrt() / (length * length * 1e-12 * hz)
                                }
                                Mos1Flicker::Area => id * id.sqrt() / (area * hz),
                                Mos1Flicker::Transconductance => gm * gm / (area * hz * hz.sqrt()),
                                Mos1Flicker::SpiceSharp => {
                                    id * id.sqrt() / (m.sqrt() * area * hz * cox)
                                }
                            };
                        assert!(
                            (measured - wanted).abs() <= 1e-9 * wanted,
                            "{law:?} {measured} vs {wanted}"
                        );
                    }
                }
            }
        }
    }
    Ok(())
}

#[test]
fn conducting_channel_at_zero_drain_bias_has_white_noise_but_no_flicker() -> Result<(), Error> {
    for law in LAWS {
        let c = Circuit::new([
            ("I", "0", "out", Current(0.)),
            ("G", "g", "0", Voltage(2.)),
            ("M", "out", "0", Mos1("g", "0", fixture(law))),
        ])?;
        let p = c.noise("I", "out", "0")?.at(1.)?;
        assert!(p.contributions[0].density > 0.);
        assert_eq!(p.contributions[1].kind, NoiseKind::Flicker);
        assert_eq!(p.contributions[1].density.to_bits(), 0_f64.to_bits());
    }
    Ok(())
}

#[test]
fn enabled_noise_requires_oxide_and_a_law() {
    let valid = fixture(Mos1Flicker::Length);
    assert!(valid.valid());
    for model in [
        Mos1Model {
            flicker_coefficient: -1.,
            ..valid
        },
        Mos1Model {
            flicker_exponent: 0.,
            ..valid
        },
        Mos1Model {
            flicker_exponent: f64::NAN,
            ..valid
        },
        Mos1Model {
            flicker_coefficient: f64::INFINITY,
            ..valid
        },
        Mos1Model { tox: 0., ..valid },
        Mos1Model {
            flicker_law: None,
            ..valid
        },
    ] {
        assert!(!model.valid());
    }
}
