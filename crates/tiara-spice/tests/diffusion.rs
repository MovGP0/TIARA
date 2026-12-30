//! Compare finite driven ports with the heat equation.
use std::f64::consts::PI;
use tiara_spice::{
    Circuit,
    Element::{Current, DistributedLine, Resistor, Voltage},
    Error, Integration, Rlgc, Waveform,
};
fn spectrum(rs: f64, rl: f64, beta: f64) -> Vec<(f64, f64, f64)> {
    let mut modes = Vec::new();
    for n in 0..110 {
        let start = PI * f64::from(n);
        let mut low = start;
        let mut high = start + PI;
        for _ in 0..60 {
            let k = low.midpoint(high);
            let residual = k - start - (rs * k).recip().atan() - (rl * k).recip().atan();
            if residual < 0. {
                low = k;
            } else {
                high = k;
            }
        }
        let k = low.midpoint(high);
        let (sine, cosine) = k.sin_cos();
        let deriv = rs
            .mul_add(-k, 1. / (rl * k))
            .mul_add(cosine, -(1. + rs / rl + 1. / (rl * k * k) + rs) * sine);
        let lambda = k.mul_add(k, beta);
        let far = 2. * k / (lambda * deriv);
        let near = (cosine + sine / (rl * k)) * far;
        modes.push((lambda, near, far));
    }
    modes
}

fn check(dual: bool, beta: f64, rs: f64, rl: f64, steps: i32) -> Result<[f64; 2], Error> {
    // Normalize R to 1 ohm. In the dual voltage becomes current and
    // series Rs becomes a parallel conductance of Rs.
    let model = if dual {
        Rlgc {
            resistance: beta,
            inductance: 1.,
            conductance: 1.,
            capacitance: 0.,
            length: 1.,
        }
    } else {
        Rlgc {
            resistance: 1.,
            inductance: 0.,
            conductance: beta,
            capacitance: 1.,
            length: 1.,
        }
    };
    let line = ("cab", "a", "0", DistributedLine(["b", "0"], model));
    let circuit = if dual {
        Circuit::new([
            ("U", "0", "a", Current(0.)),
            ("Rs", "a", "0", Resistor(1. / rs)),
            line,
            ("Rl", "b", "0", Resistor(1. / rl)),
        ])?
    } else {
        Circuit::new([
            ("U", "in", "0", Voltage(0.)),
            ("Rs", "in", "a", Resistor(rs)),
            line,
            ("Rl", "b", "0", Resistor(rl)),
        ])?
    };
    let pulse = Waveform::pulse(0., 1., 0., 0., 0., 2., 4.)?;
    let mut run = circuit.transient(Integration::Trapezoidal)?;
    let q = beta.sqrt();
    let sinc = if q == 0. { 1. } else { q.sinh() / q };
    let out = rs
        .mul_add(beta, 1. / rl)
        .mul_add(sinc, (1. + rs / rl) * q.cosh())
        .recip();
    let dc = [(q.cosh() + sinc / rl) * out, out];
    let basis = spectrum(rs, rl, beta);
    let mut errors = [0_f64; 2];
    let dt = 1. / f64::from(steps);
    for i in 1..=steps {
        let time = f64::from(i) * dt;
        let point = run.advance_waveforms(time, dt, &[("U", &pulse)])?;
        let [near, far] = point.line_currents("cab")?;
        let values = if dual {
            [near, -far]
        } else {
            [point.voltage("a")?, point.voltage("b")?]
        };
        let mut exact = dc;
        for &(lambda, near, far) in &basis {
            let e = (-lambda * time).exp();
            exact[0] = f64::mul_add(near, e, exact[0]);
            exact[1] = f64::mul_add(far, e, exact[1]);
        }
        for j in 0..2 {
            errors[j] = errors[j].max((values[j] - exact[j]).abs());
        }
    }
    Ok(errors)
}

#[test]
fn loaded_rc_and_lg() -> Result<(), Error> {
    for (rs, rl, beta) in [(0.5, 4., 0.), (1., 1., 0.25), (4., 0.25, 4.)] {
        let mut last = [f64::INFINITY; 2];
        for steps in [32, 64, 128, 256] {
            let rc = check(false, beta, rs, rl, steps)?;
            let lg = check(true, beta, rs, rl, steps)?;
            println!(
                "steps={steps} beta={beta} RC {rc:?} LG {lg:?} ratios {} {}",
                last[0] / rc[0],
                last[1] / rc[1]
            );
            for i in 0..2 {
                assert!((rc[i] - lg[i]).abs() < 1e-12);
                assert!(rc[i] < last[i] * 0.75);
            }
            last = rc;
        }
    }
    Ok(())
}

