//! Uniform line verification against circuit laws (TIARA-klgf.31.7.3).
use std::f64::consts::TAU;
use tiara_spice::{
    Circuit, Complex64 as C,
    Element::{DistributedLine, Resistor, Voltage},
    Error, Integration, Rlgc,
};

// Lossless parameters give 50 ohms and 5 ns per metre.
const CABLE: Rlgc = Rlgc {
    resistance: 0.,
    inductance: 250e-9,
    conductance: 0.,
    capacitance: 100e-12,
    length: 1.,
};

fn near(got: impl Into<C>, expected: impl Into<C>) {
    let (a, b) = (got.into(), expected.into());
    assert!((a - b).norm() < 2e-12 * (1. + b.norm()), "{a} vs {b}");
}

fn loaded(line: Rlgc, load: f64) -> Result<Circuit<'static>, Error> {
    Circuit::new([
        ("V", "in", "0", Voltage(1.)),
        ("Rs", "in", "a", Resistor(50.)),
        ("O", "a", "0", DistributedLine(["b", "0"], line)),
        ("Rl", "b", "0", Resistor(load)),
    ])
}

#[test]
fn dc_limits_and_differential_returns() -> Result<(), Error> {
    for (r, g) in [(0., 0.), (10., 0.), (0., 0.01)] {
        let line = Rlgc {
            resistance: r,
            conductance: g,
            length: 2.,
            ..CABLE
        };
        let circuit = Circuit::new([
            ("V", "a", "0", Voltage(1.)),
            ("Ref", "ref", "0", Voltage(3.)),
            ("O", "a", "0", DistributedLine(["b", "ref"], line)),
            ("Load", "b", "ref", Resistor(100.)),
        ])?;
        let dc = circuit.op()?;
        let output = 100. / 2_f64.mul_add(r, 100.);
        near(dc.voltage("b")?, 3. + output);
        let [input, far] = dc.line_currents("O")?;
        near(far, -output / 100.);
        near(input, 2_f64.mul_add(g, -far));
        near(input, dc.current("O")?);
        near(input, -dc.current("V")?);
        near(dc.current("Ref")?, 0.);
        let ac = circuit.ac(0., &[("V", C::ONE), ("Ref", C::I)])?;
        near(ac.voltage("b")?, C::new(output, 1.));
    }
    Ok(())
}

#[test]
fn resistive_leakage_has_exact_open_and_short_impedances() -> Result<(), Error> {
    // Characteristic impedance 20 ohms, attenuation 0.1 Np per metre.
    for length in [0.01_f64, 10., 30., 2e4] {
        let line = Rlgc {
            resistance: 2.,
            conductance: 0.005,
            length,
            ..Rlgc::default()
        };
        let tanh = (0.1 * length).tanh();
        for (short, impedance) in [(false, 20. / tanh), (true, 20. * tanh)] {
            let mut network = vec![
                ("V", "a", "0", Voltage(1.)),
                ("O", "a", "0", DistributedLine(["b", "0"], line)),
            ];
            if short {
                network.push(("short", "b", "0", Voltage(0.)));
            }
            let point = Circuit::new(network)?.op()?;
            near(point.current("O")?, impedance.recip());
            let far = if short {
                0.
            } else {
                (0.1 * length).cosh().recip()
            };
            near(point.voltage("b")?, far);
        }
    }
    Ok(())
}

#[test]
fn matched_distortionless_line_keeps_tiny_transmission_and_phase() -> Result<(), Error> {
    // R/L = G/C. With both ends matched the load sees half the drive,
    // delayed by 5 ns and multiplied by exp(-sqrt(RG)).
    for loss in [0., 1e-10, 0.999_999, 1.000_001, 4., 50., 1000.] {
        let line = Rlgc {
            resistance: 50. * loss,
            conductance: loss / 50.,
            ..CABLE
        };
        let circuit = loaded(line, 50.)?;
        for hz in [0., 30e6, 50e6, 100e6, 237e6] {
            let point = circuit.ac(hz, &[("V", C::ONE)])?;
            let transfer = C::from_polar(0.5 * (-loss).exp(), -TAU * hz * 5e-9);
            let actual = point.voltage("b")?;
            assert!(
                (actual - transfer).norm() <= 2e-12 * transfer.norm(),
                "loss {loss} at {hz}: {actual} vs {transfer}"
            );
            near(point.voltage("a")?, 0.5);
            near(point.current("O")?, 0.01);
        }
    }
    Ok(())
}

