//! Terminal charge, KCL and rollback for MOS1 at finite-speed line fronts.
use tiara_spice::{
    Channel, Circuit,
    Element::{DistributedLine, Mos1, Resistor, Voltage},
    Error, Integration, Mos1Capacitances, Mos1Model, Rlgc, Waveform,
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
const KINDS: [(Channel, f64); 2] = [(Channel::N, 1.), (Channel::P, -1.)];

fn near(value: f64, expected: f64) {
    assert!(
        (value - expected).abs() < 2e-12,
        "{value:e} expected {expected:e}"
    );
}

#[test]
fn ramped_rails_measure_all_five_branch_currents_on_both_channels() -> Result<(), Error> {
    for (channel, sign) in KINDS {
        let model = Mos1Model {
            channel,
            vto: sign,
            capacitances: Mos1Capacitances {
                cgso: 1e-6,
                cgdo: 2e-6,
                cgbo: 3e-6,
                cbs: Some(4e-10),
                cbd: Some(5e-10),
                pb: 1.,
                ..Default::default()
            },
            ..Default::default()
        };
        let c = Circuit::new([
            ("D", "d", "0", Voltage(3. * sign)),
            ("G", "g", "0", Voltage(2. * sign)),
            ("S", "s", "0", Voltage(sign)),
            ("B", "b", "0", Voltage(0.)),
            ("M", "d", "s", Mos1("g", "b", model)),
        ])?;
        let dc = c.op()?;
        let mut run = c.transient(Integration::Trapezoidal)?;
        let [drain, gate, source, body] = [1., 2., 3., 4.].map(|v| sign * v * 1e7);
        let ramp =
            |v: f64, slope: f64| Waveform::pwl([(0., sign * v), (T, slope.mul_add(T, sign * v))]);
        let point = run.settle_waveforms(&[
            ("D", &ramp(3., drain)?),
            ("G", &ramp(2., gate)?),
            ("S", &ramp(1., source)?),
            ("B", &ramp(0., body)?),
        ])?;
        // Width and length are both 100 um. The bulk junctions are at
        // -1 and -3 V normalized bias, with C = C0 / sqrt(1 - V).
        let gs = 1e-10 * (gate - source);
        let gd = 2e-10 * (gate - drain);
        let gb = 3e-10 * (gate - body);
        let bs = 4e-10 * (body - source) / 2_f64.sqrt();
        let bd = 5e-10 * (body - drain) / 2.;
        let expected = [-gd - bd, gs + gd + gb, -gs - bs, bs + bd - gb];
        let now = point.mos1_currents("M")?;
        let prior = dc.mos1_currents("M")?;
        for (i, pin) in ["D", "G", "S", "B"].into_iter().enumerate() {
            near(now[i] - prior[i], expected[i]);
            near(now[i], -point.current(pin)?);
        }
    }
    Ok(())
}

#[test]
fn an_unstored_drain_step_is_allowed_only_while_meyer_charge_stays_zero() -> Result<(), Error> {
    for (channel, sign) in KINDS {
        let model = Mos1Model {
            channel,
            vto: sign,
            tox: 1e-7,
            ..Default::default()
        };
        let c = Circuit::new([
            ("D", "d", "0", Voltage(4. * sign)),
            ("V", "in", "0", Voltage(2. * sign)),
            ("Rg", "in", "a", Resistor(Z)),
            ("line", "a", "0", DistributedLine(["g", "0"], CABLE)),
            ("M", "d", "0", Mos1("g", "0", model)),
        ])?;
        let mut run = c.transient(Integration::Gear(2))?;
        let mut clean = run.clone();
        // GS alone stores charge in saturation. Driving the drain into
        // triode would activate GD across a finite voltage change.
        assert!(
            matches!(run.settle_lines(&[("D",0.5*sign)]),Err(Error::InvalidValue(name)) if name.contains('M'))
        );
        let step = [("D", 3. * sign)];
        let p = run.settle_lines(&step)?;
        near(p.voltage("g")?, 2. * sign);
        near(p.voltage("d")?, 3. * sign);
        assert_eq!(p, clean.settle_lines(&step)?);
        let next = run.step(T / 4., &step)?;
        assert_eq!(next, clean.step(T / 4., &step)?);
        near(next.mos1_currents("M")?[1], 0.);
    }
    Ok(())
}

fn cable(channel: Channel, sign: f64, reverse: bool) -> Result<Circuit<'static>, Error> {
    let model = Mos1Model {
        channel,
        vto: sign,
        tox: 1e-7,
        kp: Some(2e-5),
        rd: Some(20.),
        rs: Some(5.),
        capacitances: Mos1Capacitances {
            cgso: 1e-6,
            cgdo: 2e-6,
            cgbo: 3e-6,
            cbs: Some(4e-10),
            cbd: Some(5e-10),
            ..Default::default()
        },
        ..Default::default()
    };
    let (drain, source) = if reverse {
        (0., 3. * sign)
    } else {
        (3. * sign, 0.)
    };
    Circuit::new([
        ("V", "in", "0", Voltage(2. * sign)),
        ("Rg", "in", "a", Resistor(Z)),
        ("line", "a", "0", DistributedLine(["g", "0"], CABLE)),
        ("D", "dd", "0", Voltage(drain)),
        ("Rd", "dd", "d", Resistor(180.)),
        ("S", "ss", "0", Voltage(source)),
        ("Rs", "ss", "s", Resistor(95.)),
        ("B", "bb", "0", Voltage(-sign)),
        ("Rb", "bb", "b", Resistor(250.)),
        ("M", "d", "s", Mos1("g", "b", model)),
    ])
}

