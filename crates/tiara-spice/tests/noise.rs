//! Physical small-signal test cases for one-sided noise (TIARA-klgf.13).
use tiara_spice::{
    Circuit, Complex64 as C, DiodeModel, Element::*, Error, NoiseKind, NoiseReference,
};
const KT: f64 = 1.380_649e-23 * 300.15;

fn close(value: f64, want: f64) {
    assert!(
        (value - want).abs() <= 2e-11 * want.abs().max(1e-35),
        "{value:e} expected {want:e}"
    );
}

#[test]
fn passive_divider_has_thevenin_noise_and_signed_unit_gain() -> Result<(), Error> {
    let c = Circuit::new([
        ("V", "in", "0", Voltage(9.)),
        ("Ra", "in", "a", Resistor(3000.)),
        ("Rb", "a", "0", Resistor(1000.)),
        ("I", "a", "0", Current(0.)),
    ])?;
    let v = c.noise("V", "a", "0")?.at(1e3)?;
    let i = c.noise("I", "a", "0")?.at(1e3)?;
    assert_eq!(v.reference, NoiseReference::Voltage);
    assert_eq!(i.reference, NoiseReference::Current);
    close(v.gain.re, 0.25);
    close(i.gain.re, -750.);
    let total = (4. * KT * 750.).sqrt();
    close(v.output_density, total);
    close(v.input_density.ok_or(Error::NonFinite)?, total * 4.);
    close(i.input_density.ok_or(Error::NonFinite)?, total / 750.);
    assert_eq!(i.contributions.len(), 2);
    close(i.contributions[0].density, 0.25 * (4. * KT * 3000.).sqrt());
    close(i.contributions[1].density, 0.75 * (4. * KT * 1000.).sqrt());
    Ok(())
}

#[test]
fn differential_noise_combines_correlated_nodes_before_squaring() -> Result<(), Error> {
    let c = Circuit::new([
        ("V", "in", "0", Voltage(1.)),
        ("Ra", "in", "a", Resistor(1e3)),
        ("Rb", "a", "b", Resistor(1e3)),
        ("Rc", "b", "0", Resistor(1e3)),
    ])?;
    let p = c.noise("V", "a", "b")?.at(1e6)?;
    close(p.gain.re, 1. / 3.);
    close(p.output_density.powi(2), 4. * KT * 1e3 * 2. / 3.);
    close(p.contributions[1].density, (4. * KT * 1e3).sqrt() * 2. / 3.);
    Ok(())
}

#[test]
fn nonreciprocal_amplifier_propagates_upstream_noise_and_rejects_reverse_gain() -> Result<(), Error>
{
    let c = Circuit::new([
        ("I", "0", "in", Current(0.)),
        ("Ri", "in", "0", Resistor(1e3)),
        ("G", "out", "0", Vccs("in", "0", 0.002)),
        ("Ro", "out", "0", Resistor(2e3)),
        ("Ir", "0", "out", Current(0.)),
    ])?;
    let n = c.noise("I", "out", "0")?.at(100.)?;
    close(n.gain.re, -4000.);
    close(
        n.output_density.powi(2),
        4. * KT * (1e3_f64.mul_add(16., 2e3)),
    );
    let reverse = c.noise("Ir", "in", "0")?.at(100.)?;
    close(reverse.output_density.powi(2), 4. * KT * 1e3);
    assert!(reverse.input_density.is_none());
    let zero = c.noise("I", "in", "in")?.at(1e3)?;
    assert!(zero.input_density.is_none());
    close(zero.output_density, 0.);
    assert!(matches!(
        c.noise("G", "in", "0"),
        Err(Error::InvalidExcitation(_))
    ));
    assert!(c.noise("I", "no", "0").is_err());
    assert!(c.noise("I", "in", "0")?.at(0.).is_err());
    Ok(())
}

#[test]
fn rc_pole_and_integral_give_half_the_equilibrium_variance_at_cutoff() -> Result<(), Error> {
    for r in [100., 1e4] {
        let cap = 1e-9;
        let c = Circuit::new([
            ("V", "in", "0", Voltage(0.)),
            ("R", "in", "out", Resistor(r)),
            ("C", "out", "0", Capacitor(cap)),
        ])?;
        let spectrum = c.noise("V", "out", "0")?;
        let cutoff = 1. / (std::f64::consts::TAU * r * cap);
        let at_corner = spectrum.at(cutoff)?;
        assert!((at_corner.gain - C::new(0.5, -0.5)).norm() < 1e-12);
        close(at_corner.output_density.powi(2), 2. * KT * r);
        let width = cutoff / 1024.;
        let mut power = 0.;
        for j in 0..1024 {
            let sample = spectrum.at((f64::from(j) + 0.5) * width)?;
            power = width.mul_add(sample.output_density.powi(2), power);
        }
        assert!((power / (KT / (2. * cap)) - 1.).abs() < 1e-7);
    }
    Ok(())
}

const Q: f64 = 1.602_176_634e-19;
const VT: f64 = 1.380_649e-23 * 300.15 / 1.602_176_634e-19;

#[test]
fn equilibrium_diode_has_separate_junction_and_series_nyquist_sources() -> Result<(), Error> {
    let model = DiodeModel {
        saturation_current: 1e-8,
        resistance: 10.,
        capacitance: 1e-9,
        ..DiodeModel::default()
    };
    let c = Circuit::new([
        ("I", "0", "out", Current(0.)),
        ("D", "out", "0", Diode(model)),
    ])?;
    let analysis = c.noise("I", "out", "0")?;
    let slope = model.saturation_current / VT;
    for hz in [1., 1e3, 1e8] {
        let n = analysis.at(hz)?;
        let y = C::new(
            slope + 1e-12,
            std::f64::consts::TAU * hz * model.capacitance,
        );
        let z = C::ONE.fdiv(y);
        close(n.gain.re, z.re + model.resistance);
        close(n.gain.im, z.im);
        let terms = &n.contributions;
        assert_eq!(terms.len(), 2);
        assert_eq!(terms[0].kind, NoiseKind::Junction);
        assert_eq!(terms[1].kind, NoiseKind::SeriesResistance);
        close(terms[0].density, z.norm() * (4. * KT * slope).sqrt());
        close(terms[1].density, (4. * KT * model.resistance).sqrt());
    }
    Ok(())
}

