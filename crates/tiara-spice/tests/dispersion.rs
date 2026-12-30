//! Verify a finite ramp with analytical two-port transforms.
use tiara_spice::{
    Circuit,
    Element::{DistributedLine, Resistor, Voltage},
    Error, Integration, Rlgc,
};

const TIME: f64 = 5e-9;
const Z: f64 = 50.;

fn ramp(a: f64, b: f64, rs: f64, rl: f64, steps: i32) -> Result<f64, Error> {
    let line = Rlgc {
        length: 1.,
        resistance: a * Z,
        inductance: Z * TIME,
        conductance: b / Z,
        capacitance: TIME / Z,
    };
    let circuit = Circuit::new([
        ("V", "in", "0", Voltage(0.25)),
        ("ref", "weight", "0", Voltage(3.)),
        ("Rs", "in", "a", Resistor(rs * Z)),
        ("cab", "a", "0", DistributedLine(["b", "weight"], line)),
        ("Rl", "b", "weight", Resistor(rl * Z)),
    ])?;
    let bias = circuit.op()?;
    let mut run = circuit.transient(Integration::Trapezoidal)?;
    let mut prior = [0.; 2];
    let mut response = [0.; 2];
    let mut previous_time = 0.;
    let s = 6.;
    for i in 1..=5 * steps {
        let jitter = if i % (steps / 4) == 0 {
            0.
        } else {
            0.125 * f64::from(i).sin()
        };
        let time = (f64::from(i) + jitter) / f64::from(steps);
        let source = (4. * time).min(1.);
        let point = run.step(time * TIME, &[("V", source + 0.25)])?;
        let current = [
            point.voltage("a")? - bias.voltage("a")?,
            point.voltage("b")? - bias.voltage("b")?,
        ];
        assert!((point.current("ref")?).abs() < 1e-12);
        if i <= steps {
            assert!(
                current[1].abs() < 2e-13,
                "pre-front {} {}",
                time,
                current[1]
            );
        }
        let delta = s * (time - previous_time);
        let weight = (-delta).exp_m1() / delta;
        for j in 0..2 {
            let area = (1. + weight).mul_add(prior[j], (-weight - (-delta).exp()) * current[j]);
            response[j] = (-s * previous_time).exp().mul_add(area, response[j]);
        }
        prior = current;
        previous_time = time;
    }
    let theta = ((s + a) * (s + b)).sqrt();
    let denom = (1. + rs / rl).mul_add(
        theta.cosh(),
        rs.mul_add(s + b, (s + a) / rl) * theta.sinh() / theta,
    );
    let far = -(-s * 0.25).exp_m1() / (s * 0.25) / denom;
    let near = (theta.cosh() + (s + a) / rl * theta.sinh() / theta) * far;
    Ok((near - response[0]).abs().max((far - response[1]).abs()))
}

#[test]
fn ramp_transform_approaches_the_exact_abcd_result() -> Result<(), Error> {
    for (a, b, rs, rl) in [
        (0., 1.5, 0.3, 4.),
        (1.5, 0., 0.3, 4.),
        (3., 1., 0.7, 1.2),
        (1., 3., 1.2, 0.7),
        (0.1, 0., 0.1, 10.),
    ] {
        let mut previous = f64::INFINITY;
        for steps in [8, 16, 32, 64] {
            let error = ramp(a, b, rs, rl, steps)?;
            println!("{a} {b} {steps} err {error:e} ratio {}", previous / error);
            assert!(error < previous * 0.45);
            previous = error;
        }
    }
    Ok(())
}

