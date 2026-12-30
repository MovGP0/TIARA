//! Caller-managed RC and LG diffusion: startup edges, rollback and DC limits.
use tiara_spice::{
    Circuit, DispersiveHistory,
    Element::{Capacitor, Current, DistributedLine, Resistor, Voltage},
    Error, Rlgc,
};

const TAU: f64 = 1e-6; // R C l^2 = L G l^2
const RC: Rlgc = Rlgc {
    resistance: 50.,
    capacitance: 20e-9,
    inductance: 0.,
    conductance: 0.,
    length: 1.,
};
const LG: Rlgc = Rlgc {
    inductance: 50e-6,
    conductance: 0.02,
    resistance: 0.,
    capacitance: 0.,
    length: 1.,
};
const T: f64 = 5e-9; // Z = 50 ohm, R/L != G/C
const WAVE: Rlgc = Rlgc {
    inductance: 250e-9,
    capacitance: 0.1e-9,
    resistance: 25.,
    conductance: 0.,
    length: 1.,
};

/// Source V behind `rs` (none when 0) into `model` loaded by Rl; `mixed` adds a dispersive branch at a.
fn build(v: f64, rs: f64, model: Rlgc, mixed: bool) -> Result<Circuit<'static>, Error> {
    let feed = if rs > 0. { "in" } else { "a" };
    let mut parts = vec![
        ("V", feed, "0", Voltage(v)),
        ("line", "a", "0", DistributedLine(["b", "0"], model)),
        ("Rl", "b", "0", Resistor(100.)),
    ];
    if rs > 0. {
        parts.push(("Rs", "in", "a", Resistor(rs)));
    }
    if mixed {
        parts.extend([
            ("wave", "a", "0", DistributedLine(["c", "0"], WAVE)),
            ("Rc", "c", "0", Resistor(50.)),
        ]);
    }
    Circuit::new(parts)
}

fn step(
    h: &DispersiveHistory,
    c: Circuit<'static>,
    t: f64,
) -> Result<tiara_spice::Point<'static, f64>, Error> {
    c.with_dispersive_inputs(h, t)?
        .transient_point(2. / (t - h.time()), &[])
}

#[test]
fn step_response_is_monotone_and_reaches_the_dc_divider() -> Result<(), Error> {
    // RC: series R = 50 ohm, so b = 100 / (50 + 50 + 100). LG: no series drop, shunt G = 1/50 ohm
    // in parallel with Rl gives 100/3 ohm after Rs = 50, so b = (100/3) / (50 + 100/3).
    for (model, dc) in [(RC, 0.5), (LG, 0.4)] {
        let off = build(0., 50., model, false)?;
        let on = || build(1., 50., model, false);
        let mut h = off
            .dispersive_history(Some(&off.op()?))?
            .ok_or(Error::NonFinite)?;
        let launch = h.launch_with_sample(on()?, &[("V", 1.)])?;
        assert!(launch.point.is_some());
        let mut last = 0.;
        let dt = TAU / 32.;
        for _ in 0..960 {
            let (t, corner, _) = h.boundary(h.time() + dt);
            let p = step(&h, on()?, t)?;
            let far = p.voltage("b")?;
            // Comparison principle: a step into a resting diffusive line never overshoots or reverses.
            assert!(
                far >= last - 1e-12 && far <= dc + 1e-12,
                "{far} after {last}"
            );
            last = far;
            h.accept(&p, corner)?;
        }
        assert!((last - dc).abs() < 1e-9, "{last} != {dc}");
    }
    Ok(())
}

#[test]
fn singular_rc_launch_hides_the_edge_sample() -> Result<(), Error> {
    let idle = build(0., 0., RC, true)?; // V forces node a directly: infinite RC current at t = 0+
    let on = || build(1., 0., RC, true);
    let mut h = idle.dispersive_history(None)?.ok_or(Error::NonFinite)?;
    let before = idle.with_dispersive_inputs(&h, 0.)?.op()?;
    h.launch(on()?, &[("V", 1.)])?;
    assert_eq!(h.time().to_bits(), 0f64.to_bits());
    assert!(
        h.accept(&before, true).is_err(),
        "pre-launch point must be stale"
    );
    // The right limit at the edge has no finite current: no solve may expose it.
    let edge = on()?.with_dispersive_inputs(&h, 0.)?;
    assert!(
        matches!(edge.op(),Err(Error::InvalidValue(msg)) if msg.contains("singular diffusive step"))
    );
    assert!(edge.transient_point(1., &[]).is_err());
    // Same right limit, no extra impulse or finite reading.
    assert!(h.launch_with_sample(on()?, &[("V", 1.)])?.point.is_none());
    let p = step(&h, on()?, T / 4.)?;
    assert!((p.voltage("a")? - 1.).abs() < 1e-14); // prescribed terminal
    // Early-time semi-infinite RC current. Even the nearest remote
    // image has exp(-TAU/(4t)) = exp(-200) here.
    let expected = 1. / (50. * (std::f64::consts::PI * T / (4. * TAU)).sqrt());
    assert!((p.current("line")? - expected).abs() < 1e-13);
    assert!(p.voltage("b")?.abs() < 1e-14);
    assert!(
        p.voltage("c")?.abs() < 1e-14,
        "dispersive front arrives only at T"
    );
    Ok(())
}