#[test]
fn diffusion_shot_noise_counts_both_directions_and_excludes_the_numerical_shunt()
-> Result<(), Error> {
    for (bias, saturation) in [
        (0.01, 1e-9),
        (0.4, 1e-9),
        (-0.02, 1e-9),
        (-4. * VT, 1e-9),
        (-10., 1e-30),
        (1e-18, 1e-9),
        (-1e-18, 1e-9),
    ] {
        let model = DiodeModel {
            saturation_current: saturation,
            ..DiodeModel::default()
        };
        let c = Circuit::new([
            ("I", "0", "out", Current(0.)),
            ("V", "in", "0", Voltage(bias)),
            ("R", "in", "out", Resistor(1e3)),
            ("D", "out", "0", Diode(model)),
        ])?;
        let point = c.op()?;
        let v = point.voltage("out")?;
        let n = c.noise("I", "out", "0")?.at(100.)?;
        let shot = n.contributions[1].density / n.gain.norm();
        let power = if bias < -1. {
            // At strong reverse bias the only physical current is leakage.
            2. * Q * saturation
        } else {
            // Forward and reverse streams are independent.
            2. * Q * saturation * ((v / VT).exp() + 1.)
        };
        assert!(
            (shot.powi(2) / power - 1.).abs() < 1e-12,
            "bias {bias} shot {shot} expected {}",
            power.sqrt()
        );
    }
    Ok(())
}

#[test]
fn undefined_biased_junction_models_are_diagnosed() -> Result<(), Error> {
    for (bias, model) in [
        (
            0.1,
            DiodeModel {
                emission: 2.,
                ..DiodeModel::default()
            },
        ),
        (
            -5.,
            DiodeModel {
                breakdown: Some(5.),
                ..DiodeModel::default()
            },
        ),
    ] {
        let c = Circuit::new([
            ("V", "out", "0", Voltage(bias)),
            ("Dtest", "out", "0", Diode(model)),
        ])?;
        assert!(
            matches!(c.noise("V","out","0"),Err(Error::UnsupportedNoise(name, _)) if name.contains("Dtest"))
        );
    }
    Ok(())
}

#[test]
fn forward_biased_series_diode_rolls_off_to_series_resistor_noise() -> Result<(), Error> {
    let current = 0.001;
    let model = DiodeModel {
        saturation_current: 1e-14,
        resistance: 10.,
        capacitance: 1e-9,
        ..DiodeModel::default()
    };
    let c = Circuit::new([
        ("I", "0", "out", Current(current)),
        ("D", "out", "0", Diode(model)),
    ])?;
    // Independent high-forward-bias estimate with current SI constants.
    let thermal_voltage = KT / Q;
    let v = thermal_voltage * (current / model.saturation_current).ln_1p();
    let slope = current / thermal_voltage;
    // At the FC=0.5 boundary, C and dC/dV both equal sqrt(2)*CJO
    // numerically for VJ=1 V and M=0.5. Continue along that tangent.
    assert!(v > 0.5);
    let cap = model.capacitance * 2_f64.sqrt() * (v + 0.5);
    let analysis = c.noise("I", "out", "0")?;
    for hz in [1., 1e6, 3e6, 1e7, 1e8] {
        let n = analysis.at(hz)?;
        let impedance = 1. / slope.hypot(std::f64::consts::TAU * hz * cap);
        let shot = (2. * Q * current).sqrt() * impedance;
        let thermal = (4. * KT * model.resistance).sqrt();
        // Historical constants in the DC model shift the estimated
        // operating point by about 30 parts per million.
        assert!((n.output_density / shot.hypot(thermal) - 1.).abs() < 5e-5);
        assert!((n.contributions[0].density / shot - 1.).abs() < 5e-5);
        close(n.contributions[1].density, thermal);
    }
    Ok(())
}

#[test]
fn switch_noise_follows_dc_state_and_ideal_shorts_add_no_noise() -> Result<(), Error> {
    for (control, resistance) in [(0., 1e6), (2., 1.)] {
        let c = Circuit::new([
            ("V", "gate", "0", Voltage(control)),
            ("I", "0", "out", Current(0.)),
            (
                "S",
                "out",
                "0",
                Switch(tiara_spice::Switch {
                    control: tiara_spice::SwitchControl::Voltage("gate", "0"),
                    model: tiara_spice::SwitchModel {
                        on_resistance: 1.,
                        off_resistance: 1e6,
                        threshold: 1.,
                        hysteresis: 0.,
                    },
                    initially_on: false,
                }),
            ),
            ("R", "short", "0", Resistor(0.)),
        ])?;
        let n = c.noise("I", "out", "short")?.at(1e3)?;
        close(n.gain.re, resistance);
        close(n.output_density.powi(2), 4. * KT * resistance);
        close(n.contributions[1].density, 0.);
        let mut hot = c.noise("I", "out", "short")?;
        hot.set_ambient_temperature(400.)?;
        let point = hot.at(1e3)?;
        close(
            point.output_density.powi(2),
            4. * 1.380_649e-23 * 400. * resistance,
        );
        close(point.gain.re, resistance);
    }
    Ok(())
}
