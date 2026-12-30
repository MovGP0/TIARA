//! Switch edges and localized crossings at diffusive RC and dual LG ports.
use std::f64::consts::PI;
use tiara_spice::{
    Circuit,
    Element::{Current, DistributedLine, Resistor, Voltage},
    Error, Integration, Point, Rlgc, Switch, SwitchControl, SwitchModel, Transient,
    TransientAccuracy, Waveform,
};

// Unit diffusion time. RC holds its port voltages, the LG dual its port currents.
const RC: Rlgc = Rlgc {
    resistance: 1.,
    capacitance: 1.,
    length: 1.,
    inductance: 0.,
    conductance: 0.,
};
const LG: Rlgc = Rlgc {
    inductance: 1.,
    conductance: 1.,
    length: 1.,
    resistance: 0.,
    capacitance: 0.,
};
const ACC: TransientAccuracy = TransientAccuracy {
    relative: 1e-4,
    voltage: 1e-9,
    current: 1e-9,
};
type P = Point<'static, f64>;

/// RC: 1 V behind `rs` (direct when 0). LG: 1 A imposed. Load at b is 1 ohm on, 3 off.
fn line(
    lg: bool,
    rs: f64,
    control: SwitchControl<'static>,
    band: f64,
) -> Result<Circuit<'static>, Error> {
    let model = SwitchModel {
        on_resistance: 1.,
        off_resistance: 3.,
        threshold: 0.5,
        hysteresis: band,
    };
    let feed = if lg {
        ("I", "0", "m", Current(1.))
    } else {
        ("V", if rs > 0. { "in" } else { "m" }, "0", Voltage(1.))
    };
    let mut parts = vec![
        feed,
        ("meter", "m", "a", Voltage(0.)),
        ("ctl", "ctl", "0", Voltage(0.)),
        (
            "line",
            "a",
            "0",
            DistributedLine(["b", "0"], if lg { LG } else { RC }),
        ),
        (
            "load",
            "b",
            "0",
            tiara_spice::Element::Switch(Switch {
                control,
                initially_on: false,
                model,
            }),
        ),
    ];
    if !lg && rs > 0. {
        parts.push(("Rs", "in", "m", Resistor(rs)));
    }
    Circuit::new(parts)
}
/// [held, dual] at b: (voltage, far current) for RC, swapped for LG.
fn held(lg: bool, p: &P) -> Result<[f64; 2], Error> {
    let (v, far) = (p.voltage("b")?, p.line_currents("line")?[1]);
    Ok(if lg { [far, v] } else { [v, far] })
}
fn sample(
    run: &mut Transient<'_, 'static>,
    at: f64,
    adaptive: bool,
    s: &[(&str, &Waveform)],
) -> Result<P, Error> {
    if adaptive {
        Ok(run.advance_adaptive(at, 0.4, s, ACC)?.point)
    } else {
        run.advance_waveforms(at, 0.4, s)
    }
}

#[test]
fn switch_edge_is_finite_keeps_the_held_quantity_and_spares_the_source_end() -> Result<(), Error> {
    for lg in [false, true] {
        let c = line(lg, 1., SwitchControl::Voltage("ctl", "0"), 0.)?;
        let mut run = c.transient(Integration::Trapezoidal)?;
        let before = run.advance_waveforms(0.25, 1. / 16., &[])?;
        let after = run.settle_lines(&[("ctl", 1.)])?;
        let ([u0, w0], [u1, w1]) = (held(lg, &before)?, held(lg, &after)?);
        // DC: RC divider 3/(1+1+3); LG node v(1 + 1/3) = 1 A, so 1/4 A reaches the load.
        assert!((u0.abs() - if lg { 0.25 } else { 0.6 }).abs() < 1e-12);
        // Ohm's law across 3 -> 1 ohm with the held quantity fixed: w scales by 3 or 1/3.
        assert!(after.switches().is_on("load")? && (u1 - u0).abs() < 1e-14);
        assert!(w0.mul_add(if lg { -1. / 3. } else { -3. }, w1).abs() < 1e-12);
        // Diffusion has no instantaneous transmission: port a sees nothing yet.
        assert!((after.voltage("a")? - before.voltage("a")?).abs() < 1e-14);
        assert!((after.line_currents("line")?[0] - before.line_currents("line")?[0]).abs() < 1e-14);
    }
    Ok(())
}

