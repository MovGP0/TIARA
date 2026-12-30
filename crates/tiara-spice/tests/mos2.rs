//! Independent Level 2 channel integrals and derivatives at fixed terminal voltages.
use tiara_spice::{
    Channel, Circuit, Complex64 as C, Definition,
    Element::{Current, Mos2, Resistor, Voltage},
    Error, Integration, Mos1Geometry, Mos1Model, Mos2Model, NoiseKind,
};

const Q: f64 = 1.602_176_634e-19;
const EPSILON: f64 = 8.854_187_818_8e-12;
const BOTH: [(Channel, f64); 2] = [(Channel::N, 1.), (Channel::P, -1.)];

fn model() -> Mos2Model {
    Mos2Model {
        common: Mos1Model {
            vto: 1.,
            kp: Some(50e-6),
            phi: 0.64,
            tox: 25e-9,
            mobility: 600.,
            geometry: Mos1Geometry {
                width: 8e-6,
                length: 2.2e-6,
                ..Default::default()
            },
            ld: 0.1e-6,
            // Isolate channel currents even with a small positive body bias.
            saturation_current: 1e-30,
            junction_shunt: 0.,
            ..Default::default()
        },
        ..Default::default()
    }
}

fn fixture(device: &Mos2Model, [d, g, s, b]: [f64; 4]) -> Result<Circuit<'static>, Error> {
    Circuit::new([
        ("D", "d", "0", Voltage(d)),
        ("G", "g", "0", Voltage(g)),
        ("S", "s", "0", Voltage(s)),
        ("B", "b", "0", Voltage(b)),
        ("M", "d", "s", Mos2("g", "b", *device)),
    ])
}

fn close(got: f64, expected: f64) {
    assert!(
        (got - expected).abs() < 1e-9_f64.mul_add(expected.abs(), 1e-15),
        "{got:e} expected {expected:e}"
    );
}

#[test]
fn integrated_body_charge_sets_pinch_off_for_both_polarities_and_directions() -> Result<(), Error> {
    for (channel, sign) in BOTH {
        let mut m = model();
        m.common.channel = channel;
        m.common.vto = sign;
        m.common.gamma = 0.5;
        m.common.lambda = 0.03;
        m.common.geometry.multiplier = 3.;
        // Vbi = 1 - 0.5 sqrt(0.64) = 0.6. For VBS = -0.8 the inversion
        // charge vanishes at V = 0.81 since 2.16 - Vbi - V = 0.5 sqrt(1.44 + V).
        for (gate, drain, end) in [
            (1.1, 2., 0.), // below the body-shifted threshold of 1.2 V
            (2.16, 0.25, 0.25),
            (2.16, 0.81, 0.81),
            (2.16, 2., 0.81),
        ] {
            let body = ((1.44_f64 + end).powf(1.5) - 1.2_f64.powi(3)) / 3.;
            let integral = (-0.5_f64).mul_add(end, gate - 0.6).mul_add(end, -body);
            let current = sign * 50e-6 * 4. * 3. * integral / (-0.03_f64).mul_add(drain, 1.);
            for (d, s, amps) in [(drain, 0., current), (0., drain, -current)] {
                let p = fixture(&m, [d, gate, s, -0.8].map(|v| sign * v))?.op()?;
                let intrinsic = m.channel_at([gate - s, d - s, -0.8 - s].map(|v| sign * v))?;
                assert_eq!(intrinsic.reverse, d < s);
                close(intrinsic.current, amps);
                close(intrinsic.von, sign * 1.2);
                if gate > 1.2 {
                    close(intrinsic.vdsat, sign * 0.81);
                }
                for (actual, expected) in
                    p.mos_currents("M")?.into_iter().zip([amps, 0., -amps, 0.])
                {
                    close(actual, expected);
                }
                close(p.current("M")?, amps);
                close(p.current("D")?, -amps);
                close(p.current("G")?, 0.);
                close(p.current("S")?, amps);
                close(p.current("B")?, 0.);
            }
        }
    }
    Ok(())
}

