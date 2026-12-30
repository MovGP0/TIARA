//! Singular and finite port limits of the distributed diffusion equation.
use std::f64::consts::PI;
use tiara_spice::{
    Circuit,
    Element::{Capacitor, Current, DistributedLine, Inductor, Voltage},
    Error, Integration, Rlgc, Waveform,
};

#[path = "diffusion_edges/reporting.rs"]
mod reporting;

fn rc(r: f64, c: f64, length: f64) -> Rlgc {
    Rlgc {
        resistance: r,
        capacitance: c,
        length,
        ..Rlgc::default()
    }
}

// Normalize time by RC. For an open line behind a series capacitor
// of r times the line capacitance, the far-end step transform is
// 1 / [s (cosh(sqrt(s)) + sinh(sqrt(s)) / (r sqrt(s)))].
// The poles at -k² satisfy k + atan(r k) = n pi. The near end
// multiplies each residue by cos(k). The LG dual has the same poles.
fn sharing_modes(r: f64) -> Vec<(f64, f64, f64)> {
    (1..=48)
        .map(|n| {
            let target = f64::from(n) * PI;
            let (mut lo, mut hi) = (target - PI / 2., target);
            for _ in 0..55 {
                let k = lo.midpoint(hi);
                if k + (r * k).atan() < target {
                    lo = k;
                } else {
                    hi = k;
                }
            }
            let k = lo.midpoint(hi);
            let (sin, cos) = k.sin_cos();
            let residue = 2. * r / (r + 1.).mul_add(cos, -r * k * sin);
            (k * k, residue * cos, residue)
        })
        .collect()
}

fn sharing_pair(ratio: f64) -> Result<(Circuit<'static>, Circuit<'static>), Error> {
    let capacitive = Circuit::new([
        ("U", "in", "0", Voltage(1.)),
        ("C0", "in", "a", Capacitor(ratio)),
        ("cab", "a", "0", DistributedLine(["b", "0"], rc(1., 1., 1.))),
    ])?;
    let dual = Rlgc {
        inductance: 1.,
        conductance: 1.,
        length: 1.,
        ..Rlgc::default()
    };
    let inductive = Circuit::new([
        ("I", "0", "a", Current(1.)),
        ("L0", "a", "0", Inductor(ratio)),
        ("cab", "a", "0", DistributedLine(["0", "0"], dual)),
    ])?;
    Ok((capacitive, inductive))
}

#[test]
fn series_charge_and_parallel_flux_give_dual_step_responses() -> Result<(), Error> {
    // A series capacitor initially passes the entire step, then
    // shares charge with the open line. The dual shares flux.
    for ratio in [0.125, 0.5, 2.] {
        let modes = sharing_modes(ratio);
        let mut previous = [f64::INFINITY; 2];
        for n in [32, 64, 128, 256] {
            let (capacitive, inductive) = sharing_pair(ratio)?;
            let mut v = capacitive.transient_with_ic(Integration::Trapezoidal, &[])?;
            let mut i = inductive.transient_with_ic(Integration::Trapezoidal, &[])?;
            v.launch_lines(&[])?;
            i.launch_lines(&[])?;
            let mut error = [0_f64; 2];
            let mut gap = 0_f64;
            for j in 1..=4 * n {
                let at = f64::from(j) / f64::from(n);
                let p = v.advance_waveforms(at, 1. / f64::from(n), &[])?;
                let q = i.advance_waveforms(at, 1. / f64::from(n), &[])?;
                let [near, far] = q.line_currents("cab")?;
                gap = gap.max((p.voltage("a")? - near).abs());
                gap = gap.max((p.voltage("b")? + far).abs());
                let mut reference = [ratio / (1. + ratio); 2];
                for &(rate, a, b) in &modes {
                    let decay = (-rate * at).exp();
                    reference[0] = a.mul_add(decay, reference[0]);
                    reference[1] = b.mul_add(decay, reference[1]);
                }
                error[0] = error[0].max((near - reference[0]).abs());
                error[1] = error[1].max((-far - reference[1]).abs());
            }
            assert!(gap < 1e-10);
            assert!(
                error[0] < previous[0] && error[1] < previous[1],
                "{ratio} n={n} {error:?} vs {previous:?}"
            );
            previous = error;
        }
        assert!(previous[0] < 5e-5 && previous[1] < 3e-5);
    }
    Ok(())
}

