//! TIARA-klgf.28. Independent MOS3 operating points, gradients and terminal measurements.
use tiara_spice::{
    Channel, Circuit, Complex64 as C, Definition,
    Element::{Current, Mos3, Resistor, Voltage},
    Error, Integration, Mos1Flicker, Mos1Geometry, Mos1Model, Mos3Model, NoiseKind,
};

const BOTH: [(Channel, f64); 2] = [(Channel::N, 1.), (Channel::P, -1.)];
const Q: f64 = 1.602_176_634e-19;
const EPSILON: f64 = 8.854_187_818_8e-12;
const COX: f64 = 3.9 * EPSILON / 25e-9;
const WIDTH: f64 = 8e-6;
const LENGTH: f64 = 2e-6;
const BETA: f64 = 50e-6 * WIDTH / LENGTH;

fn model() -> Mos3Model {
    Mos3Model {
        common: Mos1Model {
            vto: 1.,
            kp: Some(50e-6),
            phi: 0.64,
            mobility: 600.,
            tox: 25e-9,
            geometry: Mos1Geometry {
                width: WIDTH,
                length: 2.2e-6,
                ..Default::default()
            },
            ld: 0.1e-6,
            // Isolate channel charge and conduction for both drain directions.
            junction_shunt: 0.,
            saturation_current: 1e-30,
            ..Default::default()
        },
        ..Default::default()
    }
}

fn fixture(device: &Mos3Model, [d, g, s, b]: [f64; 4]) -> Result<Circuit<'static>, Error> {
    Circuit::new([
        ("D", "d", "0", Voltage(d)),
        ("G", "g", "0", Voltage(g)),
        ("S", "s", "0", Voltage(s)),
        ("B", "b", "0", Voltage(b)),
        ("M", "d", "s", Mos3("g", "b", *device)),
    ])
}

fn close(got: f64, expected: f64) {
    assert!(
        (got - expected).abs() < 1e-9_f64.mul_add(expected.abs(), 1e-15),
        "{got:e} expected {expected:e}"
    );
}

#[test]
fn body_factor_controls_linear_and_saturated_currents_in_both_directions() -> Result<(), Error> {
    for (channel, sign) in BOTH {
        let mut m = model();
        m.common.channel = channel;
        m.common.vto = sign;
        m.common.gamma = 0.48;
        m.common.geometry.multiplier = 3.;
        // At VBS = -0.8 the body root is 1.2. Threshold increases
        // by 0.48 * (1.2 - 0.8) and the slope factor is 1 + 0.48 / 4.8.
        // Overdrive of 1.1 V then gives exactly 1 V at pinch-off.
        for (gate, drain, end) in [
            (1.1, 2., 0.),
            (2.292, 0.25, 0.25),
            (2.292, 1., 1.),
            (2.292, 2., 1.),
        ] {
            let amps = sign * 3. * BETA * end * (-0.55_f64).mul_add(end, 1.1);
            for (d, s, current) in [(drain, 0., amps), (0., drain, -amps)] {
                let v = [d, gate, s, -0.8].map(|x| x * sign);
                let bias = m.channel_at([v[1] - v[2], v[0] - v[2], v[3] - v[2]])?;
                assert_eq!(bias.reverse, d < s);
                close(bias.von, sign * 1.192);
                close(bias.current, current);
                if gate > 1.192 {
                    close(bias.vdsat, sign);
                }
                let op = fixture(&m, v)?.op()?;
                close(op.current("M")?, current);
                let terminal = op.mos_currents("M")?;
                for ((pin, measured), want) in ["D", "G", "S", "B"]
                    .into_iter()
                    .zip(terminal)
                    .zip([current, 0., -current, 0.])
                {
                    close(measured, want);
                    close(op.current(pin)?, -want);
                }
            }
        }
    }
    Ok(())
}