#[test]
fn refused_steps_and_discarded_trials_roll_back_mixed_lines() -> Result<(), Error> {
    for model in [RC, LG] {
        let off = build(0., 50., model, true)?;
        let on = || build(1., 50., model, true);
        let mut h = off
            .dispersive_history(Some(&off.op()?))?
            .ok_or(Error::NonFinite)?;
        let pristine = h.clone();
        let changed = Rlgc {
            length: 2.,
            ..model
        };
        assert!(
            h.launch(build(1., 50., changed, true)?, &[("V", 1.)])
                .is_err()
        );
        assert!(h.launch(on()?, &[("V", f64::NAN)]).is_err());
        assert!(
            build(1., 50., model, true)?
                .with_dispersive_inputs(&h, 2. * T)
                .is_err(),
            "skips the arrival at T"
        );
        h.launch(on()?, &[("V", 1.)])?;
        let mut reference = pristine;
        reference.launch(on()?, &[("V", 1.)])?;
        let (t, corner, _) = h.boundary(2. * T);
        assert!((t - T).abs() < 1e-23);
        let mut trial = h.clone();
        let tried = step(&trial, build(5., 50., model, true)?, t)?;
        trial.accept(&tried, corner)?;
        let kept = step(&h, on()?, t)?;
        let same = step(&reference, on()?, t)?;
        for node in ["a", "b", "c"] {
            assert_eq!(kept.voltage(node)?.to_bits(), same.voltage(node)?.to_bits());
        }
        h.accept(&kept, corner)?;
        assert!(h.accept(&tried, corner).is_err() && trial.accept(&kept, corner).is_err());
    }
    Ok(())
}

#[test]
fn lg_step_voltage_and_short_current_follow_the_heat_spectrum() -> Result<(), Error> {
    use std::f64::consts::PI;
    let build = |amp| {
        Circuit::new([
            ("I", "0", "a", Current(amp)),
            ("ref", "r", "0", Voltage(3.)),
            ("lg", "r", "r", DistributedLine(["a", "0"], LG)),
        ])
    };
    let base = build(0.01)?;
    let mut h = base
        .dispersive_history(Some(&base.op()?))?
        .ok_or(Error::NonFinite)?;
    assert!((LG.diffusion_time().ok_or(Error::NonFinite)? / TAU - 1.).abs() < 1e-14);
    let edge = build(0.01)?.with_dispersive_inputs(&h, 0.)?;
    assert!(edge.op_with(&[("I", 0.03)]).is_err());
    h.launch(build(0.01)?, &[("I", 0.03)])?;
    for s in [0.001, 0.01, 0.125, 0.3, 1., 2., 10.] {
        let p = step(&h, build(0.03)?, s * TAU)?;
        // A 20 mA increment with G = 20 mS scales the voltage response
        // to one volt. The imposed current adds to a steady 10 mA.
        let mut voltage = 0.;
        let mut transmitted = 1.;
        for k in 0..100 {
            let w = (f64::from(k) + 0.5) * PI;
            let decayed = 2. * (-w * w * s).exp();
            voltage += decayed;
            transmitted -= if k % 2 == 0 {
                decayed / w
            } else {
                -decayed / w
            };
        }
        let [short, drive] = p.line_currents("lg")?;
        assert!((p.voltage("a")? - voltage).abs() < 2e-11);
        assert!((transmitted.mul_add(0.02, short + 0.01)).abs() < 2e-13);
        assert!((drive - 0.03).abs() < 1e-14);
        h.accept(&p, false)?;
    }
    Ok(())
}