#[test]
fn finite_current_into_open_line_obeys_the_neumann_solution() -> Result<(), Error> {
    let circuit = Circuit::new([
        ("I", "0", "a", Current(1.)),
        ("cab", "a", "0", DistributedLine(["b", "0"], rc(1., 1., 1.))),
    ])?;
    let mut run = circuit.transient_with_ic(Integration::BackwardEuler, &[])?;
    let edge = run.settle_lines(&[])?;
    assert!(edge.voltage("a")?.abs() < 1e-14);
    for t in [1e-10, 1e-5, 0.001, 0.05, 0.125, 0.3, 1., 2., 32.] {
        let point = run.step(t, &[])?;
        let (mut a, mut b) = (t + 1. / 3., t - 1. / 6.);
        if t < 1e-3 {
            a = 2. * (t / PI).sqrt();
            b = 0.;
        } else {
            for n in 1..100 {
                let k = f64::from(n) * PI;
                let x = 2. * (-k * k * t).exp() / (k * k);
                a -= x;
                b -= if n % 2 == 0 { x } else { -x };
            }
        }
        assert!((point.voltage("a")? - a).abs() < 2e-12);
        assert!((point.voltage("b")? - b).abs() < 2e-12);
    }
    Ok(())
}

#[test]
fn multiple_sources_repeated_edges_and_independent_returns() -> Result<(), Error> {
    let c = Circuit::new([
        ("U", "a", "ref", Voltage(0.)),
        ("R", "ref", "0", Voltage(3.)),
        ("V", "b", "0", Voltage(0.)),
        (
            "cab",
            "a",
            "ref",
            DistributedLine(["b", "0"], rc(1., 1., 1.)),
        ),
        (
            "copy",
            "b",
            "0",
            DistributedLine(["0", "0"], rc(1., 1., 1.)),
        ),
    ])?;
    let mut run = c.transient(Integration::BackwardEuler)?;
    assert!(run.settle_lines(&[("U", 1.)]).is_err());
    for bad in [
        vec![("bad", 1.)],
        vec![("U", f64::NAN)],
        vec![("U", 0.), ("U", 1.)],
    ] {
        assert!(run.launch_lines(&bad).is_err());
    }
    run.launch_lines(&[("U", 2.)])?;
    let drives = [("U", 1.), ("V", -0.5)];
    run.launch_lines(&drives)?;
    for time in [1e-10, 1e-4, 0.001, 0.03, 0.125, 0.25, 1., 8.] {
        let p = run.step(time, &drives)?;
        let [near, far] = p.line_currents("cab")?;
        let [own, other] = p.line_currents("copy")?;
        let (mut direct, mut cross) = (1., 1.);
        if time < 1e-3 {
            direct = (PI * time).sqrt().recip();
            cross = 0.;
        } else {
            for k in 1..100 {
                let e = 2. * (-time * (PI * f64::from(k)).powi(2)).exp();
                direct += e;
                cross += if k % 2 == 0 { e } else { -e };
            }
        }
        for (x, y) in [
            (near, 0.5_f64.mul_add(cross, direct)),
            (far, (-0.5_f64).mul_add(direct, -cross)),
            (own, -0.5 * direct),
            (other, 0.5 * cross),
            (p.current("R")?, 0.),
        ] {
            assert!(
                (x - y).abs() < 2e-11 * y.abs().max(1.),
                "{time} {x} expected {y}"
            );
        }
    }
    Ok(())
}