#[test]
fn loaded_stage_obeys_the_intrinsic_bias_and_small_signal_feedback() -> Result<(), Error> {
    let mut m = model();
    m.common.gamma = 0.5;
    m.common.lambda = 0.03;
    m.common.rd = Some(100.);
    m.common.rs = Some(200.);
    // Choose the rail and gate for the intrinsic linear point above,
    // allowing for the series drops at the calculated channel current.
    let length_ratio = 0.03_f64.mul_add(-0.25, 1.);
    let beta = 200e-6 / length_ratio;
    let body = (1.3_f64.powi(3) - 1.2_f64.powi(3)) / 3.;
    let integral = (2.16_f64 - 0.6 - 0.125).mul_add(0.25, -body);
    let amps = beta * integral;
    let net = Circuit::new([
        ("V", "rail", "0", Voltage(amps.mul_add(1300., 0.25))),
        ("G", "g", "0", Voltage(amps.mul_add(200., 2.16))),
        ("B", "b", "0", Voltage(amps.mul_add(200., -0.8))),
        ("R", "rail", "out", Resistor(1000.)),
        ("M", "out", "0", Mos2("g", "b", m)),
    ])?;
    let dc = net.op()?;
    close(dc.current("M")?, amps);
    close(dc.voltage("out")?, amps.mul_add(300., 0.25));

    // dId = gm dVgs + gds dVds + gmb dVbs. Source feedback acts on
    // both gate and body, whereas the drain sees all three resistors.
    let gm = beta * 0.25;
    let gmb = beta * 0.5 * (1.3 - 1.2);
    let end_charge = 0.5_f64.mul_add(-1.3, 2.16 - 0.6 - 0.25);
    let gds = beta.mul_add(end_charge, amps * 0.03 / length_ratio);
    let feedback = gds.mul_add(1300., (gm + gmb).mul_add(200., 1.));
    let ac = net.ac(1., &[("G", C::ONE)])?;
    close(ac.voltage("out")?.re, -1000. * gm / feedback);
    Ok(())
}

#[test]
fn surface_states_control_subthreshold_slope_and_zero_drain_conductance() -> Result<(), Error> {
    let m = Mos2Model {
        nfs: 1.3e11,
        ..model()
    };
    let oxide = 3.9 * EPSILON / m.common.tox;
    let vt = 1.380_649e-23 * 300.15 / Q;
    let scale = vt * (1. + Q * 1e4 * m.nfs / oxide);
    let onset = 1. + scale;
    // At onset the saturation current is beta * scale² / 2. Below
    // onset it falls by e for each scale volts of gate reduction.
    for steps in [0.5_f64, 2., 5.] {
        let gate = (-steps).mul_add(scale, onset);
        let gm = 0.5 * 200e-6 * scale * (-steps).exp();
        let biased = fixture(&m, [1., gate, 0., -0.2])?;
        close(biased.op()?.current("M")?, gm * scale);
        close(biased.ac(1e3, &[("G", C::ONE)])?.current("M")?.re, gm);
        let zero = fixture(&m, [0., gate, 0., -0.2])?;
        close(zero.op()?.current("M")?, 0.);
        close(zero.ac(1e3, &[("D", C::ONE)])?.current("M")?.re, 2. * gm);
    }
    Ok(())
}

#[test]
fn narrow_gate_and_transverse_field_set_current_and_gain() -> Result<(), Error> {
    let m = Mos2Model {
        delta: 2.,
        ucrit: 5000.,
        uexp: 0.4,
        ..model()
    };
    // epsilon_si / epsilon_ox = 3. UCRIT is in V/cm, dimensions in metres.
    let narrow = std::f64::consts::FRAC_PI_4 * m.delta * 3. * m.common.tox / 8e-6;
    let critical = m.ucrit * 100. * 3. * m.common.tox;
    let threshold = narrow.mul_add(0.64 + 0.2, 1.);
    for u in [critical / 2., 2. * critical] {
        let gate = threshold + u;
        let exponent = if u > critical { m.uexp } else { 0. };
        let mobility = (critical / u).powf(exponent);
        let current = 0.5 * 200e-6 * mobility * u * u / (1. + narrow);
        let net = fixture(&m, [1., gate, 0., -0.2])?;
        close(net.op()?.current("M")?, current);
        let gm = net.ac(1e3, &[("G", C::ONE)])?.current("M")?.re;
        close(gm, (2. - exponent) * current / u);
    }
    Ok(())
}

