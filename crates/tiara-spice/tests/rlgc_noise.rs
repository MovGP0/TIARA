//! Thermal noise of passive distributed lines (TIARA-klgf.31.7.10).
//!
//! Expected values use two independent forms of the fluctuation-dissipation
//! theorem at one temperature T. The open-circuit noise across a
//! node pair of a passive reciprocal network has one-sided density
//! 4kT Re(Z) of its driving-point impedance. A passive reciprocal
//! multiport has short-circuit port noise currents with one-sided
//! correlation 4kT Re(Y). The line admittance follows from the chain
//! matrix `A = D = cosh θ`, `B = z sinh θ / θ` with total series z and
//! shunt y. Both functions of θ are even, so the root branch is irrelevant.
use std::f64::consts::TAU;
use tiara_spice::{
    Circuit, Complex64 as C,
    Element::{Current, DistributedLine, Resistor, Vcvs, Voltage},
    Error, NoisePoint, Rlgc,
};

const BOLTZMANN: f64 = 1.380_649e-23;
const NOMINAL: f64 = 300.15;
const FOUR_KT: f64 = 4. * BOLTZMANN * NOMINAL;

// Lossless parameters give 50 ohms and 5 ns per metre.
const CABLE: Rlgc = Rlgc {
    resistance: 0.,
    inductance: 250e-9,
    conductance: 0.,
    capacitance: 100e-12,
    length: 1.,
};

type M2 = [[C; 2]; 2];

fn close(got: f64, want: f64, tolerance: f64, what: &str) {
    assert!(
        (got - want).abs() <= tolerance * want.abs(),
        "{what}: {got:e} expected {want:e}"
    );
}

fn near_c(got: C, want: C, what: &str) {
    assert!(
        (got - want).norm() <= 1e-9 * want.norm(),
        "{what}: {got} expected {want}"
    );
}

// Sum of the powers a set of devices contributes.
fn power_of(point: &NoisePoint<'_>, names: &[&str]) -> f64 {
    point
        .contributions
        .iter()
        .filter(|term| names.contains(&term.name))
        .map(|term| {
            assert_eq!(term.kind, tiara_spice::NoiseKind::Thermal);
            assert!(term.density.is_finite() && term.density >= 0.);
            term.density.powi(2)
        })
        .sum()
}

fn sinhc(theta: C) -> C {
    if theta.norm() < 1e-3 {
        let square = theta * theta;
        C::ONE + square / 6. * (C::ONE + square / 20. * (C::ONE + square / 42.))
    } else {
        theta.sinh() / theta
    }
}

// Nodal admittance of a symmetric line whose two returns are grounded.
// Requires nonzero total series impedance.
fn line_admittance(line: Rlgc, hz: f64) -> M2 {
    let omega = TAU * hz;
    let z = C::new(line.resistance, omega * line.inductance) * line.length;
    let y = C::new(line.conductance, omega * line.capacitance) * line.length;
    let theta = (z * y).sqrt();
    let b = z * sinhc(theta);
    let diagonal = theta.cosh() / b;
    let transfer = -(C::ONE / b);
    [[diagonal, transfer], [transfer, diagonal]]
}

fn add_diagonal(mut m: M2, d: [f64; 2]) -> M2 {
    m[0][0] += d[0];
    m[1][1] += d[1];
    m
}

fn invert(m: M2) -> M2 {
    let det = m[0][0] * m[1][1] - m[0][1] * m[1][0];
    [
        [m[1][1] / det, -m[0][1] / det],
        [-m[1][0] / det, m[0][0] / det],
    ]
}

// One-sided density of sum(t_k i_k) for port currents correlated as 4kT Re(Y).
fn twiss(t: [C; 2], y: M2, four_kt: f64) -> f64 {
    let form: C = t
        .iter()
        .zip(y)
        .map(|(left, row)| {
            t.iter()
                .zip(row)
                .map(|(right, entry)| *left * entry.re * right.conj())
                .sum::<C>()
        })
        .sum();
    four_kt * form.re
}