#[test]
fn scales_and_invalid_inputs() -> Result<(), Error> {
    for (r, c, len) in [(1e-3, 1e-12, 0.25), (50., 20e-9, 1.), (1e6, 1e-3, 4.)] {
        let tau = r * c * len * len;
        let circuit = Circuit::new([
            ("U", "a", "0", Voltage(0.)),
            ("cab", "a", "0", DistributedLine(["b", "0"], rc(r, c, len))),
        ])?;
        let mut run = circuit.transient(Integration::Trapezoidal)?;
        let step = Waveform::pulse(0., 1., 0., 0., 0., tau, 2. * tau)?;
        let p = run.advance_waveforms(tau * 1e-8, tau, &[("U", &step)])?;
        let expected = (PI * 1e-8).sqrt().recip();
        assert!(((p.line_currents("cab")?[0] * r).mul_add(len, -expected)).abs() < 1e-9);
        assert!(p.voltage("b")?.abs() < 1e-12);
        assert!(
            circuit
                .resume_transient(Integration::Trapezoidal, tau, [])
                .is_err()
        );
    }
    for g in [-0.1, f64::INFINITY, f64::NAN] {
        let model = Rlgc {
            conductance: g,
            ..rc(1., 1., 1.)
        };
        assert!(Circuit::new([("cab", "a", "0", DistributedLine(["b", "0"], model))]).is_err());
    }
    Ok(())
}

#[test]
fn ramp_approaches_the_ideal_step() -> Result<(), Error> {
    let circuit = Circuit::new([
        ("V", "in", "0", Voltage(0.)),
        (
            "cab",
            "in",
            "0",
            DistributedLine(["out", "0"], rc(1., 1., 1.)),
        ),
    ])?;
    for rise in [1e-2, 1e-4, 1e-6, 1e-8, 1e-10] {
        let v = Waveform::pulse(0., 1., 0., rise, 0., 1., 2.)?;
        let mut run = circuit.transient(Integration::Trapezoidal)?;
        let p = run.advance_waveforms(0.5, 1. / 128., &[("V", &v)])?;
        // A unit ramp is the average of delayed steps over its rise.
        let mut out = 1.;
        let mut current = 0.;
        for n in 0..10 {
            let k = (f64::from(n) + 0.5) * PI;
            let x = k * k * rise;
            let term = 2. * (-k * k * (0.5 - rise)).exp() * (-(-x).exp_m1()) / x;
            current += term;
            out -= if n % 2 == 0 { term / k } else { -term / k };
        }
        assert!((p.voltage("out")? - out).abs() < 2e-12);
        assert!((p.line_currents("cab")?[0] - current).abs() < 2e-12);
    }
    Ok(())
}

#[test]
fn matched_feeder_delays_a_diffusive_response_and_its_reflection() -> Result<(), Error> {
    // A matched lossless feeder imposes precisely the original Thevenin
    // source one flight later. The source sees no reflection for two.
    use tiara_spice::{
        Element::{Line, Resistor},
        TransmissionLine,
    };
    let cable = ("RC", "a", "0", DistributedLine(["b", "0"], rc(1., 1., 1.)));
    let input = ("V", "in", "0", Voltage(0.));
    let local = Circuit::new([input, ("Rs", "in", "a", Resistor(1.)), cable])?;
    let fed = Circuit::new([
        input,
        ("Rs", "in", "near", Resistor(1.)),
        (
            "T",
            "near",
            "0",
            Line(TransmissionLine {
                far: ["a", "0"],
                delay: 1.,
                impedance: 1.,
            }),
        ),
        cable,
    ])?;
    let wave = Waveform::pulse(0., 1., 0., 0., 0., 4., 8.)?;
    let sources = [("V", &wave)];
    let mut plain = local.transient(Integration::Trapezoidal)?;
    let mut delayed = fed.transient(Integration::Trapezoidal)?;
    let dt = 1. / 32.;
    for i in 1..=96 {
        let time = f64::from(i) * dt;
        let result = delayed.advance_waveforms(time, dt, &sources)?;
        if time <= 2. {
            assert!((result.voltage("near")? - 0.5).abs() < 2e-12);
        }
        if time <= 1. {
            assert!(result.voltage("b")?.abs() < 2e-12);
        } else {
            let expected = plain.advance_waveforms(time - 1., dt, &sources)?;
            for node in ["a", "b"] {
                assert!((result.voltage(node)? - expected.voltage(node)?).abs() < 2e-12);
            }
        }
    }
    Ok(())
}

