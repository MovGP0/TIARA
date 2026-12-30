//! TIARA-klgf.25.3 and .5. Check signed charge, AC derivatives and startup.
use tiara_spice::{
    Channel, Circuit, Complex64 as C,
    Element::{Jfet, Voltage},
    Error, Integration, JfetModel,
};
const BOTH: [(Channel, f64); 2] = [(Channel::N, 1.), (Channel::P, -1.)];

fn fixture(model: JfetModel, d: f64, g: f64, s: f64) -> Result<Circuit<'static>, Error> {
    Circuit::new([
        ("D", "d", "0", Voltage(d)),
        ("G", "g", "0", Voltage(g)),
        ("S", "s", "0", Voltage(s)),
        ("J", "d", "s", Jfet("g", model)),
    ])
}
fn close(got: f64, want: f64) {
    assert!(
        (got - want).abs() < 2e-9_f64.mul_add(want.abs(), 1e-14),
        "{got:e} expected {want:e}"
    );
}

#[test]
fn gate_admittance_tracks_physical_junctions_even_in_reverse() -> Result<(), Error> {
    let hz = 1e6;
    let omega = std::f64::consts::TAU * hz;
    for (channel, sign) in BOTH {
        let m = JfetModel {
            channel,
            cgs: 2e-12,
            cgd: 1e-12,
            lambda: 0.02,
            ..JfetModel::default()
        };
        for (d, s) in [(5., 0.), (0., 5.)] {
            let net = fixture(m, d * sign, -sign, s * sign)?;
            let cgs = m.cgs / (2. + s).sqrt();
            let cgd = m.cgd / (2. + d).sqrt();
            let [id, ig, is] = net.ac(hz, &[("G", C::ONE)])?.jfet_currents("J")?;
            close(ig.im, omega * (cgs + cgd));
            close(id.im, -omega * cgd);
            close(is.im, -omega * cgs);
            let [id, ig, is] = net.ac(hz, &[("D", C::ONE)])?.jfet_currents("J")?;
            close(ig.im, -omega * cgd);
            close(id.im, omega * cgd);
            close(is.im, 0.);
        }
    }
    Ok(())
}

#[test]
fn ac_transconductance_and_drain_slope_follow_dc_perturbations() -> Result<(), Error> {
    for (channel, sign) in BOTH {
        for b in [1., 0.6] {
            let m = JfetModel {
                channel,
                b,
                lambda: 0.02,
                rd: 75.,
                rs: 90.,
                ..JfetModel::default()
            };
            for (d, s) in [(5., 0.), (0., 5.), (0.5, 0.), (0., 0.5)] {
                let net = fixture(m, d * sign, -sign, s * sign)?;
                for (port, bias) in [("G", -sign), ("D", d * sign)] {
                    let delta = 1e-5;
                    let up = net.op_with(&[(port, bias + delta)])?.current("J")?;
                    let down = net.op_with(&[(port, bias - delta)])?.current("J")?;
                    let slope = (up - down) / (2. * delta);
                    let ac = net.ac(1e4, &[(port, C::ONE)])?.current("J")?;
                    assert!((slope - ac.re).abs() < 2e-12);
                }
            }
        }
    }
    Ok(())
}

#[test]
fn held_gate_bias_has_no_spurious_startup_charge() -> Result<(), Error> {
    for (channel, sign) in BOTH {
        for (cgs, cgd) in [(0., 1e-12), (1e-12, 0.), (2e-12, 1e-12)] {
            let m = JfetModel {
                channel,
                cgs,
                cgd,
                ..JfetModel::default()
            };
            for (g, d) in [(-1., 2.), (0., 2.), (0.2, 0.1), (0.55, 0.)] {
                let net = fixture(m, sign * d, sign * g, 0.)?;
                let dc = net.op()?.jfet_currents("J")?;
                for dt in [1e-12, 1e-9, 1e-6] {
                    let mut run = net.transient(Integration::BackwardEuler)?;
                    let first = run.step(dt, &[])?.jfet_currents("J")?;
                    for (got, want) in first.into_iter().zip(dc) {
                        assert!((got - want).abs() < 2e-14, "{got} != {want}");
                    }
                }
            }
        }
    }
    Ok(())
}

fn q(v: f64, c: f64) -> f64 {
    let low = v.min(0.5);
    let root = (1. - low).sqrt();
    let extra = v - low;
    c * extra.mul_add(extra.mul_add(0.5, 1.) / root, 2. * (1. - root))
}