struct Expected {
    total: f64,
    line: f64,
    source: f64,
    load: f64,
    gain: C,
}

// Source resistor, line and load resistor with output across the load.
fn expect_loaded(line: Rlgc, source: f64, load: f64, hz: f64, four_kt: f64) -> Expected {
    let y = line_admittance(line, hz);
    let z = invert(add_diagonal(y, [source.recip(), load.recip()]));
    Expected {
        total: four_kt * z[1][1].re,
        line: twiss([z[1][0], z[1][1]], y, four_kt),
        source: four_kt / source * z[1][0].norm_sqr(),
        load: four_kt / load * z[1][1].norm_sqr(),
        gain: z[1][0] / source,
    }
}

fn loaded(line: Rlgc, source: f64, load: f64) -> Result<Circuit<'static>, Error> {
    Circuit::new([
        ("V", "in", "0", Voltage(0.)),
        ("Rs", "in", "a", Resistor(source)),
        ("O", "a", "0", DistributedLine(["b", "0"], line)),
        ("Rl", "b", "0", Resistor(load)),
    ])
}

#[test]
fn lossy_line_noise_obeys_nyquist_at_the_output_and_twiss_at_its_ports() -> Result<(), Error> {
    for (resistance, conductance, inductance, capacitance, length) in [
        (7., 0.003, 250e-9, 100e-12, 3.),
        (1., 0., 250e-9, 100e-12, 2.),
        (0., 0.002, 250e-9, 100e-12, 2.),
        (20., 0.01, 0., 0., 1.5),
        (3., 0.001, 1e-6, 0., 2.),
    ] {
        let line = Rlgc {
            resistance,
            inductance,
            conductance,
            capacitance,
            length,
        };
        let circuit = loaded(line, 50., 120.)?;
        let analysis = circuit.noise("V", "b", "0")?;
        for hz in [1e6, 3e6, 17e6, 130e6, 935e6] {
            let e = expect_loaded(line, 50., 120., hz, FOUR_KT);
            // The two theorems must agree before the solver is consulted.
            close(e.line + e.source + e.load, e.total, 1e-9, "theorem");
            let point = analysis.at(hz)?;
            near_c(point.gain, e.gain, "gain");
            close(point.output_density.powi(2), e.total, 1e-9, "total");
            close(power_of(&point, &["O"]), e.line, 1e-9, "line");
            close(power_of(&point, &["Rs"]), e.source, 1e-9, "Rs");
            close(power_of(&point, &["Rl"]), e.load, 1e-9, "Rl");
        }
    }
    Ok(())
}

#[test]
fn series_only_line_has_the_noise_of_its_total_resistance() -> Result<(), Error> {
    // Without shunt terms the line is exactly z = (R + jωL) l.
    for inductance in [0., 1e-6] {
        let line = Rlgc {
            resistance: 4.,
            inductance,
            length: 2.5,
            ..Rlgc::default()
        };
        let circuit = Circuit::new([
            ("I", "0", "a", Current(0.)),
            ("O", "a", "0", DistributedLine(["b", "0"], line)),
            ("Rl", "b", "0", Resistor(100.)),
        ])?;
        for hz in [1., 1e3, 1e6, 1e9] {
            let point = circuit.noise("I", "a", "0")?.at(hz)?;
            near_c(point.gain, C::new(110., TAU * hz * inductance * 2.5), "z");
            close(point.output_density.powi(2), FOUR_KT * 110., 1e-10, "total");
            close(power_of(&point, &["O"]), FOUR_KT * 10., 1e-10, "line");
            close(power_of(&point, &["Rl"]), FOUR_KT * 100., 1e-10, "load");
            // With the near end open, only the line drops a noise voltage.
            let across = circuit.noise("I", "a", "b")?.at(hz)?;
            close(
                across.output_density.powi(2),
                FOUR_KT * 10.,
                1e-10,
                "across",
            );
        }
    }
    Ok(())
}