#[test]
fn biased_lg_with_both_currents_imposed_retains_old_jumps() -> Result<(), Error> {
    for beta in [0.25_f64, 4., 25.] {
        let model = Rlgc {
            resistance: beta,
            inductance: 1.,
            conductance: 1.,
            length: 1.,
            ..Rlgc::default()
        };
        let circuit = Circuit::new([
            ("I", "0", "a", Current(0.25)),
            ("J", "0", "b", Current(-0.5)),
            ("cab", "a", "0", DistributedLine(["b", "0"], model)),
        ])?;
        let drives = [("I", 1.25), ("J", -1.)];
        let mut run = circuit.transient(Integration::Trapezoidal)?;
        run.launch_lines(&drives)?;
        // For inward currents the LG impedance has positive off-diagonal
        // q/sinh(q). Its poles at s = -beta - (k pi)^2 have alternating
        // residues. Add the decaying step terms to the final DC voltages.
        let q = beta.sqrt();
        let direct = q / q.tanh();
        let cross = q / q.sinh();
        for time in [0.001, 0.03, 0.124_999, 0.125, 0.25, 1., 8.] {
            let p = run.step(time, &drives)?;
            let mut a = 1.25_f64.mul_add(direct, -cross);
            let mut b = 1.25_f64.mul_add(cross, -direct);
            for k in 1..100 {
                let w2 = (PI * f64::from(k)).powi(2);
                let rate = beta + w2;
                let local = 2. * w2 / rate * (-time * rate).exp();
                let mutual = if k % 2 == 0 { local } else { -local };
                a += (-0.5_f64).mul_add(mutual, local);
                b += (-0.5_f64).mul_add(local, mutual);
            }
            assert!((p.voltage("a")? - a).abs() < 2e-11);
            assert!((p.voltage("b")? - b).abs() < 2e-11);
        }
    }
    Ok(())
}

#[test]
fn adaptive_step_shares_charge_flux_and_energy_after_retries() -> Result<(), Error> {
    let c = Circuit::new([
        ("V", "in", "0", Voltage(1.)),
        ("Cs", "in", "a", Capacitor(0.5)),
        ("rx", "a", "0", DistributedLine(["b", "0"], rc(1., 1., 1.))),
    ])?;
    let lg = Rlgc {
        length: 1.,
        inductance: 1.,
        conductance: 1.,
        ..Default::default()
    };
    let l = Circuit::new([
        ("I", "0", "a", Current(1.)),
        ("Lp", "a", "0", Inductor(0.5)),
        ("tx", "a", "0", DistributedLine(["0", "0"], lg)),
    ])?;
    let accuracy = tiara_spice::TransientAccuracy {
        relative: 1e-3,
        voltage: 1e-8,
        current: 1e-9,
    };
    let mut volts = c.transient_with_ic(Integration::Trapezoidal, &[])?;
    let mut amps = l.transient_with_ic(Integration::Trapezoidal, &[])?;
    let charged = volts.advance_adaptive(4., 1., &[], accuracy)?;
    let magnetized = amps.advance_adaptive(4., 1., &[], accuracy)?;
    assert!(charged.rejected_trials > 0 && magnetized.rejected_trials > 0);
    let [near, far] = magnetized.point.line_currents("tx")?;
    for (input, output) in [
        (charged.point.voltage("a")?, charged.point.voltage("b")?),
        (near, -far),
    ] {
        // For a unit step, source work equals the series charge or
        // shunt flux. At equilibrium the line is uniform, and half
        // the work remains as stored energy in the two elements.
        let work = 0.5 * (1. - input);
        let stored = work.mul_add(work, 0.5 * output * output);
        assert!((output - 1. / 3.).abs() < accuracy.relative);
        assert!((work - output).abs() < accuracy.relative);
        assert!(0.5_f64.mul_add(work, -stored).abs() < accuracy.relative);
    }
    Ok(())
}

