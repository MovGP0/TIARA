//! Accuracy and scheduling across many flights of a lossy line.
use tiara_spice::{
    Circuit,
    Element::{Capacitor, DistributedLine, Resistor, Voltage},
    Error, Integration, Rlgc, TransientAccuracy, Waveform,
};

const LINE: Rlgc = Rlgc {
    resistance: 1.,
    inductance: 1.,
    conductance: 0.,
    capacitance: 1.,
    length: 1.,
};

#[test]
fn long_adaptive_ramp_reaches_the_dc_divider() -> Result<(), Error> {
    let circuit = Circuit::new([
        ("V", "in", "0", Voltage(0.)),
        ("Rs", "in", "a", Resistor(1.)),
        ("line", "a", "0", DistributedLine(["b", "0"], LINE)),
        ("Rl", "b", "0", Resistor(1.)),
    ])?;
    let ramp = Waveform::pulse(0., 1., 0.25, 2., 1., 120., f64::INFINITY)?;
    let mut run = circuit.transient(Integration::Trapezoidal)?;
    let accuracy = TransientAccuracy {
        relative: 1e-4,
        voltage: 1e-6,
        current: 1e-6,
    };
    let start = std::time::Instant::now();
    let result = run.advance_adaptive(96., 0.25, &[("V", &ramp)], accuracy)?;
    let load = result.point.voltage("b")?;
    eprintln!(
        "96 flights, {} accepted, {} rejected, {load} V in {:?}",
        result.accepted_steps,
        result.rejected_trials,
        start.elapsed()
    );
    assert!((load - 1. / (2. + LINE.resistance)).abs() < 1e-4);
    Ok(())
}

#[test]
fn continuous_arrivals_keep_the_order_of_an_independent_rc() -> Result<(), Error> {
    let source = ("V", "in", "0", Voltage(0.));
    let r = ("R", "in", "x", Resistor(1.));
    let c = ("C", "x", "0", Capacitor(1.));
    let alone = Circuit::new([source, r, c])?;
    let with_line = Circuit::new([
        source,
        r,
        c,
        ("Rs", "in", "a", Resistor(1.)),
        ("line", "a", "0", DistributedLine(["b", "0"], LINE)),
        ("Rl", "b", "0", Resistor(1.)),
    ])?;
    let ramp = Waveform::pulse(0., 1., 0.25, 0.5, 1., 10., f64::INFINITY)?;
    let sources = [("V", &ramp)];
    for adaptive in [false, true] {
        let voltage = |circuit: &Circuit<'_>| -> Result<f64, Error> {
            let mut run = circuit.transient(Integration::Trapezoidal)?;
            let p = if adaptive {
                let accuracy = TransientAccuracy {
                    relative: 0.1,
                    voltage: 0.1,
                    current: 0.1,
                };
                run.advance_adaptive(3., 0.125, &sources, accuracy)?.point
            } else {
                run.advance_waveforms(3., 0.125, &sources)?
            };
            p.voltage("x")
        };
        assert!((voltage(&alone)? - voltage(&with_line)?).abs() < 1e-13);
    }
    Ok(())
}

// Two matched paths share a source. The differential load voltage is
// a pulse exactly one clock tick wide even though each source is a step.
#[test]
fn parallel_paths_preserve_a_one_tick_differential_pulse() -> Result<(), Error> {
    let longer = Rlgc {
        length: 1_f64.next_up().next_up(),
        ..LINE
    };
    let circuit = Circuit::new([
        ("V", "in", "0", Voltage(0.)),
        ("Ra", "in", "a", Resistor(1.)),
        ("A1", "a", "0", DistributedLine(["b", "0"], LINE)),
        ("A2", "b", "0", DistributedLine(["c", "0"], LINE)),
        ("Rc", "c", "0", Resistor(1.)),
        ("Rd", "in", "d", Resistor(1.)),
        ("B1", "d", "0", DistributedLine(["e", "0"], LINE)),
        ("B2", "e", "0", DistributedLine(["f", "0"], longer)),
        ("Rf", "f", "0", Resistor(1.)),
    ])?;
    let step = Waveform::pulse(0., 1., 0.25, 0., 0., 10., f64::INFINITY)?;
    let sources = [("V", &step)];
    let first = 2.25_f64;
    let peak = 0.5 * (-1_f64).exp();
    for adaptive in [false, true] {
        let mut run = circuit.transient(Integration::Trapezoidal)?;
        for (t, before, after) in [(first, 0., peak), (first.next_up(), peak, 0.)] {
            let left = if adaptive {
                run.advance_adaptive(t, 0.5, &sources, TransientAccuracy::default())?
                    .point
            } else {
                run.advance_waveforms(t, 0.5, &sources)?
            };
            assert!(run.line_jump());
            let right = run.settle_lines(&[("V", 1.)])?;
            for (p, want) in [(left, before), (right, after)] {
                let got = p.voltage("c")? - p.voltage("f")?;
                assert!((got - want).abs() < 2e-13, "{adaptive} {t} {got} vs {want}");
            }
        }
    }
    Ok(())
}

#[test]
fn narrow_continuous_peak_survives_two_splices() -> Result<(), Error> {
    let circuit = Circuit::new([
        ("V", "in", "0", Voltage(0.)),
        ("Rs", "in", "a", Resistor(1.)),
        ("A", "a", "0", DistributedLine(["b", "0"], LINE)),
        ("B", "b", "0", DistributedLine(["c", "0"], LINE)),
        ("C", "c", "0", DistributedLine(["d", "0"], LINE)),
        ("Rl", "d", "0", Resistor(1.)),
    ])?;
    let rise = 2_f64.powi(-20);
    let triangle = Waveform::pulse(0., 1., 0.25, rise, rise, 0., f64::INFINITY)?;
    let mut run = circuit.transient(Integration::Trapezoidal)?;
    let at = 3.25 + rise;
    let v = run
        .advance_waveforms(at, 0.17, &[("V", &triangle)])?
        .voltage("d")?;
    // The front receives one half of the source and attenuates over
    // three lengths. The area under the rising ramp is O(rise).
    let front = 0.5 * (-1.5_f64).exp();
    assert!((v - front).abs() < rise, "{v}");
    Ok(())
}