#[test]
fn depletion_at_both_ends_shares_body_charge_and_shortens_the_channel() -> Result<(), Error> {
    let mut m = Mos2Model {
        nsub: 1e16,
        xj: 0.3e-6,
        ..model()
    };
    m.common.gamma = 0.5;
    let xd = (2. * 11.7 * EPSILON / (Q * m.nsub * 1e6)).sqrt();
    let share = |root: f64| m.xj / 4e-6 * ((1. + 2. * xd * root / m.xj).sqrt() - 1.);
    // VBS = -0.8, VDS = 0.25 give square roots 1.2 and 1.3 at the
    // two ends. Set the gate to obtain a known 0.81 V saturation voltage.
    let gamma = 0.5 * (1. - share(1.2) - share(1.3));
    let gate = gamma.mul_add(1.5, 0.6 + 0.81);
    let body = (2. / 3.) * gamma * (1.3_f64.powi(3) - 1.2_f64.powi(3));
    let integral = (gate - 0.6 - 0.125).mul_add(0.25, -body);
    // sqrt(x + sqrt(1 + x²)) = exp(asinh(x) / 2).
    let loss = xd * (0.5 * ((0.25_f64 - 0.81) / 4.).asinh()).exp();
    let net = fixture(&m, [0.25, gate, 0., -0.8])?;
    close(
        net.op()?.current("M")?,
        50e-6 * 8e-6 * integral / (2e-6 - loss),
    );
    Ok(())
}

#[test]
fn velocity_saturation_uses_the_physical_root_and_channel_charge() -> Result<(), Error> {
    for neff in [0.5, 2.] {
        let m = Mos2Model {
            vmax: 6e4,
            nsub: 1e16,
            neff,
            ..model()
        };
        // At gamma = 0 the scattering equation reduces to
        // V² - 2(U + X)V + 2UX = 0, with U = VGS - VTO, X = VMAX L / mu.
        let u = 1.5;
        let x = m.vmax * 2e-6 / 0.06;
        let sat = u + x - x.hypot(u);
        let width = (2. * 11.7 * EPSILON / (Q * m.nsub * 1e6 * neff)).sqrt();
        let field = m.vmax * width / (2. * 0.06);
        let loss = width * ((field.mul_add(field, 3. - sat)).sqrt() - field);
        let current = 50e-6 * 8e-6 * sat * (u - sat / 2.) / (2e-6 - loss);
        close(
            fixture(&m, [3., 2.5, 0., -0.2])?.op()?.current("M")?,
            current,
        );
    }
    Ok(())
}

#[test]
fn ac_terminal_gains_follow_the_nonlinear_dc_characteristic() -> Result<(), Error> {
    for (channel, sign) in BOTH {
        let mut m = Mos2Model {
            nsub: 1e16,
            xj: 0.3e-6,
            neff: 0.8,
            delta: 1.5,
            nfs: 1.3e11,
            ucrit: 5000.,
            uexp: 0.35,
            vmax: 6e4,
            ..model()
        };
        m.common.channel = channel;
        m.common.vto = sign;
        m.common.gamma = 0.4;
        // Check weak inversion, both strong inversion regions and the
        // forward body extension at the source and drain.
        for (gate, drain, bulk) in [
            (0.96, 1., -0.3),
            (2.5, 0.3, -0.3),
            (2.5, 3., -0.3),
            (2.5, 0.05, 0.15),
        ] {
            for (d, s) in [(drain, 0.), (0., drain)] {
                let v = [d, gate, s, bulk].map(|x| sign * x);
                let net = fixture(&m, v)?;
                let point = m.channel_at([v[1] - v[2], v[0] - v[2], v[3] - v[2]])?;
                for (i, pin) in ["D", "G", "S", "B"].into_iter().enumerate() {
                    let h = 2e-6;
                    let delta = |dv: f64| {
                        let mut bias = v;
                        bias[i] += dv;
                        fixture(&m, bias)?.op()?.mos_currents("M")
                    };
                    let upper = delta(h)?;
                    let lower = delta(-h)?;
                    let ac = net.ac(1e3, &[(pin, C::ONE)])?.mos_currents("M")?;
                    let source = -(point.gds + point.gm + point.gmb);
                    close(ac[0].re, [point.gds, point.gm, source, point.gmb][i]);
                    for j in 0..4 {
                        let expected = (upper[j] - lower[j]) / (2. * h);
                        assert!(
                            (ac[j].re - expected).abs() < 2e-6_f64.mul_add(expected.abs(), 5e-14),
                            "bias {v:?}, {pin} -> terminal {j}, AC {:?} vs DC slope {expected:e}",
                            ac[j]
                        );
                    }
                }
            }
        }
    }
    Ok(())
}