#[test]
fn pulse_crosses_one_flight_with_exact_attenuation_after_failed_trials() -> Result<(), Error> {
    for (a, b, rs, rl) in [
        (0., 1.5, 0.3, 4.),
        (1.5, 0., 0.3, 4.),
        (3., 1., 0.7, 1.2),
        (1., 3., 1.2, 0.7),
    ] {
        let line = Rlgc {
            resistance: a * Z,
            inductance: Z * TIME,
            conductance: b / Z,
            capacitance: TIME / Z,
            length: 1.,
        };
        let c = Circuit::new([
            ("V", "in", "0", Voltage(0.)),
            ("Rs", "in", "a", Resistor(rs * Z)),
            ("cab", "a", "0", DistributedLine(["b", "0"], line)),
            ("Rl", "b", "0", Resistor(rl * Z)),
        ])?;
        let mut run = c.transient(Integration::Trapezoidal)?;
        let wave = tiara_spice::Waveform::pulse(0., 1., 0.25 * TIME, 0., 0., 4. * TIME, 8. * TIME)?;
        let sources = [("V", &wave)];
        let front = 1.25 * TIME;
        let point = run.advance_waveforms(front, TIME * 0.17, &sources)?;
        assert!(point.voltage("b")?.abs() < 1e-14);
        let mut clean = run.clone();
        assert!(run.step(TIME.mul_add(1.1, front), &[("V", 1.)]).is_err());
        assert!(
            run.step(TIME.mul_add(0.2, front), &[("V", f64::NAN)])
                .is_err()
        );
        let right = TIME.mul_add(1e-8, front);
        let expected = 2. * rl / (1. + rl) / (1. + rs) * (-(a + b) / 2.).exp();
        let actual = run
            .advance_waveforms(right, TIME * 0.17, &sources)?
            .voltage("b")?;
        let fresh = clean
            .advance_waveforms(right, TIME * 0.17, &sources)?
            .voltage("b")?;
        assert_eq!(actual.to_bits(), fresh.to_bits());
        assert!((actual - expected).abs() < 1e-7, "{actual} vs {expected}");
    }
    Ok(())
}

#[test]
fn third_arrival_has_two_reflection_factors() -> Result<(), Error> {
    for (a, b, rs, rl) in [(0., 1.5, 0.3, 4.), (1.5, 0., 0.3, 4.), (0.6, 0.3, 1.2, 0.7)] {
        let line = Rlgc {
            resistance: a * Z,
            inductance: Z * TIME,
            conductance: b / Z,
            capacitance: TIME / Z,
            length: 1.,
        };
        let c = Circuit::new([
            ("V", "in", "0", Voltage(0.)),
            ("Rs", "in", "a", Resistor(rs * Z)),
            ("cab", "a", "0", DistributedLine(["b", "0"], line)),
            ("Rl", "b", "0", Resistor(rl * Z)),
        ])?;
        let wave = tiara_spice::Waveform::pulse(0., 1., 0.25 * TIME, 0., 0., 4. * TIME, 8. * TIME)?;
        let sources = [("V", &wave)];
        let front = 3.25 * TIME;
        let expected = 2. * rl / (1. + rl) / (1. + rs) * (-1.5 * (a + b)).exp() * (rl - 1.)
            / (rl + 1.)
            * (rs - 1.)
            / (rs + 1.);
        for adaptive in [false, true] {
            let mut run = c.transient(Integration::Trapezoidal)?;
            let left = if adaptive {
                run.advance_adaptive(
                    front,
                    TIME * 1.6,
                    &sources,
                    tiara_spice::TransientAccuracy::default(),
                )?
                .point
            } else {
                run.advance_waveforms(front, TIME * 0.17, &sources)?
            };
            let right = run.settle_lines(&[("V", 1.)])?;
            let jump = right.voltage("b")? - left.voltage("b")?;
            assert!(
                (jump - expected).abs() < 2e-14,
                "{a} {b} {adaptive} {jump} vs {expected}"
            );
        }
    }
    Ok(())
}