fn clamped(dual: bool, beta: f64, steps: i32) -> Result<[f64; 2], Error> {
    // Open far RC and short far LG. The voltage return is not an
    // extra ground so an LG short uses coincident terminals.
    let model = if dual {
        Rlgc {
            resistance: beta,
            inductance: 1.,
            conductance: 1.,
            capacitance: 0.,
            length: 1.,
        }
    } else {
        Rlgc {
            resistance: 1.,
            inductance: 0.,
            conductance: beta,
            capacitance: 1.,
            length: 1.,
        }
    };
    let circuit = if dual {
        Circuit::new([
            ("U", "0", "a", Current(0.)),
            ("cab", "a", "0", DistributedLine(["0", "0"], model)),
        ])?
    } else {
        Circuit::new([
            ("U", "a", "0", Voltage(0.)),
            ("cab", "a", "0", DistributedLine(["b", "0"], model)),
        ])?
    };
    let pulse = Waveform::pulse(0., 1., 0., 0., 0., 2., 4.)?;
    let mut run = circuit.transient(Integration::Trapezoidal)?;
    let dt = 1. / f64::from(steps);
    let mut errors = [0_f64; 2];
    for i in 1..=steps {
        let time = f64::from(i) * dt;
        let point = run.advance_waveforms(time, dt, &[("U", &pulse)])?;
        let [near, far] = point.line_currents("cab")?;
        let got = if dual {
            [point.voltage("a")?, -far]
        } else {
            [near, point.voltage("b")?]
        };
        let mut target = beta.sqrt().cosh().recip();
        let mut amps = beta.sqrt() * beta.sqrt().tanh();
        for j in 0..500 {
            let w = (f64::from(j) + 0.5) * PI;
            let lambda = w.mul_add(w, beta);
            let f = 2. * w / lambda * (-time * lambda).exp();
            target -= if j % 2 == 0 { f } else { -f };
            amps = w.mul_add(f, amps);
            if f < 1e-18 {
                break;
            }
        }
        errors[0] = errors[0].max((got[0] - amps).abs());
        errors[1] = errors[1].max((got[1] - target).abs());
    }
    Ok(errors)
}

#[test]
fn clamped_rc_and_lg() -> Result<(), Error> {
    for beta in [0., 0.25, 4.] {
        for steps in [32, 64, 128, 256] {
            for dual in [false, true] {
                let [input, output] = clamped(dual, beta, steps)?;
                // Both boundary data are constant. All remaining error
                // is from the kernel quadrature and the reference sum.
                assert!(
                    input < 2e-11 && output < 2e-12,
                    "{beta} {steps} {input} {output}"
                );
            }
        }
    }
    Ok(())
}

fn response(beta: f64, time: f64) -> [f64; 2] {
    if time <= 0. {
        return [0.; 2];
    }
    let mut target = beta.sqrt().cosh().recip();
    let mut amps = beta.sqrt() * beta.sqrt().tanh();
    for j in 0..500 {
        let w = (f64::from(j) + 0.5) * PI;
        let lambda = w.mul_add(w, beta);
        let f = 2. * w / lambda * (-time * lambda).exp();
        target -= if j % 2 == 0 { f } else { -f };
        amps = w.mul_add(f, amps);
        if f < 1e-18 {
            break;
        }
    }
    [amps, target]
}
#[test]
fn pulse_uses_both_limits_with_nonzero_bias() -> Result<(), Error> {
    for reverse in [true, false] {
        for beta in [0_f64, 0.25, 4.] {
            let ohms = 1000.;
            let tau = 1e-6;
            let model = Rlgc {
                resistance: ohms,
                conductance: beta / ohms,
                inductance: 0.,
                capacitance: tau / ohms,
                length: 1.,
            };
            let (rise, fall) = if reverse {
                ("fall", "rise")
            } else {
                ("rise", "fall")
            };
            let circuit = Circuit::new([
                ("U", "0", "rise", Voltage(-0.25)),
                ("cab", rise, "0", DistributedLine([fall, "0"], model)),
            ])?;
            let pulse = Waveform::pulse(-0.25, -1.25, 0.125 * tau, 0., 0., 0.25 * tau, 2. * tau)?;
            let mut run = circuit.transient(Integration::Trapezoidal)?;
            let mut errors = [0_f64; 2];
            let dt = tau / 256.;
            for j in 1..=256 {
                let time = f64::from(j) * dt;
                let point = run.advance_waveforms(time, dt, &[("U", &pulse)])?;
                let rise = response(beta, f64::from(j - 32) / 256.);
                let fall = response(beta, f64::from(j - 96) / 256.);
                let exact = [
                    f64::mul_add(0.25 * beta.sqrt(), beta.sqrt().tanh(), rise[0]) - fall[0],
                    0.25 / beta.sqrt().cosh() + rise[1] - fall[1],
                ];
                let got = [point.current("U")? * ohms, point.voltage("fall")?];
                for i in 0..2 {
                    errors[i] = errors[i].max((got[i] - exact[i]).abs());
                }
            }
            println!("pulse {reverse} {beta} {errors:?}");
            assert!(errors[0] < 1e-11 && errors[1] < 1e-12);
        }
    }
    Ok(())
}