#[test]
fn local_gate_charge_uses_the_supplied_initial_condition() -> Result<(), Error> {
    let mut m = model();
    m.common.gamma = 0.4;
    m.common.capacitances.cgbo = 2e-8;
    let mut cell = Definition::new(["input", "return"]);
    cell.add("M", "return", "return", Mos2("input", "return", m));
    let mut root = Definition::new([]);
    root.instance("X", &cell, ["gate", "0"], []);
    root.add("G", "gate", "0", Voltage(2.));
    let flat = root.expand()?;
    let circuit = flat.circuit_with_local_solvers(&[&["X"]])?;
    let name = flat.component(&["X", "M"])?;
    let mut run = circuit.transient(Integration::BackwardEuler)?;
    run.set_mos_ic(name, -1., 0., 0.)?;
    let dt = 1e-9;
    let p = run.step(dt, &[])?;
    // At -1 V all the oxide capacitance is to bulk. At +2 V the
    // mobile charge is split equally between drain and source.
    let oxide = 3.9 * EPSILON / 25e-9 * 8e-6 * 2e-6;
    let bulk = 2e-8_f64.mul_add(2e-6, oxide * 0.5) * 3. / dt;
    let end = (oxide * 0.25) * 3. / dt;
    let gate = 2.0_f64.mul_add(end, bulk);
    let currents = p.mos_currents(name)?;
    for (got, wanted) in currents.into_iter().zip([-end, gate, -end, -bulk]) {
        close(got, wanted);
    }
    close(p.current("G")?, -gate);
    assert!(run.set_mos_ic(name, 0., 0., 0.).is_err());
    close(run.step(2. * dt, &[])?.mos_currents(name)?[1], 0.);
    Ok(())
}

#[test]
fn intrinsic_noise_uses_total_channel_current_and_oxide_area() -> Result<(), Error> {
    let mut m = model();
    m.common.geometry.multiplier = 3.;
    m.common.flicker_coefficient = 1e-27;
    m.common.flicker_exponent = 1.5;
    let circuit = Circuit::new([
        ("V", "rail", "0", Voltage(5.)),
        ("G", "g", "0", Voltage(2.)),
        ("R", "rail", "out", Resistor(1000.)),
        ("I", "0", "out", Current(0.)),
        ("M", "out", "0", Mos2("g", "0", m)),
    ])?;
    let gm = 3. * 200e-6;
    let amps: f64 = 0.5 * gm;
    let cox = 3.9 * EPSILON / 25e-9;
    let thermal = 4. * 1.380_649e-23 * 300.15 * (2. / 3.) * gm;
    let flicker = 1e-27 * amps.powf(1.5) / (3. * 8e-6 * 2e-6 * cox * cox);
    let sweep = circuit.noise("I", "out", "0")?;
    for hz in [1., 1e4, 1e8] {
        let p = sweep.at(hz)?;
        for (kind, power) in [
            (NoiseKind::Channel, thermal),
            (NoiseKind::Flicker, flicker / hz),
        ] {
            let term = p
                .contributions
                .iter()
                .find(|r| r.kind == kind)
                .ok_or(Error::NonFinite)?;
            let measured = (term.density / p.gain.norm()).powi(2);
            assert!((measured / power - 1.).abs() < 1e-10);
        }
    }
    Ok(())
}