#[test]
fn cascades_agree_with_the_chain_matrix_and_conserve_power() -> Result<(), Error> {
    for (resistance, conductance, inductance) in [
        (7., 0., 0.),
        (7., 0., 250e-9),
        (1., 0.003, 250e-9),
        (0., 0.002, 250e-9),
    ] {
        let line = Rlgc {
            resistance,
            conductance,
            inductance,
            length: 3.,
            ..CABLE
        };
        let half = Rlgc {
            length: 1.5,
            ..line
        };
        let single = loaded(line, 120.)?;
        let pair = Circuit::new([
            ("V", "in", "0", Voltage(1.)),
            ("Rs", "in", "a", Resistor(50.)),
            ("O1", "a", "0", DistributedLine(["x", "0"], half)),
            ("O2", "x", "0", DistributedLine(["b", "0"], half)),
            ("Rl", "b", "0", Resistor(120.)),
        ])?;
        for hz in [1., 1e6, 17e6, 130e6, 1e9] {
            let point = single.ac(hz, &[("V", C::ONE)])?;
            let cascade = pair.ac(hz, &[("V", C::ONE)])?;
            let far = point.voltage("b")?;
            let near_end = point.voltage("a")?;
            near(far, cascade.voltage("b")?);
            near(near_end, cascade.voltage("a")?);
            let [input, output] = point.line_currents("O")?;
            near(output, -far / 120.);
            let series = C::new(resistance, TAU * hz * inductance) * line.length;
            let shunt = C::new(conductance, TAU * hz * line.capacitance) * line.length;
            let theta = (series * shunt).sqrt();
            let scale = theta.sinh() / theta;
            near(near_end, theta.cosh() * far - series * scale * output);
            near(input, shunt * scale * far - theta.cosh() * output);
            assert!((near_end * input.conj() + far * output.conj()).re >= -1e-15);
        }
    }
    Ok(())
}

#[test]
fn lossless_quarter_wave_transforms_impedance_and_half_wave_stays_singular() -> Result<(), Error> {
    let point = loaded(CABLE, 100.)?.ac(50e6, &[("V", C::ONE)])?;
    near(
        point.voltage("a")? / point.current("O")?,
        50_f64.powi(2) / 100.,
    );
    let open = Circuit::new([("O", "a", "0", DistributedLine(["b", "0"], CABLE))])?;
    for hz in [0., 100e6, 200e6] {
        assert!(matches!(open.ac(hz, &[]), Err(Error::Singular(_))));
    }
    let damped = Rlgc {
        resistance: 1e-8,
        ..CABLE
    };
    let line = Circuit::new([("O", "a", "0", DistributedLine(["b", "0"], damped))])?;
    near(line.ac(100e6, &[])?.voltage("b")?, 0.);
    Ok(())
}

#[test]
fn invalid_lines_and_missing_physics_are_explicit() -> Result<(), Error> {
    for line in [
        Rlgc {
            length: 0.,
            ..CABLE
        },
        Rlgc {
            resistance: -1.,
            ..CABLE
        },
        Rlgc {
            conductance: f64::NAN,
            ..CABLE
        },
        Rlgc {
            capacitance: f64::INFINITY,
            ..CABLE
        },
        Rlgc {
            length: 1.,
            ..Rlgc::default()
        },
        Rlgc {
            length: f64::MAX,
            inductance: 2.,
            ..CABLE
        },
    ] {
        assert!(matches!(loaded(line,50.),Err(Error::InvalidValue(name)) if name=="O"));
    }
    let floating = Circuit::new([
        ("V", "a", "0", Voltage(1.)),
        ("O", "a", "0", DistributedLine(["b", "ref"], CABLE)),
    ])?;
    assert!(matches!(floating.op(), Err(Error::Singular(_))));
    let circuit = loaded(
        Rlgc {
            resistance: 1.,
            ..CABLE
        },
        50.,
    )?;
    assert!(circuit.noise("V", "b", "0")?.at(1e6)?.output_density > 0.);
    let mut biased = circuit.transient(Integration::Trapezoidal)?;
    near(biased.step(1e-9, &[])?.voltage("b")?, 50. / 101.);
    let mut cold = circuit.transient_with_ic(Integration::Gear(2), &[])?;
    near(cold.advance_waveforms(1e-9, 1e-9, &[])?.voltage("b")?, 0.);
    // The local companion alone cannot reconstruct a propagation history.
    assert!(
        matches!(circuit.resume_transient(Integration::Trapezoidal,1e-9,[]),Err(Error::InvalidValue(name)) if name.contains('O'))
    );
    assert!(circuit.transient_point(1e9, &[]).is_err());
    Ok(())
}

#[test]
fn exchanging_drive_and_pickup_preserves_transfer_impedance() -> Result<(), Error> {
    use tiara_spice::Element::Current;
    // Unequal end loads make the driving point impedances different.
    // The mutual impedances must still agree for this reciprocal network.
    for resistance in [1., 300.] {
        let line = Rlgc {
            resistance,
            conductance: 0.003,
            ..CABLE
        };
        let network = Circuit::new([
            ("I1", "0", "a", Current(0.)),
            ("I2", "0", "b", Current(0.)),
            ("R1", "a", "0", Resistor(10.)),
            ("R2", "b", "0", Resistor(100.)),
            ("O", "a", "0", DistributedLine(["b", "0"], line)),
        ])?;
        for hz in [0., 1e6, 50e6, 1e9] {
            let forward = network.ac(hz, &[("I1", C::ONE)])?;
            let reverse = network.ac(hz, &[("I2", C::ONE)])?;
            near(forward.voltage("b")?, reverse.voltage("a")?);
            assert!((forward.voltage("a")? - reverse.voltage("b")?).norm() > 1e-6);
        }
    }
    Ok(())
}
