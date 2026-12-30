//! A transit-charge junction and two capacitors form a triangle b–x–0–b.
//! Neither capacitor is directly across the base-emitter junction.
use tiara_spice::{
    BipolarDynamics, BipolarModel, Circuit,
    Element::{Bipolar, Capacitor, Resistor, Voltage},
    Error, Integration, Point, Polarity,
};

const VT: f64 = 1.380_649e-23 * 300.15 / 1.602_176_634e-19;
const BRIDGE: f64 = 2e-13;
const SHUNT: f64 = 3e-13;
const RB: f64 = 1000.;
const RX: f64 = 2000.;
const DT: f64 = 1e-12;

fn dynamics() -> BipolarDynamics {
    BipolarDynamics {
        tf: 1e-9,
        xtf: 2.,
        vtf: 1.,
        ..Default::default()
    }
}

// Voltages, charges and currents below are normalized to NPN polarity.
fn charge(base: f64, collector: f64) -> f64 {
    1e-25 * (base / VT).exp_m1() * 2_f64.mul_add(((base - collector) / 1.44).exp(), 1.)
}

fn conduction(base: f64) -> f64 {
    1e-18_f64.mul_add((base / VT).exp_m1(), 1e-16 * ((base - 2.) / VT).exp_m1())
}

fn currents(point: &Point<'_, f64>, sign: f64, directions: [f64; 2]) -> Result<[f64; 3], Error> {
    Ok([
        sign * point.bipolar_currents("Q")?[1],
        sign * directions[0] * point.current("bridge")?,
        sign * directions[1] * point.current("shunt")?,
    ])
}

fn check_currents(actual: [f64; 3], expected: [f64; 3], tolerance: f64) {
    for (measured, target) in actual.into_iter().zip(expected) {
        assert!(
            (measured - target).abs() < tolerance,
            "{actual:?} vs {expected:?}"
        );
    }
}

fn outgoing(base: f64, x: f64) -> [f64; 3] {
    // At fixed Vce both Vbe and Vbc change with b. Differentiate the
    // complete forward transit charge, including its bias multiplier.
    let bias = 2. * ((base - 2.) / 1.44).exp();
    let slope =
        1e-25 * ((base / VT).exp() / VT).mul_add(1. + bias, (base / VT).exp_m1() * bias / 1.44);
    // Eliminate x' from the two outgoing node current balances.
    let available = (0.6 - base) / RB - conduction(base);
    let share = BRIDGE / (BRIDGE + SHUNT);
    let base_rate = share.mul_add(-x / RX, available) / share.mul_add(SHUNT, slope);
    let x_rate = BRIDGE.mul_add(base_rate, -x / RX) / (BRIDGE + SHUNT);
    [
        slope.mul_add(base_rate, conduction(base)),
        BRIDGE * (base_rate - x_rate),
        SHUNT * x_rate,
    ]
}

#[test]
fn triangle_conserves_both_node_charges_and_restarts_each_branch() -> Result<(), Error> {
    for (polarity, sign) in [(Polarity::Npn, 1.), (Polarity::Pnp, -1.)] {
        let transistor = BipolarModel {
            polarity,
            junction_shunt: 0.,
            ..Default::default()
        };
        for (p, n, direction) in [("b", "x", 1.), ("x", "b", -1.)] {
            for (hi, lo, sense) in [("x", "0", 1.), ("0", "x", -1.)] {
                let mut parts = [
                    ("bias", "in", "0", Voltage(0.6 * sign)),
                    ("feed", "in", "b", Resistor(RB)),
                    ("supply", "c", "0", Voltage(sign)),
                    ("Q", "c", "0", Bipolar("b", transistor)),
                    ("bridge", p, n, Capacitor(BRIDGE)),
                    ("shunt", hi, lo, Capacitor(SHUNT)),
                    ("load", "x", "0", Resistor(RX)),
                ];
                if direction < 0. {
                    parts.reverse();
                }
                let circuit = Circuit::new(parts)?.with_bipolar_dynamics("Q", dynamics())?;
                let mut run = circuit.transient(Integration::Gear(2))?;
                // Fill Gear history before the edge to distinguish restart from startup.
                run.step(DT, &[])?;
                let left = run.step(2. * DT, &[])?;
                let initial = sign * left.voltage("b")?;
                let drive = [("supply", 2. * sign)];
                let mut scheduled = run.clone();
                let right = run.settle_lines(&drive)?;
                let base = sign * right.voltage("b")?;
                let x = sign * right.voltage("x")?;
                let movement = f64::mul_add(sign, -left.voltage("x")?, x);
                let transfer = BRIDGE * (base - initial - movement);
                let change = charge(base, 2.) - charge(initial, 1.);
                assert!(transfer > 1e-16, "no redistribution at {base}, {x}");
                assert!((change + transfer).abs() < 1e-25, "base charge");
                assert!(SHUNT.mul_add(movement, -transfer).abs() < 1e-25, "x charge");
                let directions = [direction, sense];
                check_currents(
                    currents(&right, sign, directions)?,
                    outgoing(base, x),
                    2e-12,
                );

                let next = run.step(3. * DT, &drive)?;
                let pulse =
                    tiara_spice::Waveform::pulse(sign, 2. * sign, 2. * DT, 0., 0., 1e-9, 2e-9)?;
                let automatic =
                    scheduled.advance_waveforms(3. * DT, 2. * DT, &[("supply", &pulse)])?;
                assert_eq!(automatic, next);
                let later = sign * next.voltage("b")?;
                let shift = f64::mul_add(sign, next.voltage("x")?, -x);
                let expected = [
                    conduction(later) + (charge(later, 2.) - charge(base, 2.)) / DT,
                    BRIDGE * (later - base - shift) / DT,
                    SHUNT * shift / DT,
                ];
                check_currents(currents(&next, sign, directions)?, expected, 1e-10);
            }
        }
    }
    Ok(())
}

