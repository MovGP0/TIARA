//! Intrinsic gate charge and terminal current at cable wavefronts.
use tiara_spice::{
    Channel, Circuit,
    Element::{DistributedLine, Jfet, Resistor, Voltage},
    Error, Integration, JfetModel, Point, Rlgc, Waveform,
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
const RD: f64 = 20.;
const RS: f64 = 5.;
const RLD: f64 = 1000.;
const RLS: f64 = 100.;

fn circuit(ch: Channel, s: f64, rg: f64, cgs: f64, cgd: f64) -> Result<Circuit<'static>, Error> {
    let m = JfetModel {
        channel: ch,
        rd: RD,
        rs: RS,
        cgs,
        cgd,
        ..JfetModel::default()
    };
    Circuit::new([
        ("V", "in", "0", Voltage(-s)),
        ("Rg", "in", "a", Resistor(rg)),
        ("line", "a", "0", DistributedLine(["g", "0"], CABLE)),
        ("Vdd", "vdd", "0", Voltage(10. * s)),
        ("Rld", "vdd", "d", Resistor(RLD)),
        ("Rls", "s", "0", Resistor(RLS)),
        ("J", "d", "s", Jfet("g", m)),
    ])
}

/// Intrinsic (vgs', vgd') from pins and Ohm's law; entering currents.
fn intrinsic(p: &Point<'_, f64>) -> Result<[f64; 2], Error> {
    let [id, _, is] = p.jfet_currents("J")?;
    let g = p.voltage("g")?;
    Ok([
        g - RS.mul_add(-is, p.voltage("s")?),
        g - RD.mul_add(-id, p.voltage("d")?),
    ])
}

fn kcl(p: &Point<'_, f64>) -> Result<(), Error> {
    let [id, ig, is] = p.jfet_currents("J")?;
    let (d, s) = (p.current("Rld")?, -p.current("Rls")?);
    for (a, b) in [
        (id, d),
        (is, s),
        (ig, -(d + s)),
        (ig, -p.line_currents("line")?[1]),
        (p.current("J")?, d),
    ] {
        assert!((a - b).abs() < 1e-12, "{a} vs {b}");
    }
    Ok(())
}

#[test]
fn gs_and_gd_charges_hold_independently_behind_series_resistance() -> Result<(), Error> {
    let a = (-0.5_f64).exp();
    for (ch, s) in KINDS {
        for (cgs, cgd) in [(1e-12, 5e-13), (1e-12, 0.), (0., 5e-13), (0., 0.)] {
            let c = circuit(ch, s, Z, cgs, cgd)?;
            let wave = Waveform::pulse(-s, -0.5 * s, 0., 0., 0., 4. * T, 8. * T)?;
            let mut run = c.transient(Integration::Gear(2))?;
            let left = run.advance_waveforms(T, T / 8., &[("V", &wave)])?;
            assert!(run.line_jump());
            let right = run.settle_lines(&[("V", -0.5 * s)])?;
            kcl(&left)?;
            kcl(&right)?;
            let (l, r) = (intrinsic(&left)?, intrinsic(&right)?);
            for (i, cap) in [cgs, cgd].into_iter().enumerate() {
                if cap > 0. {
                    assert!((r[i] - l[i]).abs() < 1e-12, "{ch:?} junction {i}");
                }
            }
            let dv = right.voltage("g")? - left.voltage("g")?;
            let before = left.jfet_currents("J")?;
            let after = right.jfet_currents("J")?;
            let [dd, dg, ds] = std::array::from_fn(|k| after[k] - before[k]);
            // Matched source launches half its voltage step. The far-end
            // Thevenin voltage is twice the attenuated incident voltage.
            assert!(Z.mul_add(dg, (0.5 * s).mul_add(-a, dv)).abs() < 1e-11);
            assert!(dv * s > 0.);
            match (cgs > 0., cgd > 0.) {
                (true, true) => {
                    // g, d', s' move together; channel current unchanged
                    let gl = 1. / (RD + RLD) + 1. / (RS + RLS);
                    assert!((dv - 0.5 * s * a / Z.mul_add(gl, 1.)).abs() < 1e-11);
                    assert!((dd + dv / (RD + RLD)).abs() < 1e-12);
                    assert!((ds + dv / (RS + RLS)).abs() < 1e-12);
                }
                // Saturated, LAMBDA = 0: held vgs' fixes the channel, so the drain is still.
                (true, false) => {
                    assert!(dd.abs() < 1e-12);
                    assert!((ds + dv / (RS + RLS)).abs() < 1e-12);
                }
                (false, true) => assert!((dd + dv / (RD + RLD)).abs() < 1e-12),
                (false, false) => {
                    // With no storage both reverse-biased junctions are free.
                    assert!(dg.abs() < 1e-12);
                    assert!(dd * s > 1e-6);
                }
            }
        }
    }
    Ok(())
}

