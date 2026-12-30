//! Total base charge at a collector step, including the first subsequent Euler interval.
#[path = "parallel_charge/collector.rs"]
mod collector;

use tiara_spice::{
    BipolarDynamics, BipolarModel, Circuit,
    Element::{Bipolar, Capacitor, DistributedLine, Voltage},
    Error, Integration, Polarity, Rlgc,
};

const VT: f64 = 1.380_649e-23 * 300.15 / 1.602_176_634e-19;
fn q(v: f64, c: f64, x: f64) -> f64 {
    1e-25 * (v / VT).exp_m1() * x.mul_add(((v - c) / 1.44).exp(), 1.)
}

#[test]
fn shared_base_charge_and_current_are_independent_of_card_order() -> Result<(), Error> {
    for (polarity, s) in [(Polarity::Npn, 1.), (Polarity::Pnp, -1.)] {
        for cap in [true, false] {
            for reversed in [false, true] {
                let model = BipolarModel {
                    polarity,
                    ..BipolarModel::default()
                };
                let mut parts = [
                    ("V", "in", "0", Voltage(s * 0.6)),
                    (
                        "line",
                        "in",
                        "0",
                        DistributedLine(
                            ["b", "0"],
                            Rlgc {
                                length: 1.,
                                inductance: 250e-9,
                                capacitance: 100e-12,
                                resistance: 50.,
                                conductance: 0.,
                            },
                        ),
                    ),
                    ("Vc", "c", "0", Voltage(s)),
                    ("Q1", "c", "0", Bipolar("b", model)),
                    if cap {
                        if reversed {
                            ("Cx", "0", "b", Capacitor(1e-13))
                        } else {
                            ("Cx", "b", "0", Capacitor(1e-13))
                        }
                    } else {
                        ("Q2", "c", "0", Bipolar("b", model))
                    },
                ];
                if reversed {
                    parts.swap(3, 4);
                }
                let mut c = Circuit::new(parts)?.with_bipolar_dynamics(
                    "Q1",
                    BipolarDynamics {
                        tf: 1e-9,
                        xtf: 2.,
                        vtf: 1.,
                        ..Default::default()
                    },
                )?;
                if !cap {
                    c = c.with_bipolar_dynamics(
                        "Q2",
                        BipolarDynamics {
                            tf: 1e-9,
                            ..Default::default()
                        },
                    )?;
                }
                let mut run = c.transient(Integration::Gear(2))?;
                let initial = s * c.op()?.voltage("b")?;
                let drive = [("Vc", 2. * s)];
                let front = run.settle_lines(&drive)?;
                let after = s * front.voltage("b")?;
                let other = |b| if cap { 1e-13 * b } else { q(b, 2., 0.) };
                let delta = q(after, 2., 2.) - q(initial, 1., 2.);
                assert!(
                    delta < -1e-16 && (delta + other(after) - other(initial)).abs() < 1e-25,
                    "{initial} {after} {delta}"
                );
                let peer = if cap {
                    front.current("Cx")? * if reversed { -1. } else { 1. }
                } else {
                    front.bipolar_currents("Q2")?[1]
                };
                assert!(
                    (front.bipolar_currents("Q1")?[1] + peer + front.line_currents("line")?[1])
                        .abs()
                        < 1e-12
                );
                let dt = 1e-12;
                let next = run.step(dt, &drive)?;
                let later = s * next.voltage("b")?;
                if cap {
                    let actual = next.current("Cx")? * if reversed { -s } else { s };
                    assert!((actual - (other(later) - other(after)) / dt).abs() < 1e-10);
                }
                let current = next.bipolar_currents("Q1")?[1] * s;
                let dc =
                    1e-18_f64.mul_add((later / VT).exp_m1(), 1e-16 * ((later - 2.) / VT).exp_m1());
                assert!(
                    (current - dc - (q(later, 2., 2.) - q(after, 2., 2.)) / dt).abs() < 1e-10,
                    "{current} {dc}"
                );
            }
        }
    }
    Ok(())
}

#[test]
fn diode_current_includes_conduction_and_the_shared_voltage_derivative() -> Result<(), Error> {
    use tiara_spice::{DiodeModel, Element::Diode};
    let cable = Rlgc {
        length: 1.,
        inductance: 250e-9,
        capacitance: 100e-12,
        resistance: 50.,
        conductance: 0.,
    };
    for (polarity, s, p, n) in [
        (Polarity::Npn, 1., "b", "0"),
        (Polarity::Pnp, -1., "0", "b"),
    ] {
        for rs in [0., 50.] {
            let diode = DiodeModel {
                resistance: rs,
                capacitance: 1e-11,
                transit_time: 1e-9,
                ..Default::default()
            };
            let c = Circuit::new([
                ("V", "in", "0", Voltage(s * 0.6)),
                ("line", "in", "0", DistributedLine(["b", "0"], cable)),
                ("Vc", "c", "0", Voltage(s)),
                ("D", p, n, Diode(diode)),
                (
                    "Q",
                    "c",
                    "0",
                    Bipolar(
                        "b",
                        BipolarModel {
                            polarity,
                            ..Default::default()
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
                    ..Default::default()
                },
            )?;
            let mut run = c.transient(Integration::Trapezoidal)?;
            let dc = c.op()?;
            let left = s * dc.voltage("b")?;
            let drive = [("Vc", 2. * s)];
            let right = run.settle_lines(&drive)?;
            let base = s * right.voltage("b")?;
            let id = right.current("D")?;
            let u = (-rs).mul_add(dc.current("D")?, left);
            let v = (-rs).mul_add(id, base);
            let stored = |b| diode.junction(b).map(|j| j.charge);
            let total = q(left, 1., 2.) + stored(u)?;
            assert!((q(base, 2., 2.) + stored(v)? - total).abs() < 1e-25);
            if rs > 0. {
                assert!((v - u).abs() < 1e-11);
            } else {
                // Both derivatives include the change of Vbc with Vbe
                // along the newly fixed collector rail.
                let h = 1e-6;
                let cb = (q(base + h, 2., 2.) - q(base - h, 2., 2.)) / (2. * h);
                let cd = (stored(v + h)? - stored(v - h)?) / (2. * h);
                let ib =
                    1e-18_f64.mul_add((base / VT).exp_m1(), 1e-16 * ((base - 2.) / VT).exp_m1());
                let conduction = diode.junction(v)?.current;
                let rate =
                    ((-s).mul_add(right.line_currents("line")?[1], -ib) - conduction) / (cb + cd);
                assert!((id - cd.mul_add(rate, conduction)).abs() < 3e-12);
            }
            let dt = 1e-12;
            let next = run.step(dt, &drive)?;
            let current = next.current("D")?;
            let voltage = (-rs).mul_add(current, s * next.voltage("b")?);
            let j = diode.junction(voltage)?;
            assert!((current - j.current - (j.charge - stored(v)?) / dt).abs() < 1e-10);
        }
    }
    Ok(())
}
