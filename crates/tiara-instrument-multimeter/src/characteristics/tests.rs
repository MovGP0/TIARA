use super::{Device, Mode, Request, trace};
use serde_json::json;

const K_OVER_Q: f64 = 1.380_649e-23 / 1.602_176_634e-19;

fn request() -> Request {
    Request {
        device: Device::Diode,
        mode: Mode::Diode,
        start_v: -0.6,
        stop_v: 0.6,
        points: 3,
        temperatures_c: vec![27., -55., 150.],
        biases: vec![],
        saturation_a: 1e-14,
        emission: 1.3,
        beta: 100.,
        beta_exponent: 0.,
        early_v: 0.,
    }
}

fn close(actual: f64, expected: f64) {
    let tolerance = 2e-11 * expected.abs().max(1e-32);
    assert!(
        (actual - expected).abs() <= tolerance,
        "{actual} != {expected}"
    );
}

// Evaluate the nominal-to-actual ratio directly from the activation energy
// and the power of absolute temperature. The diode divides both terms by N.
fn ratio(kelvin: f64, n: f64) -> f64 {
    let energy = 1.11 / (K_OVER_Q * n);
    (kelvin / 300.15).powf(3. / n) * (energy * (1. / 300.15 - kelvin.recip())).exp()
}

#[test]
fn diode_uses_unshunted_reverse_current_and_each_temperature_starts_at_nominal()
-> Result<(), String> {
    let r = request();
    let curves = trace(&r)?;
    assert_eq!(curves.len(), r.temperatures_c.len());
    for (curve, celsius) in curves.iter().zip(&r.temperatures_c) {
        close(curve.temperature_c, *celsius);
        assert!(curve.bias.is_none());
        assert_eq!(curve.samples.len(), 3);
        let k = celsius + 273.15;
        let saturation = r.saturation_a * ratio(k, r.emission);
        for ([volts, amps], expected_v) in curve.samples.iter().zip([-0.6, 0., 0.6]) {
            close(*volts, expected_v);
            close(
                *amps,
                saturation * (expected_v / (r.emission * K_OVER_Q * k)).exp_m1(),
            );
        }
    }
    assert!(curves[2].samples[2][1] > curves[0].samples[2][1]);
    assert!(curves[0].samples[2][1] > curves[1].samples[2][1]);
    Ok(())
}

fn transistor() -> Request {
    Request {
        device: Device::Npn,
        mode: Mode::Transfer,
        start_v: 0.5,
        stop_v: 0.7,
        biases: vec![0.05, 2.],
        saturation_a: 1e-16,
        beta_exponent: 1.5,
        early_v: 60.,
        ..request()
    }
}

// Compute both currents from a known voltage pair. This avoids inverting
// the base current in the reference calculation for an output sweep.
fn currents(r: &Request, t: f64, be: f64, ce: f64) -> [f64; 2] {
    let k = t + 273.15;
    let scale = K_OVER_Q * k * r.emission;
    let saturation = r.saturation_a * ratio(k, 1.);
    let gain = (k / 300.15).powf(r.beta_exponent);
    let forward = saturation * (be / scale).exp_m1();
    let reverse = saturation * ((be - ce) / scale).exp_m1();
    let base = (forward / r.beta + reverse) / gain;
    let early = 1. + (ce - be) / r.early_v;
    [base, (forward - reverse).mul_add(early, -(reverse / gain))]
}

#[test]
fn input_and_transfer_preserve_temperature_then_bias_order_and_mirror_pnp() -> Result<(), String> {
    for (device, sign) in [(Device::Npn, 1.), (Device::Pnp, -1.)] {
        for (index, mode) in [Mode::Input, Mode::Transfer].into_iter().enumerate() {
            let r = Request {
                device,
                mode,
                start_v: sign * 0.5,
                stop_v: sign * 0.7,
                biases: vec![0.05 * sign, 2. * sign],
                ..transistor()
            };
            let curves = trace(&r)?;
            assert_eq!(curves.len(), 6);
            for (i, curve) in curves.iter().enumerate() {
                let celsius = r.temperatures_c[i / 2];
                let bias = r.biases[i % 2];
                close(curve.temperature_c, celsius);
                close(curve.bias.ok_or("Missing Vce")?, bias);
                for ([volts, amps], be) in curve.samples.iter().zip([0.5, 0.6, 0.7]) {
                    close(*volts, sign * be);
                    let expected = currents(&r, celsius, be, sign * bias);
                    close(*amps, sign * expected[index]);
                }
            }
        }
    }
    Ok(())
}

