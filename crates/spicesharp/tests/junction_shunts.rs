//! A numerical conductance can carry terminal current but cannot store charge.
use spicesharp::{
    BipolarDynamics, BipolarModel, Circuit, Complex64, DiodeModel,
    Element::{Bipolar, Voltage},
    Error, Polarity,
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