#[test]
fn clamped_far_end_would_draw_an_impulse_and_rejection_preserves_history() -> Result<(), Error> {
    // Fixing the other end of the bridge prevents x from following b.
    // With no impulse from the clamp, b would have to remain unchanged,
    // which contradicts conservation of base charge at the collector step.
    let circuit = Circuit::new([
        ("bias", "in", "0", Voltage(0.6)),
        ("feed", "in", "b", Resistor(RB)),
        ("supply", "c", "0", Voltage(1.)),
        ("Q", "c", "0", Bipolar("b", BipolarModel::default())),
        ("bridge", "b", "x", Capacitor(BRIDGE)),
        ("clamp", "x", "0", Voltage(0.1)),
    ])?
    .with_bipolar_dynamics("Q", dynamics())?;
    let mut run = circuit.transient(Integration::Gear(2))?;
    run.step(DT, &[("bias", 0.61)])?;
    let mut clean = run.clone();
    assert!(
        matches!(run.settle_lines(&[("supply", 2.)]), Err(Error::InvalidValue(message))
        if message.contains("impulse") && message.contains("BE charge"))
    );
    assert_eq!(run.time().to_bits(), DT.to_bits());
    assert_eq!(run.step(2. * DT, &[])?, clean.step(2. * DT, &[])?);
    Ok(())
}

#[test]
fn finite_ramp_through_an_ideal_clamp_is_not_an_impulse() -> Result<(), Error> {
    for (p, n, sign) in [("x", "0", 1.), ("0", "x", -1.)] {
        let circuit = Circuit::new([
            ("bias", "in", "0", Voltage(0.6)),
            ("feed", "in", "b", Resistor(RB)),
            ("supply", "c", "0", Voltage(1.)),
            ("Q", "c", "0", Bipolar("b", BipolarModel::default())),
            ("bridge", "b", "x", Capacitor(BRIDGE)),
            ("clamp", p, n, Voltage(sign * 0.1)),
        ])?
        .with_bipolar_dynamics("Q", dynamics())?;
        let prior = circuit.bipolar_bias(&[])?;
        let base = prior.point.voltage("b")?;
        let holds = [("Q", prior.bipolar["Q"], [true, false, false, false])];
        let stored = [("bridge", base - 0.1)];
        assert!(circuit.bipolar_charge_edge(&holds).is_err());
        for invalid in [("bridge", f64::NAN), ("feed", 0.)] {
            assert!(
                circuit
                    .bipolar_charge_edge_with_storage(&holds, &[invalid], &[])
                    .is_err()
            );
        }
        assert!(matches!(
            circuit.bipolar_charge_edge_with_storage(&holds, &[stored[0]; 2], &[]),
            Err(Error::Duplicate(_))
        ));
        assert!(
            matches!(circuit.bipolar_charge_edge_with_storage(&holds, &stored, &[("clamp", None)]),
            Err(Error::InvalidValue(message)) if message.contains("clamp"))
        );
        let trial = circuit.bipolar_charge_edge_with_storage(
            &holds,
            &stored,
            &[("clamp", Some(sign * 2e8)), ("bias", None)],
        )?;
        let ramp = tiara_spice::Waveform::pwl([(0., sign * 0.1), (1e-9, sign * 0.3)])?;
        let mut run = circuit.transient(Integration::Trapezoidal)?;
        let outgoing = run.settle_waveforms(&[("clamp", &ramp)])?;
        // The resistor and DC base current already balance. Differentiating
        // the conserved charge gives two series capacitances at the clamp.
        let step = 1e-6;
        let cb = (charge(base + step, 1.) - charge(base - step, 1.)) / (2. * step);
        let expected = -2e8 * cb * BRIDGE / (cb + BRIDGE);
        for point in [&trial.point, &outgoing] {
            assert!((point.voltage("b")? - base).abs() < 1e-12);
            assert!((point.current("bridge")? - expected).abs() < 1e-12);
            assert!(f64::mul_add(sign, -expected, point.current("clamp")?).abs() < 1e-12);
        }
    }
    Ok(())
}