#[test]
fn pulse_train_is_passive_and_repeats() -> Result<(), Error> {
    for dual in [false, true] {
        let model = if dual {
            Rlgc {
                resistance: 0.25,
                inductance: 1.,
                conductance: 1.,
                capacitance: 0.,
                length: 1.,
            }
        } else {
            Rlgc {
                resistance: 1.,
                inductance: 0.,
                conductance: 0.25,
                capacitance: 1.,
                length: 1.,
            }
        };
        let line = ("cab", "a", "0", DistributedLine(["b", "0"], model));
        let circuit = if dual {
            Circuit::new([
                ("U", "0", "a", Current(0.)),
                ("Rs", "a", "0", Resistor(1.)),
                line,
                ("Rl", "b", "0", Resistor(1.)),
            ])?
        } else {
            Circuit::new([
                ("U", "in", "0", Voltage(0.)),
                ("Rs", "in", "a", Resistor(1.)),
                line,
                ("Rl", "b", "0", Resistor(1.)),
            ])?
        };
        let pulse = Waveform::pulse(0., 1., 0., 0., 0., 0.5, 1.)?;
        let mut run = circuit.transient(Integration::Trapezoidal)?;
        let dt = 1. / 128.;
        let mut net = 0.;
        let mut prev = [0.; 128];
        let mut max_change = 0_f64;
        for j in 0_u16..8192 {
            let time = f64::from(j + 1) * dt;
            let now = run.advance_waveforms(time, dt, &[("U", &pulse)])?;
            let [near, far] = now.line_currents("cab")?;
            let [a, b] = [now.voltage("a")?, now.voltage("b")?];
            let work = a.mul_add(near, b * far);
            net = work.mul_add(dt, net);
            assert!(net >= -1e-13);
            let output = if dual { -far } else { b };
            let index = usize::from(j) % 128;
            if j >= 8192 - 128 {
                max_change = max_change.max((output - prev[index]).abs());
            }
            prev[index] = output;
        }
        println!(
            "8192 samples dual={dual} integrated net power {net} last period drift {max_change}"
        );
        assert!(net > 0. && max_change < 1e-11);
    }
    Ok(())
}