#[test]
fn charge_steps_include_both_gates_knee_restart_and_retry() -> Result<(), Error> {
    for (channel, sign) in BOTH {
        let m = JfetModel {
            channel,
            cgs: 2e-12,
            cgd: 1e-12,
            ..JfetModel::default()
        };
        let net = fixture(m, 2. * sign, -sign, 0.)?;
        for method in [Integration::BackwardEuler, Integration::Trapezoidal] {
            let mut run = net.transient_with_ic(method, &[])?;
            run.set_jfet_ic("J", -sign, 2. * sign)?;
            let mut charge = [q(-1., m.cgs), q(-3., m.cgd)];
            let mut derivative = [0., 0.];
            let mut previous = 0.;
            for (time, g, d) in [
                (1e-9, -1., 4.),
                (2e-9, 0.55, 0.),
                (5e-9, 0.2, 1.),
                (6e-9, 0., 0.),
            ] {
                let restart = time > 4e-9 && time < 6e-9;
                if restart {
                    run.restart();
                }
                let sources = [("D", d * sign), ("G", g * sign)];
                let dc = net.op_with(&sources)?.jfet_currents("J")?;
                let mut copy = run.clone();
                assert!(run.step(time, &[("J", 1.)]).is_err());
                let point = run.step(time, &sources)?;
                assert_eq!(point, copy.step(time, &sources)?);
                assert!(run.set_jfet_ic("J", 0., 0.).is_err());
                let [id, ig, is] = point.jfet_currents("J")?;
                let charges = [q(g, m.cgs), q(g - d, m.cgd)];
                for i in 0..2 {
                    let avg = (charges[i] - charge[i]) / (time - previous);
                    derivative[i] =
                        if previous > 0. && method == Integration::Trapezoidal && !restart {
                            2_f64.mul_add(avg, -derivative[i])
                        } else {
                            avg
                        };
                }
                close(id - dc[0], -sign * derivative[1]);
                close(ig - dc[1], sign * (derivative[0] + derivative[1]));
                close(is - dc[2], -sign * derivative[0]);
                close(id + ig + is, 0.);
                previous = time;
                charge = charges;
            }
        }
    }
    Ok(())
}

#[test]
fn reject_invalid_charge_and_initial_conditions() -> Result<(), Error> {
    let base = JfetModel::default();
    for m in [
        JfetModel {
            cgs: -1e-12,
            ..base
        },
        JfetModel {
            cgd: f64::NAN,
            ..base
        },
        JfetModel { fc: 0., ..base },
        JfetModel { fc: 1., ..base },
    ] {
        assert!(fixture(m, 2., 0., 0.).is_err());
    }
    let net = fixture(base, 2., 0., 0.)?;
    let mut run = net.transient_with_ic(Integration::Trapezoidal, &[])?;
    assert!(run.set_jfet_ic("J", f64::NAN, 0.).is_err());
    assert!(run.set_jfet_ic("G", 0., 0.).is_err());
    Ok(())
}

#[test]
fn signed_gate_charges_follow_the_integral_on_each_intrinsic_pin() -> Result<(), Error> {
    for (channel, sign) in BOTH {
        let model = JfetModel {
            channel,
            cgs: 2e-12,
            cgd: 1e-12,
            ..JfetModel::default()
        };
        for (gs, gd) in [(-1., -5.), (0., 0.4), (0.5, 0.6), (0.7, -1.)] {
            let [source, drain] = model.gate_charges(sign * gs, sign * gd)?;
            close(source / 1e-12, sign * q(gs, model.cgs) / 1e-12);
            close(drain / 1e-12, sign * q(gd, model.cgd) / 1e-12);
        }
        assert!(model.gate_charges(0., f64::INFINITY).is_err());
        assert!(JfetModel { pb: 0., ..model }.gate_charges(0., 0.).is_err());
    }
    Ok(())
}

#[test]
fn reverse_gate_slope_is_the_derivative_even_across_five_thermal_voltages() -> Result<(), Error> {
    const VT: f64 = 1.380_649e-23 * 300.15 / 1.602_176_634e-19;
    let delta = 1e-6;
    for (channel, sign) in BOTH {
        let model = JfetModel {
            channel,
            saturation_current: 1e-7,
            ..JfetModel::default()
        };
        for multiple in [-4.99, -5., -5.01, -8., -13.] {
            let bias = sign * multiple * VT;
            // Both junctions see the same bias. The channel cannot carry
            // common-mode gate current when source and drain are grounded.
            let net = fixture(model, 0., bias, 0.)?;
            let ac = net.ac(100., &[("G", C::ONE)])?.jfet_currents("J")?[1].re;
            let gate =
                |v| -> Result<f64, Error> { Ok(net.op_with(&[("G", v)])?.jfet_currents("J")?[1]) };
            let finite = (gate(bias + delta)? - gate(bias - delta)?) / (2. * delta);
            let slope = 2. * (model.saturation_current / VT).mul_add(multiple.exp(), 1e-12);
            assert!((ac / slope - 1.).abs() < 1e-10);
            assert!(
                (finite / slope - 1.).abs() < 2e-6,
                "bias {bias} measured {finite} predicted {slope}"
            );
        }
    }
    Ok(())
}
