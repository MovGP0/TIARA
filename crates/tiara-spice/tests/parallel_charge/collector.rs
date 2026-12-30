//! Right-limit currents from differentiated collector KCL, independently
//! of the solver's matrix and its branch ordering.
use super::{
    Bipolar, BipolarDynamics, BipolarModel, Capacitor, Circuit, DistributedLine, Error,
    Integration, Polarity, Rlgc, VT, Voltage, q,
};
use tiara_spice::{
    DiodeModel,
    Element::{Current, Diode, Inductor, Resistor},
    MatrixExecution, Waveform,
};

const C: f64 = 1e-13;
const R: f64 = 15_000.;
const CABLE: Rlgc = Rlgc {
    length: 1.,
    inductance: 250e-9,
    capacitance: 100e-12,
    resistance: 50.,
    conductance: 0.,
};

fn dynamics() -> BipolarDynamics {
    BipolarDynamics {
        tf: 1e-9,
        xtf: 2.,
        vtf: 1.,
        ..Default::default()
    }
}

#[test]
fn loaded_collectors_split_outgoing_charge_current() -> Result<(), Error> {
    for (polarity, sign, p, n) in [
        (Polarity::Npn, 1., "0", "c"),
        (Polarity::Pnp, -1., "c", "0"),
    ] {
        for series_diode in [false, true] {
            let lead = if series_diode { 0. } else { 1500. };
            let model = BipolarModel {
                polarity,
                junction_shunt: 0.,
                collector_resistance: lead,
                ..Default::default()
            };
            let diode = DiodeModel {
                resistance: 8000.,
                capacitance: 1e-13,
                ..Default::default()
            };
            let mut parts = vec![
                ("V", "in", "0", Voltage(0.6 * sign)),
                ("line", "in", "0", DistributedLine(["b", "0"], CABLE)),
                ("supply", "rail", "0", Voltage(1.1 * sign)),
                ("R", "rail", "c", Resistor(R)),
                ("Q", "c", "0", Bipolar("b", model)),
                ("C", "0", "b", Capacitor(C)),
            ];
            if series_diode {
                parts.push(("D", p, n, Diode(diode)));
                parts.reverse();
            }
            let circuit = Circuit::new(parts)?.with_bipolar_dynamics("Q", dynamics())?;
            let initial = circuit.op()?;
            let left = sign * initial.voltage("b")?;
            let old =
                sign * lead.mul_add(-initial.bipolar_currents("Q")?[0], initial.voltage("c")?);
            for slope in [0., 2e9] {
                let mut run = circuit.transient(Integration::Trapezoidal)?;
                let supply = Waveform::pwl([
                    (0., 1.85 * sign),
                    (1e-9, f64::mul_add(slope, 1e-9, 1.85) * sign),
                ])?;
                let right = run.settle_waveforms(&[("supply", &supply)])?;
                let b = sign * right.voltage("b")?;
                let [ic, ib, ..] = right.bipolar_currents("Q")?;
                let c = sign * lead.mul_add(-ic, right.voltage("c")?);
                let charge = |v, w| C.mul_add(v, q(v, w, 2.));
                assert!((charge(left, old) - charge(b, c)).abs() < 1e-25);

                // Differentiate (c - supply)/R + Ic - Id = 0. A separate
                // reverse diode holds its own junction voltage through Rs.
                let (g, forcing) = if series_diode {
                    let id = right.current("D")?;
                    let v = diode.resistance.mul_add(-id, -c);
                    let junction = diode.junction(v)?;
                    let rate = (id - junction.current) / junction.capacitance;
                    let prior = diode.resistance.mul_add(-initial.current("D")?, -old);
                    assert!((v - prior).abs() < 1e-12);
                    (diode.resistance.recip(), rate / diode.resistance)
                } else {
                    (0., 0.)
                };
                let gm = 1e-16 * (b / VT).exp() / VT;
                let reverse = 2e-16 * ((b - c) / VT).exp() / VT;
                let conductance = (R + lead).recip();
                let denominator = conductance + g + reverse;
                let free = conductance.mul_add(slope, -forcing) / denominator;
                let gain = (reverse - gm) / denominator;
                // c' = free + gain * b'. Use independent partials of Q
                // at constant Vce and constant Vbe, respectively.
                let h = 1e-6;
                let qb = (q(b + h, c, 2.) - q(b - h, c, 2.)) / (2. * h);
                let qc = (q(b, c + h, 2.) - q(b, c - h, 2.)) / (2. * h);
                let dc = 1e-18_f64.mul_add((b / VT).exp_m1(), 1e-16 * ((b - c) / VT).exp_m1());
                let total = -sign * right.line_currents("line")?[1];
                let rate = qc.mul_add(-free, total - dc) / qc.mul_add(gain, C + qb);
                let capacitor = -sign * right.current("C")?;
                assert!(
                    C.mul_add(-rate, capacitor).abs() < 2e-12,
                    "{capacitor} vs {}",
                    C * rate
                );
                assert!((sign.mul_add(ib, capacitor) - total).abs() < 1e-12);
            }
        }
    }
    Ok(())
}