#[test]
fn adaptive_step_refinement_and_retry() -> Result<(), Error> {
    let line = Rlgc {
        length: 1.,
        resistance: 50.,
        inductance: 0.,
        conductance: 0.005,
        capacitance: 20e-9,
    };
    let circuit = Circuit::new([
        ("V", "in", "0", Voltage(0.)),
        ("Rs", "in", "a", Resistor(50.)),
        ("cab", "a", "0", DistributedLine(["out", "0"], line)),
        ("Rl", "out", "0", Resistor(50.)),
    ])?;
    let pulse = Waveform::pulse(0., 1., 0., 0., 0., 2e-6, 4e-6)?;
    let inputs = [("V", &pulse)];
    let basis = spectrum(1., 1., 0.25);
    let dc = 2.5_f64.mul_add(0.5_f64.sinh(), 2. * 0.5_f64.cosh()).recip();
    let mut previous = f64::INFINITY;
    for relative in [0.01, 0.001, 0.0001, 0.00001] {
        let mut run = circuit.transient(Integration::Trapezoidal)?;
        let accuracy = tiara_spice::TransientAccuracy {
            relative,
            voltage: 1e-8,
            current: 1e-10,
        };
        let mut count = 0;
        let mut rejected = 0;
        let mut worst = 0_f64;
        for i in 1..=16 {
            let time = f64::from(i) / 16.;
            let stop = time * 1e-6;
            if i == 4 {
                let mut copy = run.clone();
                assert!(
                    copy.advance_adaptive(stop, 1e-6, &[("unknown", &pulse)], accuracy)
                        .is_err()
                );
                assert_eq!(copy.time().to_bits(), run.time().to_bits());
                let x = copy.advance_adaptive(stop, 1e-6, &inputs, accuracy)?.point;
                let y = run
                    .clone()
                    .advance_adaptive(stop, 1e-6, &inputs, accuracy)?
                    .point;
                assert_eq!(x.voltage("out")?.to_bits(), y.voltage("out")?.to_bits());
            }
            let p = run.advance_adaptive(stop, 1e-6, &inputs, accuracy)?;
            count += p.accepted_steps;
            rejected += p.rejected_trials;
            let v = p.point.voltage("out")?;
            let exact = basis.iter().fold(dc, |acc, &(lambda, _, far)| {
                far.mul_add((-lambda * time).exp(), acc)
            });
            worst = worst.max((exact - v).abs());
        }
        println!("adaptive rel {relative} count {count} rejected {rejected} worst {worst}");
        assert!(worst < previous && rejected > 0);
        previous = worst;
    }
    Ok(())
}

// Dirichlet input and a finite load. Poles of the transfer function
// occur at the roots of cos(k) + sin(k)/(load*k) = 0.
#[test]
fn prescribed_input_and_finite_load_obey_the_mixed_boundary_spectrum() -> Result<(), Error> {
    for (beta, load) in [(0_f64, 0.5_f64), (0.25, 1.), (4., 2.)] {
        let q = beta.sqrt();
        let dc = if q == 0. {
            load / (load + 1.)
        } else {
            (q.cosh() + q.sinh() / (q * load)).recip()
        };
        let mut poles = Vec::new();
        for n in 0..50 {
            let base = (f64::from(n) + 0.5) * PI;
            let (mut lo, mut hi) = (base, base + PI / 2.);
            for _ in 0..60 {
                let k = lo.midpoint(hi);
                if k - base < (load * k).recip().atan() {
                    lo = k;
                } else {
                    hi = k;
                }
            }
            let k = lo.midpoint(hi);
            let slope = (k.cos() - k.sin() / k) / (load * k) - k.sin();
            let rate = k.mul_add(k, beta);
            poles.push((2. * k / (rate * slope), rate));
        }
        let mut previous = f64::INFINITY;
        for count in [32, 64, 128, 256] {
            let mut error = 0_f64;
            for dual in [false, true] {
                let (model, src, ohms) = if dual {
                    (
                        Rlgc {
                            resistance: beta,
                            inductance: 1.,
                            conductance: 1.,
                            capacitance: 0.,
                            length: 1.,
                        },
                        Current(-1.),
                        load.recip(),
                    )
                } else {
                    (
                        Rlgc {
                            resistance: 1.,
                            inductance: 0.,
                            conductance: beta,
                            capacitance: 1.,
                            length: 1.,
                        },
                        Voltage(1.),
                        load,
                    )
                };
                let circuit = Circuit::new([
                    ("drive", "a", "0", src),
                    ("cab", "a", "0", DistributedLine(["b", "0"], model)),
                    ("load", "b", "0", Resistor(ohms)),
                ])?;
                let mut run = circuit.transient_with_ic(Integration::BackwardEuler, &[])?;
                run.launch_lines(&[])?;
                for j in 1..=count {
                    let time = f64::from(j) / f64::from(count);
                    let point = run.step(time, &[])?;
                    let actual = if dual {
                        -point.line_currents("cab")?[1]
                    } else {
                        point.voltage("b")?
                    };
                    let target = poles.iter().fold(dc, |acc, &(coeff, rate)| {
                        coeff.mul_add((-time * rate).exp(), acc)
                    });
                    error = error.max((actual - target).abs());
                }
            }
            println!("finite mixed {beta} {load} {count} {error:e}");
            assert!(error < previous * 0.6);
            previous = error;
        }
        assert!(previous < 1e-4);
    }
    Ok(())
}
