//! Independent terminal measurements and charge balance at cable fronts.
use tiara_spice::{
    BipolarDynamics, BipolarModel, BipolarSubstrate, Circuit,
    Element::{Bipolar, DistributedLine, Resistor, Voltage},
    Error, Integration, Polarity, Rlgc, Waveform,
};

const T: f64 = 5e-9;
const Z: f64 = 50.;
const CABLE: Rlgc = Rlgc {
    length: 1.,
    inductance: Z * T,
    capacitance: T / Z,
    resistance: Z,
    conductance: 0.,
};
const TYPES: [(Polarity, f64); 2] = [(Polarity::Npn, 1.), (Polarity::Pnp, -1.)];

#[test]
fn all_four_held_currents_match_the_external_resistors() -> Result<(), Error> {
    for (polarity, sign) in TYPES {
        let q = BipolarModel {
            polarity,
            collector_resistance: 20.,
            emitter_resistance: 5.,
            base_resistance: 50.,
            ..BipolarModel::default()
        };
        let c = Circuit::new([
            ("V", "in", "0", Voltage(0.25 * sign)),
            ("Rs", "in", "a", Resistor(Z)),
            ("line", "a", "0", DistributedLine(["b", "0"], CABLE)),
            ("Vcc", "vcc", "0", Voltage(5. * sign)),
            ("Rc", "vcc", "c", Resistor(1000.)),
            ("Re", "e", "0", Resistor(100.)),
            ("Rsub", "s", "0", Resistor(1e4)),
            ("Q", "c", "e", Bipolar("b", q)),
        ])?
        .with_bipolar_dynamics(
            "Q",
            BipolarDynamics {
                cje: 1e-12,
                cjc: 5e-13,
                xcjc: 0.6,
                tf: 1e-9,
                ..BipolarDynamics::default()
            },
        )?
        .with_bipolar_substrate(
            "Q",
            "s",
            BipolarSubstrate {
                cjs: 3e-13,
                mjs: 0.5,
                ..BipolarSubstrate::default()
            },
        )?;
        let wave = Waveform::pulse(0.25 * sign, 1.25 * sign, 0., 0., 0., 4. * T, 8. * T)?;
        let mut run = c.transient(Integration::Gear(2))?;
        let left = run.advance_waveforms(T, T / 8., &[("V", &wave)])?;
        assert!(run.line_jump());
        let right = run.settle_lines(&[("V", 1.25 * sign)])?;
        // BE, BC, external BC and substrate-C all hold. The internal
        // nodes and both base nodes therefore move together. The three
        // resistive paths to fixed potentials set the front impedance.
        let conductance = 1. / 1020. + 1. / 105. + 1. / 1e4;
        let delta = sign * (-0.5_f64).exp() / Z.mul_add(conductance, 1.);
        assert!((right.voltage("b")? - left.voltage("b")? - delta).abs() < 1e-11);
        for p in [&left, &right] {
            let collector = p.current("Rc")?;
            let emitter = -p.current("Re")?;
            let substrate = -p.current("Rsub")?;
            let base = -(collector + emitter + substrate);
            for (device, external) in p
                .bipolar_terminal_currents("Q")?
                .into_iter()
                .zip([collector, base, emitter, substrate])
            {
                assert!(
                    (device - external).abs() < 1e-12,
                    "{polarity:?} {device} vs {external}"
                );
            }
            assert!((p.current("Q")? - collector).abs() < 1e-12);
        }
        let jumps = [
            -delta / 1020.,
            delta * conductance,
            -delta / 105.,
            -delta / 1e4,
        ];
        for ((start, end), change) in left
            .bipolar_terminal_currents("Q")?
            .into_iter()
            .zip(right.bipolar_terminal_currents("Q")?)
            .zip(jumps)
        {
            assert!((end - start - change).abs() < 1e-12);
        }
    }
    Ok(())
}

