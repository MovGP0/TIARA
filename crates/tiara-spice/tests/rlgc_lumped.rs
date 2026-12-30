//! Exact time-local limits of the telegrapher equations (TIARA-klgf.31.7.7.3).
use tiara_spice::{
    Circuit,
    Element::{Current, DistributedLine, Resistor, Voltage},
    Error, Integration, Rlgc,
};
fn close(got: f64, want: f64) {
    assert!(
        (got - want).abs() < 2e-12 * (1. + want.abs()),
        "{got} vs {want}"
    );
}

#[test]
fn static_line_does_not_delay_or_remember_drives() -> Result<(), Error> {
    // Zc=20, gamma*l=1. The matched far end absorbs all incident power.
    let model = Rlgc {
        resistance: 2.,
        conductance: 0.005,
        length: 10.,
        ..Rlgc::default()
    };
    let c = Circuit::new([
        ("V", "a", "0", Voltage(1.)),
        ("ref", "r", "0", Voltage(3.)),
        ("O", "a", "0", DistributedLine(["b", "r"], model)),
        ("Rl", "b", "r", Resistor(20.)),
    ])?;
    for method in [
        Integration::BackwardEuler,
        Integration::Trapezoidal,
        Integration::Gear(3),
    ] {
        let mut t = c.transient(method)?;
        for (time, v) in [(1e-12, 2.), (1e-5, -1.), (1., 0.), (1.1, 3.)] {
            let p = t.step(time, &[("V", v)])?;
            let [near, far] = p.line_currents("O")?;
            let load = v * (-1_f64).exp();
            close(near, v / 20.);
            close(far, -load / 20.);
            close(p.voltage("b")?, 3. + load);
            close(p.current("ref")?, 0.);
        }
    }
    assert!(
        c.transient_with_ic(Integration::BackwardEuler, &[("O", 1.)])
            .is_err()
    );
    Ok(())
}

#[test]
fn series_flux_and_shunt_charge_follow_their_own_first_order_laws() -> Result<(), Error> {
    let series = Rlgc {
        length: 2.,
        resistance: 5.,
        inductance: 0.005,
        ..Rlgc::default()
    };
    let shunt = Rlgc {
        length: 2.,
        conductance: 0.005,
        capacitance: 0.5e-6,
        ..Rlgc::default()
    };
    // For a series RL line x is input current. For a shunt GC line
    // x is port voltage. Both solve storage*x' + loss*x = drive.
    for (model, source, load, loss, storage) in [
        (series, Voltage(0.), 90., 100., 0.01),
        (shunt, Current(0.), 100., 0.02, 1e-6),
    ] {
        let is_series = model.inductance > 0.;
        let [positive, negative] = if is_series { ["a", "0"] } else { ["0", "a"] };
        let c = Circuit::new([
            ("source", positive, negative, source),
            ("ref", "r", "0", Voltage(3.)),
            ("O", "a", "0", DistributedLine(["b", "r"], model)),
            ("Rl", "b", "r", Resistor(load)),
        ])?;
        for method in [Integration::BackwardEuler, Integration::Trapezoidal] {
            let mut sim = c.transient_with_ic(method, &[("O", 0.125)])?;
            let mut x = 0.125;
            let mut conjugate = 0.;
            let mut time = 0.;
            for (dt, drive) in [(1e-6, 1.), (3e-6, 1.), (2e-6, 0.2), (5e-6, 0.5)] {
                let trap = time > 0. && method == Integration::Trapezoidal;
                let coefficient: f64 = storage * (if trap { 2. } else { 1. }) / dt;
                let carry = if trap { conjugate } else { 0. };
                let offset = coefficient.mul_add(x, carry);
                let mut resumed = c.resume_transient(method, time, [("O", x, conjugate)])?;
                time += dt;
                x = (drive + offset) / (loss + coefficient);
                conjugate = (-loss).mul_add(x, drive);
                assert!(sim.step(time, &[("source", f64::NAN)]).is_err());
                for p in [
                    sim.step(time, &[("source", drive)])?,
                    resumed.step(time, &[("source", drive)])?,
                ] {
                    let v = if is_series { x * load } else { x };
                    let [input, output] = p.line_currents("O")?;
                    close(p.voltage("b")?, v + 3.);
                    close(input, if is_series { x } else { drive });
                    close(output, -v / load);
                    close(p.current("ref")?, 0.);
                }
            }
        }
    }
    Ok(())
}