#[test]
fn shunt_only_line_has_the_noise_of_its_total_conductance() -> Result<(), Error> {
    // Without series terms both ends are one node shunted by (G + jωC) l.
    for capacitance in [0., 2e-9] {
        let line = Rlgc {
            conductance: 0.004,
            capacitance,
            length: 2.5,
            ..Rlgc::default()
        };
        let circuit = Circuit::new([
            ("I", "0", "a", Current(0.)),
            ("O", "a", "0", DistributedLine(["b", "0"], line)),
            ("Rl", "b", "0", Resistor(250.)),
        ])?;
        for hz in [1., 1e4, 1e7] {
            let z = C::ONE / C::new(0.014, TAU * hz * capacitance * 2.5);
            let total = FOUR_KT * z.re;
            let point = circuit.noise("I", "b", "0")?.at(hz)?;
            near_c(point.gain, z, "z");
            close(point.output_density.powi(2), total, 1e-10, "total");
            close(
                power_of(&point, &["O"]),
                FOUR_KT * 0.01 * z.norm_sqr(),
                1e-10,
                "line",
            );
            close(
                power_of(&point, &["Rl"]),
                FOUR_KT / 250. * z.norm_sqr(),
                1e-10,
                "load",
            );
            let across = circuit.noise("I", "a", "b")?.at(hz)?;
            assert!(across.gain.norm() <= 1e-9 * z.norm());
            assert!(across.output_density <= 1e-9 * total.sqrt());
        }
    }
    Ok(())
}

#[test]
fn differential_and_common_port_noise_reveal_the_line_correlation() -> Result<(), Error> {
    // v_a - v_b has 4kT Re(Z11 + Z22 - 2 Z12); v_a + v_b has the plus sign.
    // Uncorrelated port sources would make the two modes agree.
    let line = Rlgc {
        resistance: 5.,
        conductance: 0.002,
        length: 2.,
        ..CABLE
    };
    let loads = [30., 200.];
    let circuit = Circuit::new([
        ("Ia", "0", "a", Current(0.)),
        ("Ib", "0", "b", Current(0.)),
        ("Ra", "a", "0", Resistor(loads[0])),
        ("Rb", "b", "0", Resistor(loads[1])),
        ("O", "a", "0", DistributedLine(["b", "0"], line)),
        ("Ea", "sum", "mid", Vcvs("a", "0", 1.)),
        ("Eb", "mid", "0", Vcvs("b", "0", 1.)),
    ])?;
    for hz in [1., 1e5, 3e6, 4e7, 2e8] {
        let y = line_admittance(line, hz);
        let z = invert(add_diagonal(y, loads.map(f64::recip)));
        if hz < 10. {
            // Near DC the transfer resistance is a large part of each
            // driving-point resistance, so the modes must differ clearly.
            assert!(z[0][1].re > 0.2 * z[0][0].re.min(z[1][1].re));
        }
        for (sign, positive, negative) in [(-1., "a", "b"), (1., "sum", "0")] {
            let t = [z[0][0] + z[1][0] * sign, z[0][1] + z[1][1] * sign];
            let total = FOUR_KT * (z[0][0] + z[1][1] + z[0][1] * (2. * sign)).re;
            let line_share = twiss(t, y, FOUR_KT);
            let load_shares = [0, 1].map(|k| FOUR_KT / loads[k] * t[k].norm_sqr());
            close(
                line_share + load_shares[0] + load_shares[1],
                total,
                1e-9,
                "theorem",
            );
            for (input, k) in [("Ia", 0), ("Ib", 1)] {
                let point = circuit.noise(input, positive, negative)?.at(hz)?;
                near_c(point.gain, t[k], input);
                close(point.output_density.powi(2), total, 1e-9, positive);
                close(power_of(&point, &["O"]), line_share, 1e-9, "line");
                close(power_of(&point, &["Ra"]), load_shares[0], 1e-9, "Ra");
                close(power_of(&point, &["Rb"]), load_shares[1], 1e-9, "Rb");
            }
        }
    }
    Ok(())
}

