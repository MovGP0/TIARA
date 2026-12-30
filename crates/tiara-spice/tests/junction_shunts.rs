//! A numerical conductance can carry terminal current but cannot store charge.
use tiara_spice::{
    BipolarDynamics, BipolarModel, Channel, Circuit, Complex64, DiodeModel,
    Element::{Bipolar, Jfet, Mos1, Voltage},
    Error, JfetModel, Mos1Model, Polarity,
};

const IS: f64 = 1e-18;
const VT: f64 = 1.380_649e-23 * 300.15 / 1.602_176_634e-19;
const G: f64 = 1e-12;
const TAU: f64 = 1e-8;

fn relative(actual: f64, expected: f64) {
    assert!(
        (actual / expected - 1.).abs() < 1e-8,
        "{actual:e} expected {expected:e}"
    );
}

#[test]
fn diode_transit_charge_excludes_parallel_shunt() -> Result<(), Error> {
    let model = DiodeModel {
        saturation_current: IS,
        transit_time: TAU,
        ..DiodeModel::default()
    };
    for v in [-1., 0., 0.2] {
        let j = model.junction(v)?;
        let physical = IS * (v / VT).exp_m1();
        let slope = IS / VT * (v / VT).exp();
        if v != 0. {
            relative(j.current, G.mul_add(v, physical));
            relative(j.charge, TAU * physical);
        }
        relative(j.conductance, slope + G);
        relative(j.capacitance, TAU * slope);
    }
    Ok(())
}

#[test]
fn collector_shunt_returns_to_base_without_emitter_current_or_diffusion() -> Result<(), Error> {
    for (polarity, s) in [(Polarity::Npn, 1.), (Polarity::Pnp, -1.)] {
        let model = BipolarModel {
            polarity,
            saturation_current: IS,
            forward_beta: 100.,
            reverse_beta: 2.,
            ..BipolarModel::default()
        };
        let circuit = Circuit::new([
            ("VC", "c", "0", Voltage(s)),
            ("VB", "b", "0", Voltage(0.)),
            ("VE", "e", "0", Voltage(0.)),
            ("Q", "c", "e", Bipolar("b", model)),
        ])?
        .with_bipolar_dynamics(
            "Q",
            BipolarDynamics {
                tf: 1e-9,
                tr: TAU,
                ..BipolarDynamics::default()
            },
        )?;
        let point = circuit.op()?;
        let reverse = IS * (-1. / VT).exp_m1();
        let expected = [
            1.5_f64.mul_add(-reverse, G),
            0.5_f64.mul_add(reverse, -G),
            reverse,
        ];
        for ((current, want), source) in point
            .bipolar_currents("Q")?
            .into_iter()
            .zip(expected)
            .zip(["VC", "VB", "VE"])
        {
            relative(current, s * want);
            relative(-point.current(source)?, s * want);
        }
        let hz = 1e9;
        let ac = circuit.ac(hz, &[("VC", Complex64::ONE)])?;
        let [ic, ib, ie] = ac.bipolar_currents("Q")?;
        let slope = IS / VT * (-1. / VT).exp();
        relative(ic.re, 1.5_f64.mul_add(slope, G));
        relative(ib.re, 0.5_f64.mul_add(-slope, -G));
        assert!(ie.re.abs() < 1e-26);
        let imag = std::f64::consts::TAU * hz * TAU * slope;
        relative(ic.im, imag);
        relative(ib.im, -imag);
    }
    Ok(())
}

#[test]
fn varying_shunt_only_adds_linear_terminal_currents_under_high_injection() -> Result<(), Error> {
    let test = |junction_shunt| BipolarModel {
        junction_shunt,
        saturation_current: 1e-14,
        forward_knee: Some(1e-4),
        reverse_knee: Some(3e-4),
        forward_early: Some(50.),
        reverse_early: Some(35.),
        ..BipolarModel::default()
    };
    assert!(!test(-G).valid() && !test(f64::NAN).valid() && !test(f64::INFINITY).valid());
    let run = |shunt| -> Result<_, Error> {
        let c = Circuit::new([
            ("VC", "c", "0", Voltage(1.)),
            ("VB", "b", "0", Voltage(0.65)),
            ("Q", "c", "0", Bipolar("b", test(shunt))),
        ])?
        .with_bipolar_dynamics(
            "Q",
            BipolarDynamics {
                tf: 1e-9,
                tr: TAU,
                xtf: 0.4,
                itf: 5e-5,
                vtf: 2.,
                ..BipolarDynamics::default()
            },
        )?;
        Ok((
            c.op()?.bipolar_currents("Q")?,
            c.ac(1e7, &[("VB", Complex64::ONE)])?
                .bipolar_currents("Q")?,
        ))
    };
    let g = 1e-4;
    let (dc, ac) = run(0.)?;
    let (loaded, signal) = run(g)?;
    for (i, (drop, slope)) in [(0.35, -1.), (0.3, 2.), (-0.65, -1.)]
        .into_iter()
        .enumerate()
    {
        relative(loaded[i] - dc[i], g * drop);
        relative(signal[i].re - ac[i].re, g * slope);
        assert!((signal[i].im - ac[i].im).abs() < 1e-16);
    }
    Ok(())
}