#[test]
fn startup_survives_compression_retries_and_cancelled_jumps() -> Result<(), Error> {
    let source = |v| build(v, 0., RC, false);
    let mut h = source(0.)?
        .dispersive_history(None)?
        .ok_or(Error::NonFinite)?;
    let dt = TAU / 32.;
    h.launch(source(1.)?, &[])?;
    let first = h.startup_limit(dt);
    assert!(first > 0. && first < dt);
    // Deliberately skip the suggested refinement. Compress the launch
    // into the old modes before asking for the next storage interval.
    for t in [0.125, 0.25, 0.4] {
        let sample = step(&h, source(1.)?, t * TAU)?;
        h.accept(&sample, false)?;
    }
    let later = h.startup_limit(dt);
    assert!(first < later && later < dt);
    let abandoned = step(&h, source(1.)?, h.time() + later)?;
    h.launch(source(0.)?, &[])?;
    assert!(h.startup_limit(dt) < later);
    assert!(h.accept(&abandoned, false).is_err());
    h.launch(source(1.)?, &[])?;
    assert_eq!(h.startup_limit(dt).to_bits(), later.to_bits());
    let settled = step(&h, source(1.)?, TAU)?;
    h.accept(&settled, false)?;
    assert_eq!(h.startup_limit(dt).to_bits(), dt.to_bits());
    Ok(())
}

#[test]
fn held_charge_survives_singular_startup_and_companion_changes() -> Result<(), Error> {
    const C: f64 = 10e-9;
    let build = |storage| {
        Circuit::new([
            ("U", "in", "0", Voltage(1.)),
            ("C", "in", "a", storage),
            ("line", "a", "0", DistributedLine(["b", "0"], RC)),
        ])
    };
    let base = build(Capacitor(C))?;
    let mut h = base.dispersive_history(None)?.ok_or(Error::NonFinite)?;
    // A capacitor left in the circuit would be open at DC, changing
    // the boundary. Hold its accepted voltage for a zero-duration solve.
    assert!(h.launch(base, &[]).is_err());
    h.launch(build(Voltage(0.))?, &[])?;
    let max_step = TAU / 256.;
    let mut charge = 0.;
    let mut voltage = 0.;
    let mut previous = 0.;
    let mut energy = 0.;
    let mut count = 0;
    for k in 0..2000 {
        let end = 4. * TAU;
        if h.time() >= end {
            break;
        }
        let (t, corner, jump) = h.startup_boundary(end, max_step)?;
        assert!(!corner && !jump);
        let slope = if k == 0 { 1. } else { 2. } / (t - h.time());
        let offset = (-slope).mul_add(charge, -previous);
        let p = build(Capacitor(C))?
            .with_dispersive_inputs(&h, t)?
            .transient_point(slope, &[("C", offset)])?;
        let current = p.current("C")?;
        charge = (1. - p.voltage("a")?) * C;
        voltage = p.voltage("b")?;
        // Source work = integral I dt for 1 V. The capacitor's change
        // in stored energy is Q^2/2C, leaving the rest for the line.
        energy = charge - charge * charge / (2. * C);
        assert!(energy >= -1e-18);
        previous = current;
        h.accept(&p, false)?;
        count += 1;
    }
    assert!(count > 1024 && count < 2000);
    assert!((voltage - 1. / 3.).abs() < 3e-5, "{voltage}");
    assert!((C.mul_add(voltage - 1., charge)).abs() < 1e-13);
    // At equilibrium half the work is dissipated by the line resistance.
    let loss = (0.5 * RC.capacitance * voltage).mul_add(-voltage, energy);
    assert!((charge.mul_add(-0.5, loss)).abs() < 5e-13);
    Ok(())
}

#[test]
fn mixed_ideal_wave_launch_returns_only_regular_waves() -> Result<(), Error> {
    let line = tiara_spice::TransmissionLine {
        far: ["out", "0"],
        impedance: 50.,
        delay: T,
    };
    let build = || {
        Circuit::new([
            ("V", "a", "0", Voltage(1.)),
            ("rc", "a", "0", DistributedLine(["b", "0"], RC)),
            ("T", "a", "0", tiara_spice::Element::Line(line)),
            ("Rl", "out", "0", Resistor(50.)),
        ])
    };
    let mut h = build()?.dispersive_history(None)?.ok_or(Error::NonFinite)?;
    assert!(h.launch(build()?, &[]).is_err());
    let bound = build()?.with_line_inputs([("T", [0., 0.])])?;
    let waves = h.launch(bound, &[])?;
    assert_eq!(waves.len(), 1);
    let (name, [sent, reflected]) = waves[0];
    assert_eq!(name, "T");
    assert!((sent - 2.).abs() < 1e-13 && reflected.abs() < 1e-13);
    Ok(())
}