// The capacitor charge equals the integral of the RC voltage in space.
// The inductor flux equals the integral of the dual LG current. The far
// field alone need not represent either quantity before equilibrium.
fn fine_grid(method: Integration, rate: u32) -> Result<[f64; 4], Error> {
    const RATIO: f64 = 0.5;
    let (rc_line, lg_line) = sharing_pair(RATIO)?;
    let modes = sharing_modes(RATIO);
    let mut volts = rc_line.transient_with_ic(method, &[])?;
    let mut amps = lg_line.transient_with_ic(method, &[])?;
    volts.launch_lines(&[])?;
    amps.launch_lines(&[])?;
    let mut peak = [0_f64; 4];
    // Both resolutions report the same instants. Clip steps at a
    // nonuniform sequence of times independently of the internal mesh.
    for j in 1..=2048 {
        let index = f64::from(j);
        let at = if j == 2048 {
            4.
        } else {
            0.25_f64.mul_add(index.sin(), index) / 512.
        };
        let ceiling = f64::from(rate).recip();
        let voltage = volts.advance_waveforms(at, ceiling, &[])?;
        let current = amps.advance_waveforms(at, ceiling, &[])?;
        let [near, far] = current.line_currents("cab")?;
        let charge = RATIO * (1. - voltage.voltage("a")?);
        let flux = RATIO * current.current("L0")?;
        let input = voltage.line_currents("cab")?[0];
        assert!((near - voltage.voltage("a")?).abs() < 1e-10);
        assert!((far + voltage.voltage("b")?).abs() < 1e-10);
        assert!((charge - flux).abs() < 1e-10);
        assert!((input - current.voltage("a")?).abs() < 1e-8);
        let dc = RATIO / (1. + RATIO);
        let mut reference = [dc, dc, dc, 0.];
        for &(pole, driven, remote) in &modes {
            let decay = (-pole * at).exp();
            reference[0] = driven.mul_add(decay, reference[0]);
            reference[1] = remote.mul_add(decay, reference[1]);
            // Integrate cos(k(1-x)) from x=0 to x=1, then differentiate
            // the stored quantity in time to get the endpoint current.
            let k = pole.sqrt();
            let stored = remote * (k.sin() / k) * decay;
            reference[2] += stored;
            reference[3] = pole.mul_add(-stored, reference[3]);
        }
        for (error, (measured, expected)) in peak
            .iter_mut()
            .zip([near, -far, flux, input].into_iter().zip(reference))
        {
            *error = error.max((measured - expected).abs());
        }
    }
    Ok(peak)
}

#[test]
fn fine_steps_refine_charge_flux_and_instantaneous_response() -> Result<(), Error> {
    for (method, bounds) in [
        (Integration::Trapezoidal, [7e-6, 6e-6, 3.5e-6, 2e-4]),
        (Integration::BackwardEuler, [9e-4, 7e-4, 4.5e-4, 8e-3]),
    ] {
        let coarse = fine_grid(method, 512)?;
        let fine = fine_grid(method, 1024)?;
        for ((new, old), limit) in fine.into_iter().zip(coarse).zip(bounds) {
            assert!(
                new < old && new < limit,
                "{method:?} coarse={coarse:?} fine={fine:?}"
            );
        }
    }
    Ok(())
}