#[test]
fn shunts_are_nonnegative_and_do_not_create_diode_diffusion_charge() -> Result<(), Error> {
    for junction_shunt in [-G, f64::NAN, f64::INFINITY] {
        assert!(
            !DiodeModel {
                junction_shunt,
                ..DiodeModel::default()
            }
            .valid()
        );
        assert!(
            !JfetModel {
                junction_shunt,
                ..JfetModel::default()
            }
            .valid()
        );
        assert!(
            !Mos1Model {
                junction_shunt,
                ..Mos1Model::default()
            }
            .valid()
        );
    }
    for junction_shunt in [0., G, 1e-4] {
        let d = DiodeModel {
            junction_shunt,
            transit_time: TAU,
            saturation_current: IS,
            ..DiodeModel::default()
        };
        for v in [-1., 0., 0.3] {
            let state = d.junction(v)?;
            let h = 1e-6;
            let slope = (d.junction(v + h)?.current - d.junction(v - h)?.current) / (2. * h);
            relative(
                state.conductance,
                (IS / VT).mul_add((v / VT).exp(), junction_shunt),
            );
            // At deep reverse bias the derivative of transport alone is below
            // the resolution of a current difference.
            if v >= 0. || junction_shunt > 0. {
                relative(slope, state.conductance);
            }
            relative(state.capacitance, TAU * IS / VT * (v / VT).exp());
            if v == 0. {
                assert_eq!((state.current, state.charge), (0., 0.));
            } else {
                relative(state.charge, TAU * IS * (v / VT).exp_m1());
                relative(
                    state.current,
                    junction_shunt.mul_add(v, IS * (v / VT).exp_m1()),
                );
            }
        }
    }
    Ok(())
}

#[test]
fn gate_and_body_shunts_connect_to_both_ends_without_changing_channel_or_charge()
-> Result<(), Error> {
    // Drive both junctions through their common terminal. Varying the shunt
    // must not change any AC imaginary component at the same operating point.
    let g = 1e-4;
    for (channel, sign) in [(Channel::N, 1.), (Channel::P, -1.)] {
        for (vd, vx) in [(0.4, -0.2), (0., 0.), (-0.05, 0.12)] {
            let run = |junction_shunt| -> Result<_, Error> {
                let jfet = JfetModel {
                    channel,
                    junction_shunt,
                    cgs: 2e-12,
                    cgd: 1e-12,
                    ..JfetModel::default()
                };
                let mos = Mos1Model {
                    channel,
                    junction_shunt,
                    geometry: tiara_spice::Mos1Geometry {
                        multiplier: 4.,
                        ..tiara_spice::Mos1Geometry::default()
                    },
                    ..Mos1Model::default()
                };
                let circuit = Circuit::new([
                    ("VD", "d", "0", Voltage(sign * vd)),
                    ("VX", "x", "0", Voltage(sign * vx)),
                    ("VG", "g", "0", Voltage(sign)),
                    ("J", "d", "0", Jfet("x", jfet)),
                    ("M", "d", "0", Mos1("g", "x", mos)),
                ])?;
                let dc = circuit.op()?;
                let ac = circuit.ac(1e6, &[("VX", Complex64::ONE)])?;
                let [d, _, s, b] = dc.mos1_currents("M")?;
                let [ad, ag, asrc, ab] = ac.mos1_currents("M")?;
                assert_eq!(ag, Complex64::ZERO);
                Ok([
                    (dc.jfet_currents("J")?, ac.jfet_currents("J")?),
                    ([d, b, s], [ad, ab, asrc]),
                ])
            };
            for ((before, ac), (after, loaded)) in run(0.)?.into_iter().zip(run(g)?) {
                for (i, (drop, slope)) in [(vd - vx, -1.), (2_f64.mul_add(vx, -vd), 2.), (-vx, -1.)]
                    .into_iter()
                    .enumerate()
                {
                    assert!(((sign * g).mul_add(-drop, after[i] - before[i])).abs() < 1e-16);
                    relative(loaded[i].re - ac[i].re, g * slope);
                    assert!((loaded[i].im - ac[i].im).abs() < 1e-16);
                }
            }
        }
    }
    Ok(())
}