#[test]
fn rejects_stale_bias_incompatible_bindings_and_switch_holds() -> Result<(), Error> {
    let model = || build(0., 0., RC, false);
    let base = model()?;
    assert!(base.dispersive_history(Some(&model()?.op()?)).is_err());
    let mut h = base.dispersive_history(None)?.ok_or(Error::NonFinite)?;
    for t in [-TAU, f64::INFINITY, f64::NAN] {
        assert!(model()?.with_dispersive_inputs(&h, t).is_err());
    }
    let flipped = Circuit::new([
        ("V", "a", "0", Voltage(1.)),
        ("line", "b", "0", DistributedLine(["a", "0"], RC)),
    ])?;
    assert!(flipped.with_dispersive_inputs(&h, TAU).is_err());
    assert!(
        build(0., 50., RC, false)?
            .with_dispersive_inputs(&h, 0.)
            .is_err()
    );
    assert!(
        build(1., 0., LG, false)?
            .with_dispersive_inputs(&h, TAU)
            .is_err()
    );
    let trial = model()?.with_dispersive_inputs(&h, TAU)?;
    assert!(trial.op().is_err());
    assert!(trial.noise("V", "b", "0").is_err());
    assert!(
        trial
            .transient_trial(TAU / 2., TAU.recip(), &[], &[], &[])
            .is_err()
    );
    assert!(
        trial
            .transient(tiara_spice::Integration::BackwardEuler)
            .is_err()
    );
    let point = trial.transient_point(TAU.recip(), &[])?;
    assert!(h.hold_until(TAU / 2.).is_err());
    h.accept(&point, false)?;
    assert!(h.accept(&point, false).is_err());
    assert!(model()?.with_dispersive_inputs(&h, TAU / 2.).is_err());
    Ok(())
}

#[test]
fn startup_boundary_respects_arrivals_and_leaves_history_untouched() -> Result<(), Error> {
    let circuit = || build(1., 0., RC, true);
    let mut history = circuit()?
        .dispersive_history(None)?
        .ok_or(Error::NonFinite)?;
    history.launch(circuit()?, &[])?;
    let step = TAU / 128.;
    let first = history.startup_limit(step);
    let report = 1.5 * first;
    let (trial, corner, jump) = history.startup_boundary(report, step)?;
    assert_eq!(trial.to_bits(), (report * 0.5).to_bits());
    assert!(!corner && !jump);
    let (retry, _, _) = history.startup_boundary(first / 8., step)?;
    assert_eq!(retry.to_bits(), (first / 8.).to_bits());
    for (end, width) in [
        (0., step),
        (-1., step),
        (f64::NAN, step),
        (f64::INFINITY, step),
        (T, 0.),
        (T, -1.),
        (T, f64::NAN),
        (T, f64::INFINITY),
    ] {
        assert!(history.startup_boundary(end, width).is_err());
    }
    assert_eq!(history.time().to_bits(), 0_f64.to_bits());
    // A discarded trial must not erase the pending corner. Intermediate
    // steps must not report it before the actual propagation time.
    let arrival = history.boundary(2. * T);
    assert!(arrival.1 && arrival.2);
    for _ in 0..256 {
        let (time, corner, jump) = history.startup_boundary(2. * T, step)?;
        assert!(time > history.time() && time <= arrival.0);
        let point = self::step(&history, circuit()?, time)?;
        history.accept(&point, corner)?;
        if corner {
            assert_eq!(time.to_bits(), arrival.0.to_bits());
            assert!(jump);
            assert!(history.startup_boundary(time, step).is_err());
            assert!(history.startup_boundary(2. * T, f64::MIN_POSITIVE).is_err());
            let (next, _, _) = history.startup_boundary(time.next_up(), step)?;
            assert_eq!(next.to_bits(), time.next_up().to_bits());
            return Ok(());
        }
        assert!(!jump);
    }
    Err(Error::NonFinite)
}

#[test]
fn short_runs_scale_the_startup_window_with_the_step_ceiling() -> Result<(), Error> {
    let mut history = build(0., 0., RC, false)?
        .dispersive_history(None)?
        .ok_or(Error::NonFinite)?;
    history.launch(build(1., 0., RC, false)?, &[])?;
    let dt = TAU / 1e9;
    let first = history.startup_limit(dt);
    assert!(first > 0. && first < dt);
    assert_eq!(
        history.startup_limit(dt / 2.).to_bits(),
        (first / 2.).to_bits()
    );
    // At a nonzero age, halving the ceiling must still refine the mesh.
    let point = step(&history, build(1., 0., RC, false)?, dt)?;
    history.accept(&point, false)?;
    let next = history.startup_limit(dt);
    assert!(first < next && next < dt);
    assert!(history.startup_limit(dt / 2.) < next);
    let point = step(&history, build(1., 0., RC, false)?, 1024. * dt)?;
    history.accept(&point, false)?;
    assert_eq!(history.startup_limit(dt).to_bits(), dt.to_bits());
    Ok(())
}