#[test]
fn gate_dependent_mobility_and_source_feedback_set_loaded_gain() -> Result<(), Error> {
    let mut m = Mos3Model {
        theta: 0.25,
        ..model()
    };
    m.common.rd = Some(100.);
    m.common.rs = Some(200.);
    // Choose external biases for VGS=2 and VDS=0.25 after the drops.
    // The channel mobility factor is 1/(1+theta) = 0.8.
    let amps = BETA * 0.8 * 0.25 * (1. - 0.125);
    let net = Circuit::new([
        ("V", "rail", "0", Voltage(amps.mul_add(1300., 0.25))),
        ("G", "g", "0", Voltage(amps.mul_add(200., 2.))),
        ("R", "rail", "out", Resistor(1000.)),
        ("M", "out", "0", Mos3("g", "0", m)),
    ])?;
    let op = net.op()?;
    close(op.voltage("out")?, amps.mul_add(300., 0.25));
    close(op.current("M")?, amps);
    // Differentiate the mobility denominator as well as the overdrive.
    let gm = 0.8 * (-0.25_f64).mul_add(amps, BETA * 0.25);
    let gds = BETA * 0.8 * 0.75;
    let feedback = gds.mul_add(1300., gm.mul_add(200., 1.));
    close(
        net.ac(1., &[("G", C::ONE)])?.voltage("out")?.re,
        -1000. * gm / feedback,
    );
    Ok(())
}

#[test]
fn drain_feedback_and_edge_charge_change_threshold_and_pinch_off() -> Result<(), Error> {
    // Set eta for a 50 mV threshold reduction per volt at the drain.
    let m = Mos3Model {
        delta: 2.,
        eta: 0.05 * COX * LENGTH.powi(3) / 8.15e-22,
        ..model()
    };
    let edge = std::f64::consts::PI * 3. * 25e-9 / WIDTH;
    for drain in [1.5, 2.5] {
        let threshold = edge.mul_add(0.64 + 0.36, (-0.05_f64).mul_add(drain, 1.));
        let drive = 2. - threshold;
        let sat = drive / (1. + edge);
        let point = m.channel_at([2., drain, -0.36])?;
        close(point.von, threshold);
        close(point.vdsat, sat);
        close(point.current, 0.5 * BETA * drive * sat);
        close(point.gm, BETA * sat);
        close(point.gds, BETA * sat * 0.05);
        close(point.gmb, BETA * sat * edge);
    }
    Ok(())
}

#[test]
fn surface_states_set_weak_inversion_swing_and_zero_bias_conductance() -> Result<(), Error> {
    let mut m = Mos3Model {
        nfs: 1.3e11,
        ..model()
    };
    m.common.gamma = 0.48;
    m.common.geometry.multiplier = 3.;
    // Depletion contributes gamma/(2 sqrt(phi - VBS)) = 0.2.
    let swing = 1.380_649e-23 * 300.15 / Q * (1.2 + Q * 1e4 * m.nfs / COX);
    let onset = 1.192 + swing;
    for steps in [0.25_f64, 2., 5.] {
        let gate = (-steps).mul_add(swing, onset);
        let scale = 3. * BETA * (-steps).exp();
        let zero = m.channel_at([gate, 0., -0.8])?;
        close(zero.current, 0.);
        close(zero.gds, scale * swing);
        let point = m.channel_at([gate, 1., -0.8])?;
        close(point.von, onset);
        close(point.vdsat, swing / 1.1);
        let gm = 0.5 * scale * swing / 1.1;
        close(point.current, gm * swing);
        close(point.gm, gm);
    }
    Ok(())
}