#[test]
fn first_front_holds_charge_or_flux_and_changes_the_conjugate_quantity() -> Result<(), Error> {
    use tiara_spice::Element::{Capacitor, Inductor};
    let line = Rlgc {
        length: 1.,
        resistance: Z,
        inductance: Z * TIME,
        conductance: 0.,
        capacitance: TIME / Z,
    };
    let wave = tiara_spice::Waveform::pulse(0.25, 1.25, 0.25 * TIME, 0., 0., 4. * TIME, 8. * TIME)?;
    let sources = [("V", &wave)];
    for load in [Capacitor(TIME / Z), Inductor(TIME * Z)] {
        let c = Circuit::new([
            ("V", "in", "0", Voltage(0.25)),
            ("Rs", "in", "a", Resistor(Z)),
            ("cab", "a", "0", DistributedLine(["b", "0"], line)),
            ("load", "b", "0", load),
        ])?;
        let mut run = c.transient(Integration::Gear(2))?;
        let front = 1.25 * TIME;
        let left = run.advance_waveforms(front, TIME * 0.17, &sources)?;
        let right = run.settle_lines(&[("V", 1.25)])?;
        let jump_v = right.voltage("b")? - left.voltage("b")?;
        let jump_i = right.current("load")? - left.current("load")?;
        let arrival = (-0.5_f64).exp();
        // Delta V + Z delta I_load = incident wave. A charged C
        // holds voltage. A magnetized L holds its current.
        assert!((Z.mul_add(jump_i, jump_v) - arrival).abs() < 2e-13);
        if matches!(load, Capacitor(_)) {
            assert!(jump_v.abs() < 1e-14);
            assert!((right.voltage("b")? - 0.25).abs() < 1e-13);
        } else {
            assert!(jump_i.abs() < 1e-14);
            assert!((right.current("load")? - 0.25 / (2. * Z)).abs() < 1e-13);
        }
    }
    Ok(())
}

#[test]
fn separate_representable_edges_are_not_merged() -> Result<(), Error> {
    let line = Rlgc {
        length: 1.,
        resistance: 1.,
        inductance: 1.,
        conductance: 0.,
        capacitance: 1.,
    };
    let c = Circuit::new([
        ("V", "in", "0", Voltage(0.)),
        ("Rs", "in", "a", Resistor(1.)),
        ("cab", "a", "0", DistributedLine(["b", "0"], line)),
        ("load", "b", "0", Resistor(1.)),
    ])?;
    let width = 4. * f64::EPSILON;
    let wave = tiara_spice::Waveform::pulse(0., 1., 0.25, 0., 0., width, 4.)?;
    let sources = [("V", &wave)];
    let mut run = c.transient(Integration::Trapezoidal)?;
    let rise = 1.25;
    let first = run.advance_waveforms(rise, 2., &sources)?;
    assert!(first.voltage("b")?.abs() < 1e-14);
    assert!(run.line_jump());
    let (next, edge) = run.line_boundary(2.)?;
    assert!(edge && next.to_bits() == (rise + width).to_bits());
    let last = run.advance_waveforms(next, 2., &sources)?;
    assert!((last.voltage("b")? - (-0.5_f64).exp() / 2.).abs() < 1e-14);
    assert!(run.line_jump());
    let off = run.settle_lines(&[("V", 0.)])?;
    assert!(off.voltage("b")?.abs() < 1e-14);
    Ok(())
}

#[test]
fn initial_excitation_crosses_ideal_and_dispersive_sections_in_both_orders() -> Result<(), Error> {
    let line = Rlgc {
        length: 1.,
        resistance: 1.,
        inductance: 1.,
        conductance: 0.,
        capacitance: 1.,
    };
    let ideal = Rlgc {
        resistance: 0.,
        length: 0.25,
        ..line
    };
    for (first, second) in [(line, ideal), (ideal, line)] {
        let c = Circuit::new([
            ("V", "in", "0", Voltage(1.)),
            ("Rs", "in", "a", Resistor(1.)),
            ("cab", "a", "0", DistributedLine(["m", "0"], first)),
            ("c2", "m", "0", DistributedLine(["b", "0"], second)),
            ("load", "b", "0", Resistor(1.)),
        ])?;
        let mut run = c.transient_with_ic(Integration::Trapezoidal, &[])?;
        let before = run.advance_waveforms(1.25, 2., &[])?;
        assert!(before.voltage("b")?.abs() < 1e-14);
        assert!(run.line_jump());
        let after = run.settle_lines(&[])?;
        assert!((after.voltage("b")? - (-0.5_f64).exp() / 2.).abs() < 1e-14);
    }
    Ok(())
}

const NORMALIZED: Rlgc = Rlgc {
    length: 1.,
    resistance: 1.,
    inductance: 1.,
    conductance: 0.,
    capacitance: 1.,
};