#[test]
fn a_delayed_return_reflects_off_the_held_gate() -> Result<(), Error> {
    let a = (-0.5_f64).exp();
    let gl = 1. / (RD + RLD) + 1. / (RS + RLS);
    let (gamma_l, gamma_s) = (Z.mul_add(-gl, 1.) / Z.mul_add(gl, 1.), 0.5); // Rg = 3Z
    for (ch, s) in KINDS {
        let c = circuit(ch, s, 3. * Z, 1e-10, 5e-11)?;
        let wave = Waveform::pulse(-s, -0.5 * s, 0., 0., 0., 4. * T, 8. * T)?;
        let mut run = c.transient(Integration::Trapezoidal)?;
        let l1 = run.advance_waveforms(T, T / 8., &[("V", &wave)])?;
        let r1 = run.settle_lines(&[("V", -0.5 * s)])?;
        let l3 = run.advance_waveforms(3. * T, T / 8., &[("V", &wave)])?;
        assert!(run.line_jump());
        let r3 = run.settle_lines(&[("V", -0.5 * s)])?;
        let first = r1.voltage("g")? - l1.voltage("g")?;
        let back = r3.voltage("g")? - l3.voltage("g")?;
        assert!((first * a * a * gamma_l).mul_add(-gamma_s, back).abs() < 1e-11);
        assert!((0.125 * s * a).mul_add(-(1. + gamma_l), first).abs() < 1e-11);
        for (x, y) in [(&l1, &r1), (&l3, &r3)] {
            kcl(x)?;
            kcl(y)?;
            let (p, q) = (intrinsic(x)?, intrinsic(y)?);
            assert!((p[0] - q[0]).abs() < 1e-12 && (p[1] - q[1]).abs() < 1e-12);
        }
    }
    Ok(())
}

#[test]
fn incompatible_gate_hold_rolls_back() -> Result<(), Error> {
    let m = JfetModel {
        cgs: 1e-12,
        ..JfetModel::default()
    }; // RS = 0: GS hold parallels V
    let c = Circuit::new([
        ("V", "g", "0", Voltage(-1.)),
        ("line", "g", "0", DistributedLine(["far", "0"], CABLE)),
        ("R", "far", "0", Resistor(Z)),
        ("Vdd", "d", "0", Voltage(5.)),
        ("J", "d", "0", Jfet("g", m)),
    ])?;
    let mut run = c.transient(Integration::Trapezoidal)?;
    let mut clean = run.clone();
    assert!(matches!(
        run.launch_lines(&[("V", -0.5)]),
        Err(Error::InvalidValue(name)) if name.contains('J')
    ));
    for at in [0.5 * T, T, 1.5 * T] {
        let (x, y) = (run.step(at, &[])?, clean.step(at, &[])?);
        assert_eq!(x.voltage("far")?.to_bits(), y.voltage("far")?.to_bits());
        assert_eq!(
            x.jfet_currents("J")?.map(f64::to_bits),
            y.jfet_currents("J")?.map(f64::to_bits)
        );
    }
    Ok(())
}

#[test]
fn shorted_channel_splits_displacement_and_restarts_from_the_accepted_charge() -> Result<(), Error>
{
    for (channel, sign) in KINDS {
        let model = JfetModel {
            channel,
            cgs: 3e-11,
            cgd: 1e-11,
            junction_shunt: 1e-4,
            ..JfetModel::default()
        };
        let c = Circuit::new([
            ("V", "a", "0", Voltage(0.)),
            ("line", "a", "0", DistributedLine(["g", "0"], CABLE)),
            ("J", "0", "0", Jfet("g", model)),
        ])?;
        let mut run = c.transient_with_ic(Integration::Trapezoidal, &[])?;
        run.set_jfet_ic("J", -sign, sign)?;
        assert!(
            matches!(run.settle_lines(&[]), Err(Error::InvalidValue(name)) if name.contains('J'))
        );
        run.set_jfet_ic("J", -sign, 0.)?;
        let right = run.settle_lines(&[])?;
        let [id, ig, is] = right.jfet_currents("J")?.map(|i| sign * i);
        assert!((right.voltage("g")? + sign).abs() < 1e-12);
        assert!((ig - Z.recip()).abs() < 1e-12);
        // Only displacement current divides in the 3:1 capacitance ratio.
        let leakage = -model.saturation_current - model.junction_shunt;
        let displacement = (-2_f64).mul_add(leakage, ig);
        assert!(0.25_f64.mul_add(displacement, id + leakage).abs() < 1e-12);
        assert!(0.75_f64.mul_add(displacement, is + leakage).abs() < 1e-12);
        let dt = T / 32.;
        let next = run.step(dt, &[])?;
        let v = sign * next.voltage("g")?;
        assert!((-1.0..-0.5).contains(&v));
        let conduction = model.junction_shunt.mul_add(v, -model.saturation_current);
        let charging = sign.mul_add(next.jfet_currents("J")?[1], -2. * conduction);
        // For PB = 1 V integrate C0 / sqrt(1 - V) from -1 V to v.
        let dq = 2. * (model.cgs + model.cgd) * (2_f64.sqrt() - (1. - v).sqrt());
        assert!(dt.mul_add(charging, -dq).abs() < 1e-20);
    }
    Ok(())
}

#[test]
fn diffusive_gate_front_stays_unsupported() -> Result<(), Error> {
    let line = Rlgc {
        inductance: 0.,
        ..CABLE
    };
    let c = Circuit::new([
        ("V", "a", "0", Voltage(0.)),
        ("line", "a", "0", DistributedLine(["g", "0"], line)),
        ("J", "0", "0", Jfet("g", JfetModel::default())),
    ])?;
    let mut run = c.transient(Integration::BackwardEuler)?;
    assert!(
        matches!(run.launch_lines(&[("V", -1.)]), Err(Error::InvalidValue(s)) if s.contains("JFET") && s.contains("diffusive"))
    );
    Ok(())
}