#[test]
fn collector_step_holds_forward_charge_when_transit_time_depends_on_bias() -> Result<(), Error> {
    let thermal = 1.380_649e-23 * 300.15 / 1.602_176_634e-19;
    for (polarity, sign) in TYPES {
        let c = Circuit::new([
            ("V", "a", "0", Voltage(0.6 * sign)),
            ("line", "a", "0", DistributedLine(["b", "0"], CABLE)),
            ("Vc", "c", "0", Voltage(sign)),
            (
                "Q",
                "c",
                "0",
                Bipolar(
                    "b",
                    BipolarModel {
                        polarity,
                        ..BipolarModel::default()
                    },
                ),
            ),
        ])?
        .with_bipolar_dynamics(
            "Q",
            BipolarDynamics {
                tf: 1e-9,
                xtf: 2.,
                vtf: 1.,
                ..BipolarDynamics::default()
            },
        )?;
        let mut run = c.transient(Integration::Trapezoidal)?;
        let old = sign * c.op()?.voltage("b")?;
        let right = run.settle_lines(&[("Vc", 2. * sign)])?;
        let new = sign * right.voltage("b")?;
        // With no Early effect or high-current roll-off the stored charge,
        // divided by TF * IS, is expm1(Vbe/Vt) * (1 + XTF exp(Vbc/1.44)).
        let charge = |v: f64, collector: f64| {
            (v / thermal).exp_m1() * 2_f64.mul_add(((v - collector) / 1.44).exp(), 1.)
        };
        assert!(new > old + 0.005);
        assert!((charge(new, 2.) / charge(old, 1.) - 1.).abs() < 1e-10);
        let base_step = right.bipolar_currents("Q")?[1] - c.op()?.bipolar_currents("Q")?[1];
        assert!(Z.mul_add(base_step, sign * (new - old)).abs() < 1e-12);
    }
    Ok(())
}

#[test]
fn a_zero_time_front_does_not_consume_the_transport_delay() -> Result<(), Error> {
    for (polarity, sign) in TYPES {
        let c = Circuit::new([
            ("V", "in", "0", Voltage(0.)),
            ("Rb", "in", "b", Resistor(100.)),
            ("line", "b", "0", DistributedLine(["far", "0"], CABLE)),
            ("R", "far", "0", Resistor(Z)),
            ("Vc", "c", "0", Voltage(2. * sign)),
            (
                "Q",
                "c",
                "0",
                Bipolar(
                    "b",
                    BipolarModel {
                        polarity,
                        junction_shunt: 0.,
                        ..BipolarModel::default()
                    },
                ),
            ),
        ])?
        .with_bipolar_dynamics(
            "Q",
            BipolarDynamics {
                tf: 1e-9,
                ptf: 1_f64.to_degrees(),
                ..BipolarDynamics::default()
            },
        )?;
        let mut run = c.transient(Integration::Trapezoidal)?;
        let drives = [("V", 2. * sign)];
        run.launch_lines(&drives)?;
        let left = run.step(1e-9, &drives)?;
        let v = sign * left.voltage("b")?;
        let forward = 1e-16 * (v * 1.602_176_634e-19 / (1.380_649e-23 * 300.15)).exp_m1();
        assert!(forward > 1e-7);
        // The instantaneous collector current would be nearly forward.
        // On this first interval the transport state is still catching up.
        let delayed = sign * left.current("Q")?;
        assert!(delayed > 0. && delayed < 0.7 * forward);
        let right = run.settle_lines(&[("V", -sign)])?;
        assert!(sign.mul_add(right.current("Q")?, -delayed).abs() < 1e-13);
        assert!(sign.mul_add(right.voltage("b")?, -v).abs() < 1e-13);
        assert!((right.current("Q")? + right.current("Vc")?).abs() < 1e-13);
    }
    Ok(())
}