#[test]
fn passive_decay_loses_only_the_energy_absorbed_by_the_load_and_line() -> Result<(), Error> {
    // Set L+R and C+G examples to have the same decay time constant.
    // Use SI values with tau = 1 second so the stored quantity equals x.
    let series = Rlgc {
        length: 1.,
        resistance: 0.5,
        inductance: 1.,
        ..Rlgc::default()
    };
    let shunt = Rlgc {
        length: 1.,
        conductance: 0.5,
        capacitance: 1.,
        ..Rlgc::default()
    };
    for (model, source, load) in [(series, Voltage(1.), 0.5), (shunt, Current(-1.), 2.)] {
        let circuit = Circuit::new([
            ("src", "a", "0", source),
            ("O", "a", "0", DistributedLine(["b", "0"], model)),
            ("R", "b", "0", Resistor(load)),
        ])?;
        for method in [
            Integration::BackwardEuler,
            Integration::Trapezoidal,
            Integration::Gear(2),
        ] {
            let mut last_error = f64::INFINITY;
            for count in [16, 32, 64, 128] {
                let mut sim = circuit.transient(method)?;
                let bias = sim.step(0.125, &[])?;
                let read = |pt: &tiara_spice::Point<'_, f64>| {
                    if model.inductance > 0. {
                        pt.current("O")
                    } else {
                        pt.voltage("a")
                    }
                };
                close(read(&bias)?, 1.);
                sim.restart();
                let mut state = 1_f64;
                let mut energy = 0.;
                let dt = 1_f64 / f64::from(count);
                for k in 1..=count {
                    let t = dt.mul_add(f64::from(k), 0.125);
                    let p = sim.step(t, &[("src", 0.)])?;
                    let next = read(&p)?;
                    assert!(next > 0. && next <= state);
                    if method == Integration::Trapezoidal && k > 1 {
                        // The trapezoidal energy identity uses midpoint power.
                        let power = state.midpoint(next).powi(2);
                        close(0.5 * (state.mul_add(state, -next.powi(2))), dt * power);
                    }
                    energy = dt.mul_add(state.powi(2).midpoint(next.powi(2)), energy);
                    state = next;
                }
                let err = (state - (-1_f64).exp()).abs();
                assert!(err < last_error * 0.55);
                last_error = err;
                assert!((state.powi(2).mul_add(0.5, energy) - 0.5).abs() < dt);
            }
        }
    }
    Ok(())
}

#[test]
fn external_trials_use_signed_reactive_offsets_and_reject_overflow() -> Result<(), Error> {
    for series in [true, false] {
        let model = if series {
            Rlgc {
                length: 2.,
                inductance: 1.,
                ..Rlgc::default()
            }
        } else {
            Rlgc {
                length: 2.,
                capacitance: 1.,
                ..Rlgc::default()
            }
        };
        let circuit = Circuit::new([
            (
                "src",
                "a",
                "0",
                if series { Voltage(1.) } else { Current(-1.) },
            ),
            ("O", "a", "0", DistributedLine(["b", "0"], model)),
            ("load", "b", "0", Resistor(1.)),
        ])?;
        for offset in [-2., 0., 2.] {
            // Both circuits satisfy 1 = x + (slope * 2 * x + offset).
            let point = circuit.transient_point(4., &[("O", offset)])?;
            close(point.voltage("b")?, (1. - offset) / 9.);
        }
        assert!(matches!(
            circuit.transient_point(f64::MAX, &[]),
            Err(Error::NonFinite)
        ));
        assert!(matches!(
            circuit.transient_point(1., &[("O", 0.); 2]),
            Err(Error::Duplicate(_))
        ));
        assert!(
            circuit
                .transient_point(1., &[("O", f64::INFINITY)])
                .is_err()
        );
    }
    Ok(())
}

#[test]
fn jumps_hold_series_current_and_shunt_voltage_at_either_port() -> Result<(), Error> {
    let series = Rlgc {
        resistance: 1.,
        inductance: 1.,
        length: 1.,
        ..Rlgc::default()
    };
    let shunt = Rlgc {
        conductance: 1.,
        capacitance: 1.,
        length: 1.,
        ..Rlgc::default()
    };
    let wave = tiara_spice::Waveform::pulse(0., 1., 1., 0., 0., 1., 4.)?;
    let sources = [("src", &wave)];
    for (driven, other) in [("a", "b"), ("b", "a")] {
        for guarded in [true, false] {
            let input = if guarded { "in" } else { driven };
            let mut rl = vec![
                ("src", "0", driven, Current(0.)),
                ("O", "a", "0", DistributedLine(["b", "0"], series)),
                ("short", other, "0", Voltage(0.)),
            ];
            let mut gc = vec![
                ("src", input, "0", Voltage(0.)),
                ("O", "a", "0", DistributedLine(["b", "0"], shunt)),
            ];
            if guarded {
                rl.push(("bypass", driven, "0", Resistor(1.)));
                gc.push(("feed", input, driven, Resistor(1.)));
            }
            for (parts, is_series) in [(rl, true), (gc, false)] {
                let c = Circuit::new(parts)?;
                for method in [
                    Integration::BackwardEuler,
                    Integration::Trapezoidal,
                    Integration::Gear(2),
                ] {
                    let mut run = c.transient(method)?;
                    if !guarded {
                        let mut original = run.clone();
                        let result = run.advance_waveforms(1.5, 0.125, &sources);
                        assert!(
                            matches!(result,Err(Error::InvalidValue(why)) if why.contains("jump"))
                        );
                        close(run.time(), 0.);
                        close(
                            run.step(0.5, &[])?.voltage(driven)?,
                            original.step(0.5, &[])?.voltage(driven)?,
                        );
                        continue;
                    }
                    let left = run.advance_waveforms(1., 0.25, &sources)?;
                    close(left.voltage(driven)?, 0.);
                    // First step after a corner uses Euler. Unit storage
                    // sees a unit drive and two units of total damping.
                    let h = 1. / 1024.;
                    let x = h / 2_f64.mul_add(h, 1.);
                    let right = run.advance_waveforms(1. + h, h, &sources)?;
                    let [near, far] = right.line_currents("O")?;
                    if is_series {
                        close(near, if driven == "a" { x } else { -x });
                        close(near + far, 0.);
                        close(right.voltage(driven)?, 1. - x);
                    } else {
                        close(right.voltage(driven)?, x);
                        close(right.voltage(other)?, x);
                        close(right.current("src")?, x - 1.);
                    }
                }
            }
        }
    }
    Ok(())
}