#[test]
fn missing_incident_slope_names_the_line_and_keeps_the_accepted_state() -> Result<(), Error> {
    let circuit = Circuit::new([
        ("V", "in", "0", Voltage(1.1)),
        ("feed", "in", "0", DistributedLine(["c", "0"], CABLE)),
        ("supply", "rail", "0", Voltage(0.6)),
        ("R", "rail", "b", Resistor(1000.)),
        ("Q", "c", "0", Bipolar("b", BipolarModel::default())),
        ("C", "b", "0", Capacitor(C)),
    ])?
    .with_bipolar_dynamics("Q", dynamics())?;
    let mut run = circuit.transient(Integration::Trapezoidal)?;
    let mut clean = run.clone();
    assert!(matches!(run.settle_lines(&[("supply", 0.7)]),
        Err(Error::InvalidValue(detail)) if detail.contains("Q: ambiguous collector slope") && detail.contains("feed")));
    assert_eq!(run.time().to_bits(), 0_f64.to_bits());
    let a = run.step(1e-12, &[])?;
    let b = clean.step(1e-12, &[])?;
    assert_eq!(
        a.bipolar_currents("Q")?.map(f64::to_bits),
        b.bipolar_currents("Q")?.map(f64::to_bits)
    );
    Ok(())
}

#[test]
fn caller_managed_edge_uses_the_collector_resistance() -> Result<(), Error> {
    let circuit = Circuit::new([
        ("V", "in", "0", Voltage(0.7)),
        ("Rb", "in", "b", Resistor(1000.)),
        ("supply", "rail", "0", Voltage(1.8)),
        ("R", "rail", "c", Resistor(R)),
        (
            "Q",
            "c",
            "0",
            Bipolar(
                "b",
                BipolarModel {
                    junction_shunt: 0.,
                    ..Default::default()
                },
            ),
        ),
        ("C", "b", "0", Capacitor(C)),
    ])?
    .with_bipolar_dynamics("Q", dynamics())?;
    let seed = circuit.bipolar_initial("Q", 0.6, 1.)?;
    let right = circuit
        .bipolar_charge_edge(&[("Q", seed, [true, false, false, false])])?
        .point;
    let base = right.voltage("b")?;
    // At this reverse bias the reverse junction's exponential is
    // negligible. Evaluate charge along the resistor load line.
    let charge = |v: f64| {
        let collector = (-R).mul_add(1e-16_f64.mul_add((v / VT).exp_m1(), 2e-16), 1.8);
        q(v, collector, 2.)
    };
    let h = 1e-6;
    let effective = (charge(base + h) - charge(base - h)) / (2. * h);
    let available = (0.7 - base) / 1000. - 1e-18_f64.mul_add((base / VT).exp_m1(), -1e-16);
    let expected = available * C / (C + effective);
    let measured = right.current("C")?;
    assert!(
        (measured - expected).abs() < 1e-13,
        "{measured} vs {expected}"
    );
    Ok(())
}

#[test]
fn collector_storage_and_ramped_current_supply_set_the_slope() -> Result<(), Error> {
    const L: f64 = 10e-6;
    for shunt in [false, true] {
        let transistor = BipolarModel {
            junction_shunt: 0.,
            ..Default::default()
        };
        let circuit = Circuit::new([
            ("V", "in", "0", Voltage(0.6)),
            ("Rb", "in", "b", Resistor(1000.)),
            ("supply", "rail", "0", Voltage(1.5)),
            ("I", "0", "c", Current(0.)),
            ("Q", "c", "0", Bipolar("b", transistor)),
            ("C", "b", "0", Capacitor(C)),
            ("R", "c", "0", Resistor(R)),
            if shunt {
                ("Co", "c", "0", Capacitor(C))
            } else {
                ("L", "rail", "c", Inductor(L))
            },
            ("feed", "rail", "c", Resistor(1000.)),
        ])?
        .with_bipolar_dynamics("Q", dynamics())?
        .with_matrix_execution(MatrixExecution::new(true));
        let initial = circuit.op()?;
        let mut run = circuit.transient(Integration::Gear(2))?;
        let supply = Waveform::pwl([(0., if shunt { 1.5 } else { 2. }), (1e-9, 1.5)])?;
        let current = Waveform::pwl([(0., if shunt { 1e-4 } else { 0. }), (1e-9, 2e-4)])?;
        let right = run.settle_waveforms(&[("supply", &supply), ("I", &current)])?;
        let b = right.voltage("b")?;
        let c = right.voltage("c")?;
        let h = 1e-6;
        let qb = (q(b + h, c, 2.) - q(b - h, c, 2.)) / (2. * h);
        let qc = (q(b, c + h, 2.) - q(b, c - h, 2.)) / (2. * h);
        let (free, gain) = if shunt {
            assert!((c - initial.voltage("c")?).abs() < 1e-12);
            (1e-4 / C, 0.)
        } else {
            let conductance = R.recip() + 1e-3;
            let gm = 1e-16 * (b / VT).exp() / VT;
            // L I' = 2 - c. The resistive feed also carries the supply ramp.
            (((2. - c) / L + 2e5 - 5e5) / conductance, -gm / conductance)
        };
        let available = (0.6 - b) / 1000. - 1e-18_f64.mul_add((b / VT).exp_m1(), -1e-16);
        let expected = C * qc.mul_add(-free, available) / qc.mul_add(gain, C + qb);
        let measured = right.current("C")?;
        assert!(
            (measured - expected).abs() < 2e-13,
            "{measured} vs {expected}"
        );
    }
    Ok(())
}
