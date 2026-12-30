//! Device-level equations independent of simulator comparison data.
use tiara_spice::{Circuit, DiodeModel, DiodeTemperature, Element::*, Error};

const K: f64 = 1.380_649e-23;
const Q: f64 = 1.602_176_634e-19;
const G: f64 = 1e-12;

fn close(value: f64, want: f64) {
    assert!(
        (value - want).abs() <= 2e-10 * want.abs().max(1e-24),
        "{value:e} expected {want:e}"
    );
}

#[test]
fn reverse_leakage_and_zero_bias_follow_absolute_temperature() -> Result<(), Error> {
    for emission in [1., 2.] {
        let d = DiodeTemperature {
            nominal: DiodeModel {
                emission,
                ..DiodeModel::default()
            },
            ..DiodeTemperature::default()
        };
        assert_eq!(d.at(300.15)?, d.nominal);
        for t in [400.15, 250.15, 300.15, 400.15] {
            let model = d.at(t)?;
            let vt = K * t / Q;
            let activation = 1.11 * Q / K * (1. / 300.15 - 1. / t);
            let saturation = 1e-14 * ((t / 300.15).powi(3) * activation.exp()).powf(1. / emission);
            close(model.saturation_current, saturation);
            let zero = model.junction(0.)?;
            close(zero.current, 0.);
            close(zero.conductance, G + saturation / (emission * vt));
            let reverse = model.junction(-0.2)?;
            close(
                reverse.current,
                saturation.mul_add((-0.2 / (emission * vt)).exp_m1(), -0.2 * G),
            );
        }
    }
    Ok(())
}

#[test]
fn breakdown_current_slope_and_series_drop_at_the_specified_voltage() -> Result<(), Error> {
    let law = DiodeTemperature {
        nominal: DiodeModel {
            emission: 2.,
            breakdown: Some(5.),
            resistance: 10.,
            ..DiodeModel::default()
        },
        resistance_coefficients: [1e-3, 1e-5],
        breakdown_coefficient: 2e-3,
        ..DiodeTemperature::default()
    };
    for (t, bv, rs) in [(300.15, 5., 10.), (400.15, 4.8, 12.)] {
        let d = law.at(t)?;
        let state = d.junction(-bv)?;
        let i = (-bv).mul_add(G, -1e-3);
        close(state.current, i);
        close(state.conductance, G + 1e-3 * Q / (2. * K * t));
        let c = Circuit::new([("D", "x", "0", Diode(d)), ("I", "0", "x", Current(i))])?;
        let p = c.op()?;
        close(p.voltage("x")?, i.mul_add(rs, -bv));
        close(p.current("D")?, i);
    }
    Ok(())
}

#[test]
fn hot_junction_charge_is_reversible_and_noise_obeys_equilibrium() -> Result<(), Error> {
    let law = DiodeTemperature {
        nominal: DiodeModel {
            kelvin: 280.,
            saturation_current: 1e-6,
            resistance: 50.,
            capacitance: 20e-12,
            potential: 0.85,
            emission: 2.,
            ..DiodeModel::default()
        },
        ..DiodeTemperature::default()
    };
    let t = 365.;
    let hot = law.at(t)?;
    assert!(hot.potential < law.nominal.potential && hot.capacitance > law.nominal.capacitance);
    let restored = DiodeTemperature {
        nominal: hot,
        ..law
    }
    .at(280.)?;
    close(restored.potential, law.nominal.potential);
    close(restored.capacitance, law.nominal.capacitance);
    let circuit = Circuit::new([("D", "x", "0", Diode(hot)), ("I", "0", "x", Current(0.))])?;
    let noise = circuit.noise("I", "x", "0")?.at(1e6)?;
    let g = hot.saturation_current * Q / (2. * K * t);
    let b = std::f64::consts::TAU * 1e6 * hot.capacitance;
    let r = g / (g + G).mul_add(g + G, b * b);
    close(noise.output_density.powi(2), 4. * K * t * (50. + r));
    Ok(())
}

#[test]
fn avalanche_meets_diffusion_without_a_current_jump() -> Result<(), Error> {
    // At -ln(4) thermal voltages the diffusion branch carries -3/4 IS.
    // Four times that magnitude at -ln(16) thermal voltages places the
    // intersection close enough to zero to expose a hard -3 VT cutoff.
    let scale = 2. * K * 300.15 / Q;
    let knee = -4_f64.ln() * scale;
    let model = DiodeModel {
        saturation_current: 1e-6,
        emission: 2.,
        breakdown: Some(16_f64.ln() * scale),
        breakdown_current: 3e-6,
        ..DiodeModel::default()
    };
    for delta in [-1e-12, 0., 1e-12] {
        let v = knee + delta;
        close(model.junction(v)?.current, v.mul_add(G, -0.75e-6));
    }
    let voltage = -2. * scale;
    close(
        model.junction(voltage)?.current,
        voltage.mul_add(G, -3e-6 * 2_f64.exp() / 16.),
    );
    Ok(())
}

#[test]
fn leakage_cannot_exceed_the_declared_breakdown_current() -> Result<(), Error> {
    let law = DiodeTemperature {
        nominal: DiodeModel {
            kelvin: 263.15,
            saturation_current: 2e-12,
            breakdown: Some(5.),
            breakdown_current: 1e-3,
            ..DiodeModel::default()
        },
        ..DiodeTemperature::default()
    };
    for kelvin in [424.15, 425.15] {
        let is = 2e-12
            * (kelvin / 263.15_f64).powi(3)
            * (1.11 * Q / K * (1. / 263.15 - 1. / kelvin)).exp();
        assert_eq!(law.at(kelvin).is_ok(), is < 1e-3);
    }
    close(
        law.at(424.15)?.junction(-5.)?.current,
        (-5_f64).mul_add(G, -1e-3),
    );
    Ok(())
}

#[test]
fn invalid_scales_and_inconsistent_breakdown_are_refused() {
    let mut law = DiodeTemperature::default();
    for t in [0., -1., 1., f64::NAN, f64::INFINITY] {
        assert!(law.at(t).is_err());
    }
    law.nominal.breakdown = Some(5.);
    law.nominal.breakdown_current = 1e-16;
    assert!(law.at(300.15).is_err());
    law.nominal.breakdown_current = 1e-3;
    law.nominal.breakdown = Some(0.1);
    assert!(law.at(300.15).is_err());
}