#[test]
fn line_noise_stays_between_its_port_terminals() -> Result<(), Error> {
    // The far side floats on Rg. Port currents close inside each port, so
    // no line or load noise flows in Rg, and Rg adds only to v_b - v_0.
    let line = Rlgc {
        resistance: 2.,
        conductance: 0.004,
        length: 2.,
        ..CABLE
    };
    let ground = 1e3;
    let floating = Circuit::new([
        ("V", "in", "0", Voltage(0.)),
        ("Rs", "in", "a", Resistor(50.)),
        ("O", "a", "0", DistributedLine(["b", "ref"], line)),
        ("Rl", "b", "ref", Resistor(120.)),
        ("Rg", "ref", "0", Resistor(ground)),
    ])?;
    for hz in [1e3, 2e7, 3e8] {
        let e = expect_loaded(line, 50., 120., hz, FOUR_KT);
        let across = floating.noise("V", "b", "ref")?.at(hz)?;
        near_c(across.gain, e.gain, "differential gain");
        close(across.output_density.powi(2), e.total, 1e-9, "across");
        close(power_of(&across, &["O"]), e.line, 1e-9, "line");
        assert!(power_of(&across, &["Rg"]) <= 1e-18 * e.total);
        let to_ground = floating.noise("V", "b", "0")?.at(hz)?;
        near_c(to_ground.gain, e.gain, "grounded gain");
        close(
            to_ground.output_density.powi(2),
            FOUR_KT.mul_add(ground, e.total),
            1e-9,
            "to ground",
        );
        close(power_of(&to_ground, &["Rg"]), FOUR_KT * ground, 1e-9, "Rg");
        close(power_of(&to_ground, &["O"]), e.line, 1e-9, "line");
    }
    Ok(())
}

#[test]
fn cascaded_sections_add_to_the_whole_line_noise() -> Result<(), Error> {
    for (resistance, conductance, inductance) in [
        (7., 0., 250e-9),
        (1., 0.003, 250e-9),
        (0., 0.002, 250e-9),
        (4., 0.001, 0.),
    ] {
        let line = Rlgc {
            resistance,
            conductance,
            inductance,
            length: 3.,
            ..CABLE
        };
        let single = loaded(line, 50., 120.)?;
        for lengths in [[1.5, 1.5], [1., 2.]] {
            let [first, second] = lengths.map(|length| Rlgc { length, ..line });
            let pair = Circuit::new([
                ("V", "in", "0", Voltage(0.)),
                ("Rs", "in", "a", Resistor(50.)),
                ("O1", "a", "0", DistributedLine(["x", "0"], first)),
                ("O2", "x", "0", DistributedLine(["b", "0"], second)),
                ("Rl", "b", "0", Resistor(120.)),
            ])?;
            for hz in [1e6, 3e6, 17e6, 130e6, 935e6] {
                let whole = expect_loaded(line, 50., 120., hz, FOUR_KT);
                let one = single.noise("V", "b", "0")?.at(hz)?;
                let two = pair.noise("V", "b", "0")?.at(hz)?;
                close(one.output_density.powi(2), whole.total, 1e-9, "single");
                close(two.output_density.powi(2), whole.total, 1e-9, "pair");
                close(power_of(&one, &["O"]), whole.line, 1e-9, "O");
                close(power_of(&two, &["O1", "O2"]), whole.line, 1e-9, "cascade");
                near_c(two.gain, one.gain, "cascade gain");
            }
        }
    }
    Ok(())
}

