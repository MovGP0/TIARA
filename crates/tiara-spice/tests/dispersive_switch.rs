//! Reflection and timing checks for a switched, genuinely dispersive line.
use tiara_spice::{
    Circuit,
    Element::{Capacitor, Current, DistributedLine, Resistor, Voltage},
    Error, Integration, Rlgc, Switch, SwitchControl, SwitchModel, TransientAccuracy, Waveform,
};

// One second of flight, unit wave impedance and exp(-1/2) front transmission.
// At DC the series path is 1 + 1 + 3 ohms, so the load starts at 3/5 V.
const LINE: Rlgc = Rlgc {
    length: 1.,
    inductance: 1.,
    capacitance: 1.,
    resistance: 1.,
    conductance: 0.,
};

fn cable(control: SwitchControl<'static>, band: f64, cap: f64) -> Result<Circuit<'static>, Error> {
    let load = Switch {
        control,
        initially_on: false,
        model: SwitchModel {
            on_resistance: 1.,
            off_resistance: 3.,
            threshold: 0.5,
            hysteresis: band,
        },
    };
    Circuit::new([
        ("V", "in", "0", Voltage(1.)),
        ("Rs", "in", "a", Resistor(1.)),
        ("line", "a", "0", DistributedLine(["b", "0"], LINE)),
        ("load", "b", "0", tiara_spice::Element::Switch(load)),
        ("C", "b", "0", Capacitor(cap)),
        ("ctl", "ctl", "0", Voltage(0.)),
        ("I", "0", "sense", Current(0.)),
        ("meter", "sense", "0", Voltage(0.)),
    ])
}

#[test]
fn both_load_jumps_return_to_the_matched_source_after_one_flight() -> Result<(), Error> {
    let c = cable(SwitchControl::Voltage("ctl", "0"), 0.125, 0.)?;
    let mut run = c.transient(Integration::Trapezoidal)?;
    let pulse = Waveform::pulse(0., 1., 0.25, 0., 0., 0.5, 4.)?;
    let sources = [("ctl", &pulse)];
    let mut changes = Vec::new();
    for (at, level) in [(0.25, 1.), (0.75, 0.)] {
        let before = run.advance_waveforms(at, 0.13, &sources)?;
        let after = run.settle_lines(&[("ctl", level)])?;
        let dv = after.voltage("b")? - before.voltage("b")?;
        let di = after.current("load")? - before.current("load")?;
        // Incident voltage is continuous, hence delta(V + Z I) = 0.
        assert!((dv + di).abs() < 1e-12);
        assert!(if level > 0. { dv < -0.19 } else { dv > 0.1 });
        changes.push((at, dv));
    }
    for (at, dv) in changes {
        let before = run.advance_waveforms(at + 1., 0.13, &sources)?;
        assert!(run.line_jump());
        let after = run.settle_lines(&[])?;
        let returned = after.voltage("a")? - before.voltage("a")?;
        assert!((dv.mul_add(-(-0.5_f64).exp(), returned)).abs() < 1e-12);
    }
    Ok(())
}

#[test]
fn ramp_crossing_inside_a_step_launches_at_the_hysteresis_threshold() -> Result<(), Error> {
    let c = cable(SwitchControl::Current("meter"), 0.125, 0.)?;
    let ramp = Waveform::pwl([(0., 0.), (1., 1.), (2., 0.)])?;
    let sources = [("I", &ramp)];
    // The sensing current crosses 5/8 A on the rise and 3/8 A on the fall.
    // Avoid placing a report or waveform corner at either crossing.
    for adaptive in [false, true] {
        let mut run = c.transient(Integration::Gear(2))?;
        let mut sample = |at| {
            if adaptive {
                Ok(run
                    .advance_adaptive(
                        at,
                        0.4,
                        &sources,
                        TransientAccuracy {
                            relative: 1e-3,
                            voltage: 1e-6,
                            current: 1e-6,
                        },
                    )?
                    .point)
            } else {
                run.advance_waveforms(at, 0.4, &sources)
            }
        };
        assert!(sample(0.9)?.switches().is_on("load")?);
        assert!(sample(1.5)?.switches().is_on("load")?);
        let before = sample(1.625 - 1e-9)?;
        let after = sample(1.625 + 1e-9)?;
        // Before the return the source end stays at 4/5 V. At the load,
        // V+I=4/5 V, so changing R from 3 to 1 drops V from 3/5 to 2/5.
        assert!((before.voltage("a")? - 0.8).abs() < 1e-11);
        assert!((0.2_f64.mul_add((-0.5_f64).exp(), after.voltage("a")? - 0.8)).abs() < 1e-8);
        assert!(!after.switches().is_on("load")?);
    }
    Ok(())
}

#[test]
fn right_limit_keeps_charge_and_switch_memory_in_the_hold_band() -> Result<(), Error> {
    let c = cable(SwitchControl::Voltage("ctl", "0"), 0.125, 2.)?;
    let mut run = c.transient(Integration::Trapezoidal)?;
    for level in [1., 0.5, 0.375] {
        let p = run.settle_lines(&[("ctl", level)])?;
        assert!(p.switches().is_on("load")?);
        assert!((p.voltage("b")? - 0.6).abs() < 1e-12);
        assert!((p.current("C")? + 0.4).abs() < 1e-12);
    }
    Ok(())
}

#[test]
fn arriving_front_drives_its_own_load_switch() -> Result<(), Error> {
    let c = cable(SwitchControl::Voltage("b", "0"), 0., 0.)?;
    let mut run = c.transient_with_ic(Integration::Trapezoidal, &[])?;
    let source = Waveform::pwl([(0., 2.), (3., 2.)])?;
    let before = run.advance_waveforms(1., 0.25, &[("V", &source)])?;
    assert!(!before.switches().is_on("load")?);
    assert!(before.voltage("b")?.abs() < 1e-14);
    let after = run.settle_lines(&[("V", 2.)])?;
    // The incoming step closes the load. With both ends matched the
    // resulting step is half the source voltage times the front loss.
    assert!(after.switches().is_on("load")?);
    assert!((after.voltage("b")? - (-0.5_f64).exp()).abs() < 1e-12);
    Ok(())
}

#[test]
fn oscillating_feedback_rolls_back_even_after_a_localized_crossing() -> Result<(), Error> {
    let c = cable(SwitchControl::Voltage("b", "ctl"), 0., 0.)?;
    // The default control would chatter at DC. Start from an empty line
    // and disable feedback until after the first wave arrives.
    let mut run = c.transient_with_ic(Integration::Trapezoidal, &[])?;
    let safe = Waveform::pwl([(0., 2.), (3., 2.)])?;
    run.advance_waveforms(1.1, 0.1, &[("ctl", &safe)])?;
    let mut clean = run.clone();
    let fall = Waveform::pwl([(0., 2.), (1.1, 2.), (1.5, -1.)])?;
    assert!(matches!(
        run.advance_waveforms(1.6, 0.1, &[("ctl", &fall)]),
        Err(Error::NoConvergence(_))
    ));
    assert_eq!(run.time().to_bits(), clean.time().to_bits());
    let retry = run.advance_waveforms(2.6, 0.1, &[("ctl", &safe)])?;
    let expected = clean.advance_waveforms(2.6, 0.1, &[("ctl", &safe)])?;
    for node in ["a", "b"] {
        assert_eq!(
            retry.voltage(node)?.to_bits(),
            expected.voltage(node)?.to_bits()
        );
    }
    Ok(())
}
