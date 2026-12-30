//! TIARA-klgf.26.2. Compare terminal currents with the square law and KCL.
use tiara_spice::{
    Channel, Circuit,
    Element::{Mos1, Resistor, Voltage},
    Error, Mos1Geometry, Mos1Model,
};

fn close(got: f64, want: f64) {
    assert!(
        (got - want).abs() < 1e-9_f64.mul_add(want.abs(), 1e-14),
        "{got:e} expected {want:e}"
    );
}
fn fixture(model: &Mos1Model, [d, g, s, b]: [f64; 4]) -> Result<Circuit<'static>, Error> {
    Circuit::new([
        ("D", "d", "0", Voltage(d)),
        ("G", "g", "0", Voltage(g)),
        ("S", "s", "0", Voltage(s)),
        ("B", "b", "0", Voltage(b)),
        ("M", "d", "s", Mos1("g", "b", *model)),
    ])
}

#[test]
fn signed_threshold_reversal_and_geometry() -> Result<(), Error> {
    for (channel, sign) in [(Channel::N, 1.), (Channel::P, -1.)] {
        let m = Mos1Model {
            channel,
            vto: sign,
            kp: Some(50e-6),
            lambda: 0.02,
            phi: 0.64,
            gamma: 0.5,
            ld: 1e-6,
            geometry: Mos1Geometry {
                width: 20e-6,
                length: 7e-6,
                multiplier: 3.,
                ..Default::default()
            },
            ..Default::default()
        };
        // VBS = -0.8 raises the threshold by (sqrt(1.44)-sqrt(0.64))/2.
        for (gate, drain, shape) in [
            (1., 2., 0.),
            (2.2, 0.5, 0.375),
            (2.2, 1., 0.5),
            (2.2, 3., 0.5),
        ] {
            for reverse in [false, true] {
                let (d, s) = if reverse { (0., drain) } else { (drain, 0.) };
                let point = fixture(&m, [d, gate, s, -0.8].map(|v| sign * v))?.op()?;
                let amps = sign * 50e-6 * 12. * shape * 0.02_f64.mul_add(drain, 1.);
                let channel_current = if reverse { -amps } else { amps };
                let leakage = |v: f64| sign * 1e-12_f64.mul_add(v + 0.8, 3e-14);
                let actual = point.mos1_currents("M")?;
                close(point.current("M")?, channel_current + leakage(d));
                close(actual[1], 0.);
                close(actual[2], -channel_current + leakage(s));
                close(actual[3], -leakage(s) - leakage(d));
                for (port, current) in ["D", "G", "S", "B"].into_iter().zip(actual) {
                    close(-point.current(port)?, current);
                }
            }
        }
    }
    Ok(())
}

#[test]
fn sheet_and_explicit_resistors_match_external_network() -> Result<(), Error> {
    let m = Mos1Model {
        rsh: 100.,
        rd: Some(38.),
        vto: 1.,
        kp: Some(1e-3),
        geometry: Mos1Geometry {
            multiplier: 2.,
            squares: [4., 3.],
            ..Default::default()
        },
        ..Default::default()
    };
    let p = fixture(&m, [4., 3., 0., 0.])?.op()?;
    let q = Circuit::new([
        ("V", "v", "0", Voltage(4.)),
        ("G", "g", "0", Voltage(3.)),
        ("Rd", "v", "d", Resistor(19.)),
        ("Rs", "s", "0", Resistor(150.)),
        (
            "M",
            "d",
            "s",
            Mos1(
                "g",
                "0",
                Mos1Model {
                    rd: None,
                    rsh: 0.,
                    ..m
                },
            ),
        ),
    ])?
    .op()?;
    close(p.current("M")?, q.current("Rd")?);
    close(p.mos1_currents("M")?[2], -q.current("Rs")?);
    assert!(p.current("M")? > 1e-3);
    Ok(())
}

#[test]
fn bulk_diodes_resolve_density_and_area_per_terminal() -> Result<(), Error> {
    for source in [0., 3e-10] {
        let m = Mos1Model {
            js: 1e-3,
            geometry: Mos1Geometry {
                area: [2e-10, source],
                ..Default::default()
            },
            ..Default::default()
        };
        let p = fixture(&m, [0., -1., 0., 0.4])?.op()?;
        let vt = 1.380_649e-23 * 300.15 / 1.602_176_634e-19;
        let scale = (0.4_f64 / vt).exp_m1();
        let [drain, _, src, bulk] = p.mos1_currents("M")?;
        let currents = if source == 0. {
            [2e-13, 1e-14]
        } else {
            [2e-13, 3e-13]
        };
        for (current, sat) in [drain, src].into_iter().zip(currents) {
            close(-current, scale.mul_add(sat, 4e-13));
        }
        close(bulk, -drain - src);
    }
    Ok(())
}

#[test]
fn invalid_models_and_floating_gate_are_rejected() -> Result<(), Error> {
    let m = Mos1Model::default();
    for invalid in [
        Mos1Model {
            ld: 0.5 * m.geometry.length,
            ..m
        },
        Mos1Model { rd: Some(-1.), ..m },
        Mos1Model {
            kp: Some(f64::NAN),
            ..m
        },
        Mos1Model { phi: 0., ..m },
        Mos1Model { tox: -1., ..m },
    ] {
        assert!(fixture(&invalid, [0.; 4]).is_err());
    }
    let net = Circuit::new([("M", "0", "0", Mos1("g", "0", Mos1Model { tox: 1e-7, ..m }))])?;
    assert!(matches!(net.op(), Err(Error::Singular(_))));
    Ok(())
}

#[test]
fn loaded_inverter_satisfies_kcl_in_each_region() -> Result<(), Error> {
    for (channel, sign) in [(Channel::N, 1.), (Channel::P, -1.)] {
        let model = Mos1Model {
            channel,
            vto: sign,
            kp: Some(1e-3),
            ..Default::default()
        };
        for gate in [0., 2., 5.] {
            let net = Circuit::new([
                ("V", "rail", "0", Voltage(sign * 5.)),
                ("G", "g", "0", Voltage(sign * gate)),
                ("R", "rail", "d", Resistor(1000.)),
                ("M", "d", "0", Mos1("g", "0", model)),
            ])?;
            let point = net.op()?;
            let drain = sign * point.voltage("d")?;
            let u = (gate - 1.).max(0.);
            let channel_current = if drain >= u {
                0.5e-3 * u * u
            } else {
                1e-3 * drain * (-0.5_f64).mul_add(drain, u)
            };
            assert!((0.0..=5.).contains(&drain));
            close(point.current("R")?, point.current("M")?);
            close(
                (5. - drain) / 1000.,
                drain.mul_add(1e-12, channel_current + 1e-14),
            );
        }
    }
    Ok(())
}