#[test]
fn polynomial_depletion_geometry_reduces_the_body_effect() -> Result<(), Error> {
    // Choose the substrate density so the depletion width equals XJ
    // at VBS=0. The polynomial argument is one and its projection is sqrt(3)/2.
    let nsub = 2. * 11.7 * EPSILON / (Q * 1e6 * (0.3e-6_f64).powi(2));
    let mut m = Mos3Model {
        xj: 0.24e-6,
        nsub,
        ..model()
    };
    m.common.gamma = 0.4;
    let bend = 0.063_135_3 + 0.801_329_2 - 0.011_107_77;
    let span = m.xj.mul_add(bend, m.common.ld);
    let loss = (0.5 * 3_f64.sqrt()).mul_add(span, -m.common.ld);
    let gamma = 0.4 * (1. - loss / LENGTH);
    let gate = 2.;
    let bias = m.channel_at([gate, 0.25, 0.])?;
    let threshold = 0.8_f64.mul_add(gamma - 0.4, 1.);
    let factor = 1. + gamma / 3.2;
    close(bias.von, threshold);
    close(bias.vdsat, (gate - threshold) / factor);
    close(
        bias.current,
        0.25 * BETA * (-0.125_f64).mul_add(factor, gate - threshold),
    );
    Ok(())
}

#[test]
fn shortening_variants_meet_the_punch_through_continuation() -> Result<(), Error> {
    // 1 V pinch-off. Set kappa*alpha/L² to 0.01 per volt so the
    // uncorrected depleted fraction reaches 1/2 at 26 V.
    let kappa = 0.2;
    let nsub = kappa * 2. * 11.7 * EPSILON / (Q * 1e6 * LENGTH.powi(2) * 0.01);
    for (ngspice, bad_mos) in [(false, false), (true, true), (true, false)] {
        let m = Mos3Model {
            ngspice,
            bad_mos,
            nsub,
            kappa,
            ..model()
        };
        for vd in [0.5_f64, 1., 2., 26., 37.] {
            let fraction = if ngspice && !bad_mos {
                if vd <= 1. {
                    0.1 * vd.powi(4) / 8_f64.sqrt()
                } else {
                    0.1 * (vd - 0.875).sqrt()
                }
            } else {
                0.1 * (vd - 1.).max(0.).sqrt()
            };
            let gain = if fraction <= 0.5 {
                1. / (1. - fraction)
            } else {
                4. * fraction
            };
            let end = vd.min(1.);
            let amps = BETA * end * (-0.5_f64).mul_add(end, 1.) * gain;
            close(m.channel_at([2., vd, 0.])?.current, amps);
        }
    }
    Ok(())
}

#[test]
fn velocity_limit_and_peak_field_select_the_saturated_length() -> Result<(), Error> {
    // At 3 V overdrive and VMAX*L/mobility=4 V the hypotenuse is
    // 5 V, giving VDSAT = 3 + 4 - 5 = 2 V. Drain velocity factor is
    // 2/3 and the peak-field conductance is Id * (1 - 2/3) / 4.
    for bad_mos in [false, true] {
        let m = Mos3Model {
            vmax: 120e3,
            nsub: 1e16,
            kappa: 0.35,
            bad_mos,
            ..model()
        };
        let bias = m.channel_at([4., 5., 0.])?;
        close(bias.vdsat, 2.);
        let field = 12. / LENGTH * if bad_mos { 1. } else { m.kappa };
        let alpha = 2. * 11.7 * EPSILON / (Q * 1e22);
        let half = 0.5 * field * alpha;
        let loss = half.mul_add(half, 3. * m.kappa * alpha).sqrt() - half;
        close(bias.current, BETA * 4. * (2. / 3.) / (1. - loss / LENGTH));
    }
    Ok(())
}

