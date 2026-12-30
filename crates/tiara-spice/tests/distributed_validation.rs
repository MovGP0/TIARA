//! Test a dispersive line against the telegrapher equations (TIARA-klgf.31.7.7.5).
use std::f64::consts::PI;
use tiara_spice::{
    Circuit, Complex64 as C,
    Element::{DistributedLine, Resistor, Voltage},
    Error, Integration, Rlgc, Waveform,
};

// Normalize the flight time and high-frequency impedance to one.
// Unequal R/L and G/C ensure this is not a distortionless line.
const LINE: Rlgc = Rlgc {
    resistance: 0.8,
    inductance: 1.,
    conductance: 0.3,
    capacitance: 1.,
    length: 1.,
};
const RS: f64 = 0.625;
const LOADS: [f64; 3] = [0., f64::INFINITY, 2.5];

fn cable(load: f64, dc: f64) -> Result<Circuit<'static>, Error> {
    let mut parts = vec![
        ("V", "in", "0", Voltage(dc)),
        ("Rs", "in", "a", Resistor(RS)),
        ("O", "a", "0", DistributedLine(["b", "0"], LINE)),
    ];
    if load == 0. {
        parts.push(("short", "b", "0", Voltage(0.)));
    } else if load.is_finite() {
        parts.push(("load", "b", "0", Resistor(load)));
    }
    Circuit::new(parts)
}

// Apply the chain matrix to a pair satisfying the load condition,
// then scale both ends for a unit source. Both currents enter the line.
fn transfer(load: f64, omega: f64) -> [C; 4] {
    let z = C::new(LINE.resistance, omega);
    let y = C::new(LINE.conductance, omega);
    let q = (z * y).sqrt();
    let diagonal = q.cosh();
    let sinhc = q.sinh() / q;
    let (far_voltage, load_current) = if load.is_infinite() {
        (1., 0.)
    } else {
        (load, 1.)
    };
    let near = diagonal * far_voltage + z * sinhc * load_current;
    let input = y * sinhc * far_voltage + diagonal * load_current;
    let drive = near + RS * input;
    [near, input, C::from(far_voltage), C::from(-load_current)].map(|x| x / drive)
}

fn readings(point: &tiara_spice::Point<'_, f64>) -> Result<[f64; 4], Error> {
    let [i, j] = point.line_currents("O")?;
    Ok([point.voltage("a")?, i, point.voltage("b")?, j])
}

// The unit pulse sin²(πt/2) for 0 <= t <= 2 has transform
// exp(-jω) π² sin(ω) / [ω (π² - ω²)]. Integrate the real port
// power spectrum using Parseval. Midpoints avoid the removable poles.
fn pulse_loss(load: f64, bins: i32) -> f64 {
    let dw = PI / f64::from(bins);
    let mut total = 0.;
    for k in 0..32 * bins {
        let w = (f64::from(k) + 0.5) * dw;
        let amplitude = PI * PI * w.sin() / (w * (PI - w) * (PI + w));
        let [v1, i1, v2, i2] = transfer(load, w);
        let power = (v1 * i1.conj() + v2 * i2.conj()).re;
        total = amplitude.powi(2).mul_add(power, total);
    }
    total * dw / PI
}

fn absorbed(load: f64, n: i32) -> Result<f64, Error> {
    let circuit = cable(load, 0.)?;
    let mut run = circuit.transient(Integration::Trapezoidal)?;
    let mut energy = 0.;
    let mut last = 0.;
    for k in 1..=24 * n {
        let t = f64::from(k) / f64::from(n);
        let source = if k < 2 * n {
            (0.5 * PI * t).sin().powi(2)
        } else {
            0.
        };
        let [v1, i1, v2, i2] = readings(&run.step(t, &[("V", source)])?)?;
        if k <= n {
            assert!(v2.abs().max(i2.abs()) < 1e-13);
        }
        let power = v1.mul_add(i1, v2 * i2);
        energy += f64::midpoint(last, power) / f64::from(n);
        last = power;
        assert!(energy >= -1e-12);
        if k == 24 * n {
            assert!(
                [v1, i1, v2, i2].iter().all(|x| x.abs() < 1e-8),
                "residual wave for {load}"
            );
        }
    }
    Ok(energy)
}

#[test]
fn pulse_energy_is_passive_and_converges_to_the_spectral_loss() -> Result<(), Error> {
    for load in LOADS {
        let expected = pulse_loss(load, 64);
        assert!((expected - pulse_loss(load, 128)).abs() < 1e-11);
        let mut previous = f64::INFINITY;
        for n in [8, 16, 32] {
            let error = (absorbed(load, n)? - expected).abs();
            assert!(error < previous * 0.35, "loss {load} {n}: {error}");
            previous = error;
        }
        assert!(previous < 3e-6);
    }
    Ok(())
}

fn sinusoid(load: f64, n: i32) -> Result<f64, Error> {
    let bias = 0.375;
    let omega = PI / 2.;
    let circuit = cable(load, bias)?;
    let mut run = circuit.transient(Integration::Trapezoidal)?;
    let dc = transfer(load, 0.).map(|z| z.re * bias);
    for (got, want) in readings(&circuit.op()?)?.into_iter().zip(dc) {
        assert!((got - want).abs() < 1e-12);
    }
    let wave = Waveform::sine(bias, 1., 0.25, 0., 0., 0.)?;
    let response = transfer(load, omega);
    // Compare the seventh period, after letting the startup transients decay.
    let mut error = 0_f64;
    for k in 1..=28 * n {
        let t = f64::from(k) / f64::from(n);
        let phase = C::from_polar(1., omega * t);
        let point = run.advance_waveforms(t, 1. / f64::from(n), &[("V", &wave)])?;
        let values = readings(&point)?;
        for (j, value) in values.into_iter().enumerate() {
            if k <= n && j >= 2 {
                assert!((value - dc[j]).abs() < 1e-12);
            }
            if k > 24 * n {
                let expected = dc[j] + (response[j] * phase).im;
                error = error.max((value - expected).abs());
            }
        }
    }
    Ok(error)
}

#[test]
fn biased_sine_converges_to_steady_state_at_both_ports() -> Result<(), Error> {
    for load in LOADS {
        let mut previous = f64::INFINITY;
        for n in [8, 16, 32] {
            let error = sinusoid(load, n)?;
            assert!(error < previous * 0.35, "sine {load} {n}: {error}");
            previous = error;
        }
        assert!(previous < 3e-5);
    }
    Ok(())
}