#[test]
fn line_noise_follows_the_ambient_temperature() -> Result<(), Error> {
    let line = Rlgc {
        resistance: 3.,
        conductance: 0.002,
        length: 2.,
        ..CABLE
    };
    let circuit = loaded(line, 50., 75.)?;
    for kelvin in [4.2, 77., 400.] {
        let mut analysis = circuit.noise("V", "b", "0")?;
        analysis.set_ambient_temperature(kelvin)?;
        for hz in [1e4, 6e7] {
            let e = expect_loaded(line, 50., 75., hz, 4. * BOLTZMANN * kelvin);
            let point = analysis.at(hz)?;
            close(point.output_density.powi(2), e.total, 1e-9, "total");
            close(power_of(&point, &["O"]), e.line, 1e-9, "line");
        }
    }
    // A hot source resistor leaves the line at the ambient temperature.
    let mut hot = circuit.noise("V", "b", "0")?;
    hot.set_resistor_temperature("Rs", 600.)?;
    let e = expect_loaded(line, 50., 75., 6e7, FOUR_KT);
    let point = hot.at(6e7)?;
    let source = e.source * 600. / NOMINAL;
    close(power_of(&point, &["Rs"]), source, 1e-9, "hot source");
    close(power_of(&point, &["O"]), e.line, 1e-9, "line");
    close(
        point.output_density.powi(2),
        e.source.mul_add(600. / NOMINAL, e.line + e.load),
        1e-9,
        "non-equilibrium total",
    );
    Ok(())
}

// With one end open the current that charges a short RC line falls linearly
// to zero. Its squared profile integrates to 1/3. With the far end shorted
// on an LG line the voltage instead falls linearly to zero. In either case
// the effect on the reactive impedance is far below one ulp.
#[test]
fn tiny_loss_in_an_almost_reactive_line_has_a_finite_thermal_spectrum() -> Result<(), Error> {
    let hz = 1e6;
    let series = Rlgc {
        length: 1.,
        resistance: 1e-20,
        capacitance: 1e-9,
        ..Default::default()
    };
    let shunt = Rlgc {
        length: 1.,
        conductance: 1e-24,
        inductance: 1e-5,
        ..Default::default()
    };
    let reactance = std::f64::consts::TAU * hz * shunt.inductance;
    for (model, short, loss) in [
        (series, false, series.resistance / 3.),
        (shunt, true, reactance.powi(2) * shunt.conductance / 3.),
    ] {
        let mut parts = vec![
            ("I", "0", "in", Current(0.)),
            ("O", "in", "0", DistributedLine(["out", "0"], model)),
        ];
        if short {
            parts.push(("short", "out", "0", Voltage(0.)));
        }
        let circuit = Circuit::new(parts)?;
        let p = circuit.noise("I", "in", "0")?.at(hz)?;
        let density = (FOUR_KT * loss).sqrt();
        assert!(
            (p.output_density / density - 1.).abs() < 1e-11,
            "{p:?} vs {density:e}"
        );
    }
    Ok(())
}

// Open-circuit voltages of a symmetric two-port have cross spectrum
// 4 k T Re(Z12). A noiseless amplifier drives the probe's negative
// terminal. Its zero output resistance must not suppress the input noise.
#[test]
fn active_readout_weights_the_mutual_noise_of_an_rc_line() -> Result<(), Error> {
    let cable = Rlgc {
        length: 1.,
        resistance: 100.,
        capacitance: 0.08,
        ..Default::default()
    };
    // At 1 rad/s the line has gamma*l=2+2j and Zc=25-25j ohms.
    let theta = C::new(2., 2.);
    let z12 = C::new(25., -25.) / theta.sinh();
    let z11 = z12 * theta.cosh();
    for gain in [-2_f64, 2.] {
        let c = Circuit::new([
            ("I", "0", "a", Current(0.)),
            ("O", "a", "0", DistributedLine(["b", "0"], cable)),
            ("E", "sense", "0", Vcvs("b", "0", gain)),
        ])?;
        let p = c
            .noise("I", "a", "sense")?
            .at(std::f64::consts::TAU.recip())?;
        let resistance = (-2. * gain).mul_add(z12.re, 5. * z11.re);
        let expected = (FOUR_KT * resistance).sqrt();
        assert!((p.output_density / expected - 1.).abs() < 1e-12);
        assert!((p.gain - (z11 - gain * z12)).norm() < 1e-12);
    }
    Ok(())
}