#[test]
fn ac_terminal_matrix_matches_independent_voltage_perturbations() -> Result<(), Error> {
    for (channel, sign) in BOTH {
        let mut m = Mos3Model {
            eta: 0.15,
            theta: 0.2,
            kappa: 0.35,
            delta: 2.,
            nsub: 1.5e16,
            nfs: 1.3e11,
            xj: 0.3e-6,
            ..model()
        };
        m.common.channel = channel;
        m.common.vto = sign;
        m.common.gamma = 0.45;
        // Weak inversion, triode, velocity saturation, forward body
        // extension and both branches of the ngspice length correction.
        for (gate, drain, body, speed, ngspice) in [
            (0.95, 1., -0.3, 6e4, false),
            (2.5, 0.3, -0.3, 6e4, false),
            (2.5, 3., -0.3, 6e4, false),
            (2.5, 0.05, 0.15, 6e4, true),
            (2.5, 0.7, -0.3, 0., true),
            (2.5, 3., -0.3, 0., true),
        ] {
            m.vmax = speed;
            m.ngspice = ngspice;
            for (d, s) in [(drain, 0.), (0., drain)] {
                let v = [d, gate, s, body].map(|x| sign * x);
                let net = fixture(&m, v)?;
                let bias = m.channel_at([v[1] - v[2], v[0] - v[2], v[3] - v[2]])?;
                let gs = -(bias.gds + bias.gm + bias.gmb);
                for (i, pin) in ["D", "G", "S", "B"].into_iter().enumerate() {
                    let h = 2e-6;
                    let sample = |dv: f64| {
                        let mut shifted = v;
                        shifted[i] += dv;
                        fixture(&m, shifted)?.op()?.mos_currents("M")
                    };
                    let upper = sample(h)?;
                    let lower = sample(-h)?;
                    let ac = net.ac(1e3, &[(pin, C::ONE)])?.mos_currents("M")?;
                    close(ac[0].re, [bias.gds, bias.gm, gs, bias.gmb][i]);
                    for j in 0..4 {
                        let slope = (upper[j] - lower[j]) / (2. * h);
                        assert!(
                            (ac[j].re - slope).abs() < 2e-6_f64.mul_add(slope.abs(), 5e-14),
                            "bias {v:?} {pin} -> terminal {j}, AC {:?} vs DC {slope:e}",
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
fn velocity_limited_meyer_partition_drives_ac_and_local_charge_history() -> Result<(), Error> {
    let m = Mos3Model {
        vmax: 120e3,
        ..model()
    };
    // VDS=1 V is halfway to velocity-limited saturation at VGS=4.
    // The Meyer partition uses x = 1/(2 - 1/2) = 2/3.
    let oxide = COX * WIDTH * LENGTH;
    let cgs = oxide * (2. / 3.) * (8. / 9.);
    let cgd = oxide * (2. / 3.) * (5. / 9.);
    let mut child = Definition::new(["in", "out", "return"]);
    child.add("M", "out", "return", Mos3("in", "return", m));
    let mut root = Definition::new([]);
    root.instance("X", &child, ["gate", "drain", "0"], []);
    root.add("G", "gate", "0", Voltage(4.));
    root.add("D", "drain", "0", Voltage(1.));
    let flat = root.expand()?;
    let name = flat.component(&["X", "M"])?;
    let circuit = flat.circuit_with_local_solvers(&[&["X"]])?;
    let freq = 1e8;
    let omega = std::f64::consts::TAU * freq;
    let ac = circuit.ac(freq, &[("G", C::ONE)])?.mos_currents(name)?;
    close(ac[0].im, -omega * cgd);
    close(ac[1].im, omega * (cgs + cgd));
    close(ac[2].im, -omega * cgs);

    // From VGS=-1 V all initial oxide charge couples to bulk.
    // Average each initial and final gate capacitance across the step.
    let mut run = circuit.transient(Integration::BackwardEuler)?;
    run.set_mos_ic(name, -1., 1., 0.)?;
    let dt = 1e-9;
    let point = run.step(dt, &[])?;
    let amps = BETA * (3. - 0.5) / 1.25;
    let scale = 0.5 * 5. / dt;
    let gate = scale * (oxide + cgs + cgd);
    let expected = [
        (-scale).mul_add(cgd, amps),
        gate,
        (-scale).mul_add(cgs, -amps),
        -scale * oxide,
    ];
    for (measured, want) in point.mos_currents(name)?.into_iter().zip(expected) {
        close(measured, want);
    }
    close(point.current("G")?, -gate);
    close(run.step(2. * dt, &[])?.mos_currents(name)?[1], 0.);
    Ok(())
}

#[test]
fn reverse_body_current_and_ac_slope_follow_the_selected_version() -> Result<(), Error> {
    let vt = 1.380_649e-23 * 300.15 / Q;
    for (channel, sign) in BOTH {
        for ngspice in [false, true] {
            let mut m = Mos3Model { ngspice, ..model() };
            m.common.channel = channel;
            m.common.vto = sign;
            m.common.saturation_current = 1e-9;
            m.common.junction_shunt = 3e-10;
            m.common.js = 100.;
            m.common.geometry.multiplier = 2.;
            for (areas, saturation) in [([1e-12, 0.], 2e-9), ([1e-12, 2e-12], 2e-10)] {
                m.common.geometry.area = areas;
                for drop in [1_f64, 3., 9.] {
                    // The gate is low and the source and bulk are tied.
                    // Only the reverse-biased drain junction conducts.
                    let voltage = drop * vt;
                    let c = fixture(&m, [sign * voltage, 0., 0., 0.])?;
                    let (current, slope) = if !ngspice {
                        (drop, 1.)
                    } else if drop <= 3. {
                        (-(-drop).exp_m1(), (-drop).exp())
                    } else {
                        let residual = (-3_f64).exp() * (3. / drop).powi(3);
                        (1. - residual, 3. * residual / drop)
                    };
                    let shunt = m.common.junction_shunt;
                    let [drain, _, source, bulk] = c.op()?.mos_currents("M")?;
                    close(drain, sign * current.mul_add(saturation, shunt * voltage));
                    close(source, 0.);
                    close(bulk, -drain);
                    let ac = c.ac(1000., &[("D", C::ONE)])?.mos_currents("M")?;
                    close(ac[0].re, slope.mul_add(saturation / vt, shunt));
                    close(ac[3].re, -ac[0].re);
                }
            }
        }
    }
    Ok(())
}

#[test]
fn spice_sharp_flicker_uses_total_current_and_single_channel_area() -> Result<(), Error> {
    let mut m = Mos3Model {
        theta: 0.25,
        ..model()
    };
    m.common.geometry.multiplier = 3.;
    m.common.flicker_coefficient = 1e-27;
    m.common.flicker_exponent = 1.5;
    // At unit overdrive, Id = M beta / (2 * 1.25). Its gate slope
    // includes the derivative of the mobility factor.
    let amps = 3. * BETA / 2.5;
    let gm = amps * (2. - 0.25 / 1.25);
    let thermal = 4. * 1.380_649e-23 * 300.15 * (2. / 3.) * gm;
    let area = WIDTH * LENGTH;
    for law in [None, Some(Mos1Flicker::Area)] {
        m.common.flicker_law = law;
        let net = Circuit::new([
            ("V", "rail", "0", Voltage(5.)),
            ("G", "g", "0", Voltage(2.)),
            ("R", "rail", "out", Resistor(1000.)),
            ("I", "0", "out", Current(0.)),
            ("M", "out", "0", Mos3("g", "0", m)),
        ])?;
        let flicker = if law.is_none() {
            1e-27 * amps.powf(1.5) / (area * COX * COX)
        } else {
            3. * 1e-27 * (amps / 3.).powf(1.5) / (area * COX)
        };
        let sweep = net.noise("I", "out", "0")?;
        for hz in [1., 1e4, 1e8] {
            let p = sweep.at(hz)?;
            for (kind, want) in [
                (NoiseKind::Channel, thermal),
                (NoiseKind::Flicker, flicker / hz),
            ] {
                let term = p
                    .contributions
                    .iter()
                    .find(|r| r.kind == kind)
                    .ok_or(Error::NonFinite)?;
                let power = (term.density / p.gain.norm()).powi(2);
                assert!(
                    (power / want - 1.).abs() < 1e-9,
                    "{kind:?} {power:e} vs {want:e}"
                );
            }
        }
    }
    Ok(())
}