#[test]
fn incompatible_hold_does_not_commit_a_launch() -> Result<(), Error> {
    let c = Circuit::new([
        ("V", "b", "0", Voltage(0.)),
        ("line", "b", "0", DistributedLine(["far", "0"], CABLE)),
        ("R", "far", "0", Resistor(Z)),
        ("Vc", "c", "0", Voltage(1.)),
        ("Q", "c", "0", Bipolar("b", BipolarModel::default())),
    ])?
    .with_bipolar_dynamics(
        "Q",
        BipolarDynamics {
            cje: 1e-12,
            ..BipolarDynamics::default()
        },
    )?;
    let mut run = c.transient(Integration::Trapezoidal)?;
    let mut clean = run.clone();
    // The voltage source fixes BE outright. Charging CJE instantly
    // requires an impulse even though the reduced matrix is nonsingular.
    let result = run.launch_lines(&[("V", 0.5)]);
    assert!(
        matches!(&result, Err(Error::InvalidValue(message))
        if message.starts_with("Q:") && message.contains("BE charge") && message.contains("impulse")),
        "{result:?}"
    );
    assert_eq!(clean.time().to_bits(), run.time().to_bits());
    for at in [0.5 * T, T, 1.5 * T] {
        let a = run.step(at, &[])?;
        let b = clean.step(at, &[])?;
        assert_eq!(a.voltage("far")?.to_bits(), b.voltage("far")?.to_bits());
        assert_eq!(a.current("Q")?.to_bits(), b.current("Q")?.to_bits());
        assert!(!run.line_jump());
    }
    Ok(())
}

#[test]
fn split_bc_with_no_base_resistance_has_one_independent_constraint() -> Result<(), Error> {
    for fraction in [0., 0.3, 1.] {
        let c = Circuit::new([
            ("V", "a", "0", Voltage(0.)),
            ("line", "a", "0", DistributedLine(["b", "0"], CABLE)),
            ("Vc", "c", "0", Voltage(1.)),
            ("Q", "c", "0", Bipolar("b", BipolarModel::default())),
        ])?
        .with_bipolar_dynamics(
            "Q",
            BipolarDynamics {
                cjc: 2e-12,
                xcjc: fraction,
                ..BipolarDynamics::default()
            },
        )?;
        let mut run = c.transient(Integration::Trapezoidal)?;
        let before = c.op()?;
        let after = run.settle_lines(&[("Vc", 0.9)])?;
        // A held BC voltage makes both terminals move together.
        assert!((after.voltage("b")? - before.voltage("b")? + 0.1).abs() < 1e-12);
        let base_step = after.bipolar_currents("Q")?[1] - before.bipolar_currents("Q")?[1];
        assert!((base_step - 0.1 / Z).abs() < 1e-12);
        assert!((after.current("Q")? + after.current("Vc")?).abs() < 1e-12);
    }
    Ok(())
}

#[test]
fn caller_managed_charge_and_voltage_constraints_are_distinct() -> Result<(), Error> {
    let c = Circuit::new([
        ("V", "in", "0", Voltage(0.6)),
        ("Rb", "in", "b", Resistor(1000.)),
        ("Vc", "c", "0", Voltage(2.)),
        (
            "Q",
            "c",
            "0",
            Bipolar(
                "b",
                BipolarModel {
                    forward_early: Some(5.),
                    ..BipolarModel::default()
                },
            ),
        ),
    ])?
    .with_bipolar_dynamics(
        "Q",
        BipolarDynamics {
            tf: 1e-9,
            ..BipolarDynamics::default()
        },
    )?;
    let old = c.bipolar_initial("Q", 0.6, 1.)?;
    let holds = [("Q", old, [true, false, false, false])];
    let fixed = c.bipolar_bias(&holds)?;
    let held = c.bipolar_charge_edge(&holds)?;
    let v = held.point.voltage("b")?;
    assert!((fixed.point.voltage("b")? - 0.6).abs() < 1e-12);
    assert!(v < 0.599);
    let initial = old.storage().0[0];
    assert!((held.bipolar["Q"].storage().0[0] / initial - 1.).abs() < 1e-10);
    for trial in [&held, &fixed] {
        assert!((trial.point.bipolar_currents("Q")?[1] - trial.point.current("Rb")?).abs() < 1e-12);
    }
    Ok(())
}