#[test]
fn the_intrinsic_pins_move_together_even_in_reverse_mode() -> Result<(), Error> {
    for (channel, sign) in KINDS {
        for reverse in [false, true] {
            let c = cable(channel, sign, reverse)?;
            let wave = Waveform::pulse(2. * sign, 2.5 * sign, 0., 0., 0., 4. * T, 8. * T)?;
            let sources = [("V", &wave)];
            for adaptive in [false, true] {
                let mut run = c.transient(Integration::Gear(2))?;
                let left = if adaptive {
                    run.advance_adaptive(
                        T,
                        T / 8.,
                        &sources,
                        tiara_spice::TransientAccuracy::default(),
                    )?
                    .point
                } else {
                    run.advance_waveforms(T, T / 8., &sources)?
                };
                assert!(run.line_jump());
                let right = run.settle_waveforms(&sources)?;
                // All five capacitors connect the four intrinsic pins.
                // The wave sees three paths to the fixed rails in parallel.
                let load = 1. / 200. + 1. / 100. + 1. / 250.;
                let dv = sign * 0.5 * (-0.5_f64).exp() / Z.mul_add(load, 1.);
                near(right.voltage("g")? - left.voltage("g")?, dv);
                near(right.voltage("b")? - left.voltage("b")?, dv);
                near(right.voltage("d")? - left.voltage("d")?, 0.9 * dv);
                near(right.voltage("s")? - left.voltage("s")?, 0.95 * dv);
                let before = left.mos1_currents("M")?;
                let now = right.mos1_currents("M")?;
                let jumps = [-dv / 200., dv * load, -dv / 100., -dv / 250.];
                for i in 0..4 {
                    near(now[i] - before[i], jumps[i]);
                }
                let next = run.step(T + T / 32., &[("V", 2.5 * sign)])?;
                for point in [&left, &right, &next] {
                    let [drain, gate, source, body] = point.mos1_currents("M")?;
                    near(drain, point.current("M")?);
                    near(drain, point.current("Rd")?);
                    near(gate, -point.line_currents("line")?[1]);
                    near(source, point.current("Rs")?);
                    near(body, point.current("Rb")?);
                    near(drain + gate + source + body, 0.);
                }
            }
        }
    }
    Ok(())
}

const RS: f64 = 1000.;

