//! Clamped junctions make the first tangent and exact solution independently known.
use tiara_spice::{
    BipolarModel, Circuit, DiodeModel,
    Element::{self, Bipolar, Diode, Jfet, Mos1, Resistor, Voltage},
    Error, JfetModel, Mos1Model, Tolerances,
};

const VT: f64 = 1.380_649e-23 * 300.15 / 1.602_176_634e-19;
const IS: f64 = 1e-6;

fn clamped(device: &Element<'static>, tolerances: Tolerances) -> Result<f64, Error> {
    let terminal = if matches!(device, Diode(_)) { "x" } else { "0" };
    let circuit = Circuit::new([
        ("V", "x", "0", Voltage(1e-3)),
        ("device", terminal, "0", *device),
    ])?
    .with_tolerances(tolerances)?;
    Ok(-circuit.op()?.current("V")?)
}

#[test]
fn each_family_checks_voltage_and_terminal_current_before_accepting_a_trial() -> Result<(), Error> {
    // Grounding both ends makes a pair of identical junctions in parallel.
    // BF=BR=1 makes the two base currents equal to the injection currents.
    let devices = [
        (
            Diode(DiodeModel {
                saturation_current: IS,
                junction_shunt: 0.,
                ..DiodeModel::default()
            }),
            1.,
        ),
        (
            Bipolar(
                "x",
                BipolarModel {
                    saturation_current: IS,
                    forward_beta: 1.,
                    reverse_beta: 1.,
                    junction_shunt: 0.,
                    ..BipolarModel::default()
                },
            ),
            2.,
        ),
        (
            Jfet(
                "x",
                JfetModel {
                    saturation_current: IS,
                    junction_shunt: 0.,
                    ..JfetModel::default()
                },
            ),
            2.,
        ),
        (
            Mos1(
                "0",
                "x",
                Mos1Model {
                    saturation_current: IS,
                    junction_shunt: 0.,
                    ..Mos1Model::default()
                },
            ),
            2.,
        ),
    ];
    for (device, count) in devices {
        let exponent = 1e-3 / VT;
        let tangent = count * IS * exponent;
        let exact = count * IS * exponent.exp_m1();
        let difference = exact - tangent;
        // Move each threshold across the known first-step error. If either
        // comparison fails the next tangent is at the imposed voltage.
        let loose = Tolerances {
            voltage: Some(1.01e-3),
            current: Some(difference * 1.01),
            relative: None,
        };
        let fractional = Tolerances {
            relative: Some(1.01 * difference / exact),
            current: Some(1e-18),
            ..loose
        };
        for tol in [loose, fractional] {
            let value = clamped(&device, tol)?;
            assert!(
                (value / tangent - 1.).abs() < 1e-12,
                "{device:?} {tol:?} {value:e}"
            );
            assert!((value - exact).abs() < difference * 1.01);
        }
        for tol in [
            Tolerances::default(),
            Tolerances {
                voltage: Some(0.99e-3),
                ..loose
            },
            Tolerances {
                current: Some(0.99 * difference),
                ..loose
            },
            Tolerances {
                relative: Some(0.99 * difference / exact),
                ..fractional
            },
        ] {
            let value = clamped(&device, tol)?;
            assert!(
                (value / exact - 1.).abs() < 1e-12,
                "{device:?} {tol:?} {value:e}"
            );
        }
    }
    Ok(())
}

#[test]
fn limiting_cannot_be_bypassed_by_large_absolute_tolerances() -> Result<(), Error> {
    // 1 kV forward bias has no finite diode current. The first linearized
    // step would pass both loose limits if the junction limiter were ignored.
    let c = Circuit::new([
        ("V", "x", "0", Voltage(1e3)),
        ("D", "x", "0", Diode(DiodeModel::default())),
    ])?
    .with_tolerances(Tolerances {
        current: Some(f64::MAX),
        voltage: Some(f64::MAX),
        relative: None,
    })?;
    assert!(matches!(
        c.op(),
        Err(Error::NonFinite | Error::NoConvergence(_))
    ));
    Ok(())
}

#[test]
fn independently_configured_circuits_retain_current_balance_across_repeated_solves()
-> Result<(), Error> {
    let circuit = || {
        Circuit::new([
            ("V", "in", "0", Voltage(2.)),
            ("R", "in", "out", Resistor(1e3)),
            (
                "D",
                "out",
                "0",
                Diode(DiodeModel {
                    junction_shunt: 0.,
                    ..DiodeModel::default()
                }),
            ),
        ])
    };
    let tight = circuit()?.with_tolerances(Tolerances {
        voltage: Some(1e-11),
        current: Some(1e-15),
        relative: Some(1e-11),
    })?;
    let loose = circuit()?.with_tolerances(Tolerances {
        voltage: Some(1e-4),
        current: Some(1e-9),
        relative: Some(1e-4),
    })?;
    let first = tight.op()?;
    for (point, absolute, relative) in [(&first, 1e-15, 1e-11), (&loose.op()?, 1e-9, 1e-4)] {
        let voltage = point.voltage("out")?;
        let resistor = (2. - voltage) / 1e3;
        let diode = 1e-14 * (voltage / VT).exp_m1();
        let limit = f64::mul_add(relative, diode.abs().max(resistor.abs()), absolute);
        assert!((resistor - diode).abs() <= limit);
    }
    assert_eq!(first, tight.op()?);
    Ok(())
}