#[test]
fn initial_charge_launches_a_front_before_the_first_positive_step() -> Result<(), Error> {
    let c = Circuit::new([
        ("C", "a", "0", tiara_spice::Element::Capacitor(1.)),
        ("cab", "a", "0", DistributedLine(["b", "0"], NORMALIZED)),
        ("load", "b", "0", Resistor(1.)),
    ])?;
    for n in [8, 16, 32] {
        let mut run = c.transient_with_ic(Integration::Trapezoidal, &[("C", 1.)])?;
        let pre = run.advance_waveforms(1., 1. / f64::from(n), &[])?;
        assert!(pre.voltage("b")?.abs() < 1e-14);
        let post = run.settle_lines(&[])?;
        assert!((post.voltage("b")? - (-0.5_f64).exp()).abs() < 1e-14);
    }
    Ok(())
}

#[test]
fn unresolved_switch_refuses_to_change_history() -> Result<(), Error> {
    let switch = tiara_spice::Element::Switch(tiara_spice::Switch {
        control: tiara_spice::SwitchControl::Voltage("ctl", "0"),
        model: tiara_spice::SwitchModel {
            on_resistance: 1.,
            off_resistance: 1e6,
            threshold: 0.5,
            hysteresis: 0.,
        },
        initially_on: false,
    });
    let c = Circuit::new([
        ("V", "a", "0", Voltage(1.)),
        ("ctl", "ctl", "0", Voltage(0.)),
        ("cab", "a", "0", DistributedLine(["b", "0"], NORMALIZED)),
        ("load", "b", "0", switch),
    ])?;
    let mut run = c.transient(Integration::Trapezoidal)?;
    let left = run.step(0.5, &[])?;
    assert!(
        matches!(run.step(0.75,&[("ctl",1.)]),Err(Error::InvalidValue(reason)) if reason.contains("switch"))
    );
    assert!((run.time() - 0.5).abs() < f64::EPSILON);
    let retry = run.step(0.75, &[])?;
    assert!((retry.voltage("b")? - left.voltage("b")?).abs() < 1e-13);
    Ok(())
}

// Equal line parameters give the same physical cable with or without a
// splice. Sums of launch times and flight times can round in either order.
#[test]
fn cascaded_flights_one_ulp_apart_keep_the_waveform() -> Result<(), Error> {
    let line = Rlgc {
        resistance: 2.,
        inductance: Z * TIME,
        conductance: 0.,
        capacitance: TIME / Z,
        length: 1.,
    };
    let section = |to, length| DistributedLine([to, "0"], Rlgc { length, ..line });
    let source = ("V", "in", "0", Voltage(0.));
    let series = ("Rs", "in", "a", Resistor(Z));
    let load = ("Rl", "c", "0", Resistor(Z));
    let full = Circuit::new([source, series, ("long", "a", "0", section("c", 1.5)), load])?;
    let split = Circuit::new([
        source,
        series,
        ("A", "a", "0", section("b", 1.)),
        ("B", "b", "0", section("c", 0.5)),
        load,
    ])?;
    let pulse = tiara_spice::Waveform::pulse(0., 1., 0.87e-9, 0., 0., 13e-9, 30e-9)?;
    let sources = [("V", &pulse)];
    let mut reference = full.transient(Integration::Trapezoidal)?;
    let mut fixed = split.transient(Integration::Trapezoidal)?;
    let mut adaptive = fixed.clone();
    for ns in 1..=15 {
        let at = f64::from(ns) * 1e-9;
        let expected = reference
            .advance_waveforms(at, 0.2e-9, &sources)?
            .voltage("c")?;
        let a = fixed
            .advance_waveforms(at, 0.37e-9, &sources)?
            .voltage("c")?;
        let b = adaptive
            .advance_adaptive(
                at,
                0.37e-9,
                &sources,
                tiara_spice::TransientAccuracy::default(),
            )?
            .point
            .voltage("c")?;
        if ns <= 8 {
            assert!(a.abs().max(b.abs()) < 1e-14);
        }
        assert!((a - expected).abs().max((b - expected).abs()) < 1e-7);
    }
    Ok(())
}