fn saturated(channel: Channel, s: f64) -> Mos1Model {
    Mos1Model {
        channel,
        vto: s,
        kp: Some(2e-5),
        tox: 1e-7,
        rs: Some(RS), // RD stays zero: an ideal drain pin
        capacitances: Mos1Capacitances {
            cgso: 2e-8,
            cgdo: 1e-8,
            cgbo: 5e-9,
            cbd: Some(3e-12),
            cbs: Some(4e-12),
            ..Mos1Capacitances::default()
        },
        ..Mos1Model::default()
    }
}

/// Reverse puts the RS-backed source pin on the rail and the drain pin at ground.
fn circuit(ch: Channel, s: f64, gate: f64, reverse: bool) -> Result<Circuit<'static>, Error> {
    let (drain, source) = if reverse { ("0", "d") } else { ("d", "0") };
    Circuit::new([
        ("V", "in", "0", Voltage(gate * s)),
        ("Rg", "in", "a", Resistor(Z)),
        ("line", "a", "0", DistributedLine(["g", "0"], CABLE)),
        ("Vdd", "d", "0", Voltage(3. * s)),
        ("M", drain, source, Mos1("g", "0", saturated(ch, s))),
    ])
}

#[test]
fn the_gate_in_saturation_drives_the_overlap_and_series_body_capacitances() -> Result<(), Error> {
    // At and above threshold the saturated end has no intrinsic gate
    // capacitance. The other end sees two thirds of the oxide plus overlap.
    let oxide = 2. / 3. * 3.9 / (1.256_637_061_27e-6 * 299_792_458_f64.powi(2)) * 1e-8 / 1e-7;
    for (channel, sign) in KINDS {
        for reverse in [false, true] {
            for (gate, step) in [(2., 0.5), (1., 0.5), (1., -0.5)] {
                let c = circuit(channel, sign, gate, reverse)?;
                let wave = Waveform::pulse(
                    gate * sign,
                    (gate + step) * sign,
                    0.,
                    0.,
                    0.,
                    4. * T,
                    8. * T,
                )?;
                let mut run = c.transient(Integration::Trapezoidal)?;
                let left = run.advance_waveforms(T, T / 8., &[("V", &wave)])?;
                let right = run.settle_waveforms(&[("V", &wave)])?;
                near(right.voltage("g")?, left.voltage("g")?);
                let before = left.mos1_currents("M")?;
                let after = right.mos1_currents("M")?;
                let [dd, dg, ds, db] = std::array::from_fn(|i| after[i] - before[i]);
                let pin = if reverse { 3. * sign } else { 0. };
                let inner = before[2].mul_add(-RS, pin);
                let bs = 4e-12 / (1. + sign * inner / 0.8).sqrt();
                let (gs, gd) = if reverse {
                    (2e-12, 1e-12 + oxide)
                } else {
                    (2e-12 + oxide, 1e-12)
                };
                let body = 5e-13 + gs * bs / (gs + bs);
                let incident = step * sign * (-0.5_f64).exp() / Z;
                let slew = incident / (gd + body);
                near(dg, incident);
                near(dd, -gd * slew);
                near(ds, 0.);
                near(db, -body * slew);
                near(
                    right.current("Vdd")? - left.current("Vdd")?,
                    if reverse { -ds } else { -dd },
                );
            }
        }
    }
    Ok(())
}

#[test]
fn only_the_resistive_path_can_accommodate_an_instantaneous_rail_change() -> Result<(), Error> {
    for (channel, sign) in KINDS {
        for reverse in [false, true] {
            let c = circuit(channel, sign, 2., reverse)?;
            let mut run = c.transient(Integration::Trapezoidal)?;
            let before = c.op()?;
            let result = run.settle_lines(&[("Vdd", 2.9 * sign)]);
            if reverse {
                let right = result?;
                near(
                    right.mos1_currents("M")?[2] - before.mos1_currents("M")?[2],
                    -0.1 * sign / RS,
                );
                near(
                    right.current("Vdd")? - before.current("Vdd")?,
                    0.1 * sign / RS,
                );
            } else {
                assert!(matches!(result,Err(Error::InvalidValue(name)) if name.contains('M')));
                near(run.settle_lines(&[])?.voltage("d")?, 3. * sign);
            }
        }
    }
    Ok(())
}