#[test]
fn output_recovers_a_known_base_drive_in_saturation_and_forward_active_regions()
-> Result<(), String> {
    for (device, sign) in [(Device::Npn, 1.), (Device::Pnp, -1.)] {
        for temperature in [27., -20., 80.] {
            for ce in [0., 0.04, 5.] {
                let [base, collector] = currents(&transistor(), temperature, 0.6, ce);
                let r = Request {
                    device,
                    mode: Mode::Output,
                    start_v: sign * ce,
                    stop_v: sign * 10.,
                    temperatures_c: vec![temperature],
                    biases: vec![sign * base, 0.],
                    ..transistor()
                };
                let curves = trace(&r)?;
                close(curves[0].bias.ok_or("Missing Ib")?, sign * base);
                close(curves[0].samples[0][1], sign * collector);
                if ce == 0. {
                    close(curves[1].samples[0][1], 0.);
                }
            }
        }
    }
    Ok(())
}

#[test]
fn wire_format_uses_si_units_and_optional_effects_default_off() -> Result<(), String> {
    let r: Request = serde_json::from_value(json!({
        "device": "npn", "mode": "output", "startV": 5., "stopV": 0.,
        "points": 2, "temperaturesC": [27.], "biases": [1e-5],
        "saturationA": 1e-16, "emission": 1., "beta": 100.
    }))
    .map_err(|why| why.to_string())?;
    let output = trace(&r)?;
    let wire = serde_json::to_value(&output).map_err(|why| why.to_string())?;
    assert_eq!(wire[0]["temperatureC"], json!(27.));
    assert_eq!(wire[0]["bias"], json!(1e-5));
    let samples = &output[0].samples;
    close(samples[0][0], 5.);
    // At 5 V the reverse junction contributes −IS to Ib and +2 IS to Ic.
    close(
        samples[0][1],
        r.beta.mul_add(1e-5 + r.saturation_a, 2. * r.saturation_a),
    );
    close(samples[1][0], 0.);
    close(samples[1][1], -1e-5 / (1. + r.beta.recip()));
    Ok(())
}

#[test]
fn reject_bad_ranges_and_polarity_before_publishing_a_family() {
    let bad = [
        Request {
            temperatures_c: vec![],
            ..request()
        },
        Request {
            temperatures_c: vec![27.; 9],
            ..request()
        },
        Request {
            temperatures_c: vec![0., 151.],
            ..request()
        },
        Request {
            temperatures_c: vec![f64::NAN],
            ..request()
        },
        Request {
            points: 1,
            ..request()
        },
        Request {
            points: 502,
            ..request()
        },
        Request {
            start_v: 0.6,
            ..request()
        },
        Request {
            start_v: f64::INFINITY,
            ..request()
        },
        Request {
            stop_v: 2.1,
            ..request()
        },
        Request {
            biases: vec![0.],
            ..request()
        },
        Request {
            mode: Mode::Transfer,
            ..request()
        },
        Request {
            mode: Mode::Diode,
            ..transistor()
        },
        Request {
            device: Device::Pnp,
            ..transistor()
        },
        Request {
            biases: vec![],
            ..transistor()
        },
        Request {
            biases: vec![1.; 9],
            ..transistor()
        },
        Request {
            biases: vec![1., -1.],
            ..transistor()
        },
        Request {
            mode: Mode::Output,
            biases: vec![1.1],
            ..transistor()
        },
        Request {
            saturation_a: 0.,
            ..request()
        },
        Request {
            emission: 0.,
            ..request()
        },
        Request {
            beta: f64::NAN,
            ..transistor()
        },
        Request {
            beta_exponent: -6.,
            ..transistor()
        },
        Request {
            early_v: 0.1,
            ..transistor()
        },
    ];
    for r in bad {
        assert!(trace(&r).is_err(), "{r:?}");
    }
}

#[test]
fn nonrepresentable_spacing_or_singular_early_factor_rejects_the_whole_family() -> Result<(), String>
{
    let narrow = Request {
        start_v: 0.6_f64.next_down(),
        ..request()
    };
    assert!(trace(&narrow).is_err());
    // At nominal temperature and Vce=0 this IS and Ib require Vbe > VAF.
    let singular = Request {
        mode: Mode::Output,
        start_v: 100.,
        stop_v: 0.,
        temperatures_c: vec![27.],
        biases: vec![0., 1.],
        saturation_a: 1e-30,
        emission: 4.,
        early_v: 2.5,
        ..transistor()
    };
    let failure = trace(&singular)
        .err()
        .ok_or("Expected the unsupported operating point to fail")?;
    assert!(
        failure.contains("0 V") && failure.contains("Ib = 1 A"),
        "{failure}"
    );
    Ok(())
}

#[test]
fn maximum_output_family_is_bounded_and_finite() -> Result<(), String> {
    let r = Request {
        mode: Mode::Output,
        start_v: 0.,
        stop_v: 100.,
        points: 501,
        temperatures_c: vec![-55., -30., 0., 27., 50., 75., 100., 150.],
        biases: vec![0., 1e-15, 1e-10, 1e-6, 1e-3, 0.01, 0.1, 1.],
        ..transistor()
    };
    let curves = trace(&r)?;
    assert_eq!(curves.len(), 64);
    for curve in curves {
        assert_eq!(curve.samples.len(), 501);
        assert!(curve.samples.iter().flatten().all(|n| n.is_finite()));
    }
    Ok(())
}