#[test]
fn ramp_crossing_is_localized_on_both_schedules_and_survives_restart() -> Result<(), Error> {
    let ramp = Waveform::pwl([(0., 0.), (2., 2.)])?;
    let s = [("ctl", &ramp)];
    for (lg, adaptive) in [(false, false), (false, true), (true, false), (true, true)] {
        let c = line(lg, 1., SwitchControl::Voltage("ctl", "0"), 0.125)?;
        let mut run = c.transient(Integration::Gear(2))?;
        assert!(
            !sample(&mut run, 0.5, adaptive, &s)?
                .switches()
                .is_on("load")?
        );
        // ctl passes 5/8 inside a step: no report or waveform corner sits there.
        let before = sample(&mut run, 0.625 - 1e-9, adaptive, &s)?;
        let after = sample(&mut run, 0.625 + 1e-9, adaptive, &s)?;
        assert!(!before.switches().is_on("load")? && after.switches().is_on("load")?);
        let ([u0, w0], [u1, w1]) = (held(lg, &before)?, held(lg, &after)?);
        // Semi-infinite Neumann response: a dual jump dw moves u by dw 2 sqrt(t/pi), t <= 2 ns.
        assert!(
            (w1 - w0).abs() > 0.1 && (u1 - u0).abs() <= (w1 - w0).abs() * 2. * (2e-9 / PI).sqrt()
        );
        let mut kept = run.clone();
        run.restart();
        assert_eq!(run.time().to_bits(), kept.time().to_bits());
        // No lumped storage: dropping derivative history must not move the diffusive state.
        let (p, q) = (
            sample(&mut run, 1.5, adaptive, &s)?,
            sample(&mut kept, 1.5, adaptive, &s)?,
        );
        assert!((held(lg, &p)?[0] - held(lg, &q)?[0]).abs() < 1e-12);
        assert!(
            c.resume_transient(Integration::Gear(2), run.time(), [])
                .is_err()
        );
    }
    Ok(())
}

#[test]
fn oscillating_feedback_rolls_back_both_schedules() -> Result<(), Error> {
    // When ctl reaches zero, the divider wants to turn on at 0.6 V
    // and turn off at 1/3 V. No stable right limit exists.
    let circuit = Circuit::new([
        ("V", "in", "0", Voltage(1.)),
        ("R", "in", "out", Resistor(2.)),
        ("ctl", "ctl", "0", Voltage(0.5)),
        (
            "load",
            "out",
            "0",
            tiara_spice::Element::Switch(Switch {
                control: SwitchControl::Voltage("out", "ctl"),
                model: SwitchModel {
                    on_resistance: 1.,
                    off_resistance: 3.,
                    threshold: 0.5,
                    hysteresis: 0.,
                },
                initially_on: false,
            }),
        ),
        ("Rin", "in", "a", Resistor(1.)),
        ("rc", "a", "0", DistributedLine(["b", "0"], RC)),
    ])?;
    let waveform = Waveform::pwl([(0., 0.5), (1., 0.5), (1.5, 0.)])?;
    for adaptive in [false, true] {
        let mut run = circuit.transient(Integration::Trapezoidal)?;
        sample(&mut run, 0.75, adaptive, &[])?;
        let mut clean = run.clone();
        let err = sample(&mut run, 1.6, adaptive, &[("ctl", &waveform)]);
        assert!(matches!(err, Err(Error::NoConvergence(_))));
        assert_eq!(run.time().to_bits(), clean.time().to_bits());
        let a = sample(&mut run, 1.7, adaptive, &[])?;
        let b = sample(&mut clean, 1.7, adaptive, &[])?;
        assert_eq!(a.voltage("b")?.to_bits(), b.voltage("b")?.to_bits());
    }
    Ok(())
}

#[test]
fn unbounded_edges_are_refused_by_name_and_never_shifted() -> Result<(), Error> {
    for (lg, drive) in [(false, ("V", 2.)), (true, ("I", 2.))] {
        let c = line(lg, 0., SwitchControl::Voltage("ctl", "0"), 0.)?;
        let mut run = c.transient(Integration::BackwardEuler)?;
        run.advance_waveforms(0.25, 1. / 16., &[])?;
        let clean = run.clone();
        let edge = [drive, ("ctl", 1.)];
        assert!(
            matches!(run.settle_lines(&edge), Err(Error::InvalidValue(m)) if m.contains("singular diffusive step"))
        );
        let (p, q) = (run.clone().step(0.5, &[])?, clean.clone().step(0.5, &[])?);
        assert_eq!(p.voltage("b")?.to_bits(), q.voltage("b")?.to_bits());
        run.launch_lines(&edge)?; // skips the infinite right limit; later samples are finite
        let p = run.step(0.25 + 1e-6, &edge)?;
        assert!(p.switches().is_on("load")? && held(lg, &p)?.iter().all(|x| x.is_finite()));
        // A switch must not read the unbounded quantity: RC port current, LG port voltage.
        let sense = if lg {
            SwitchControl::Voltage("a", "0")
        } else {
            SwitchControl::Current("meter")
        };
        let unsafe_circuit = line(lg, 0., sense, 0.)?;
        let mut guarded = unsafe_circuit.transient_with_ic(Integration::BackwardEuler, &[])?;
        assert!(
            matches!(guarded.launch_lines(&[drive]), Err(Error::InvalidValue(m)) if m.contains("load: unbounded switch control"))
        );
        assert_eq!(guarded.time().to_bits(), 0_f64.to_bits());
        let mut history = c
            .dispersive_history(Some(&c.op()?))?
            .ok_or(Error::NonFinite)?;
        assert!(
            matches!(history.hold_until(0.5), Err(Error::InvalidValue(m)) if m.contains("diffusive switch crossing"))
        );
    }
    Ok(())
}
