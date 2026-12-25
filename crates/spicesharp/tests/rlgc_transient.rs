//! Distortionless distributed line transients (TIARA-klgf.31.7.6).
//!
//! With R/L = G/C every frequency travels with the same delay
//! len·sqrt(LC), impedance sqrt(L/C) and attenuation exp(-len·sqrt(RG)).
//! These networks are resistive and driven by piecewise linear sources
//! whose corners lie on a grid of a quarter delay. Every wave is then
//! piecewise linear with corners on the same grid, so interpolation between
//! accepted samples is exact and each accepted point has a closed form.
use spicesharp::{
    Circuit,
    Element::{DistributedLine, Line, Resistor, Voltage},
    Error, Integration, Point, Rlgc, TransmissionLine,
};

const INDUCTANCE: f64 = 250e-9;
const CAPACITANCE: f64 = 100e-12;
const LENGTH: f64 = 2.;
/// Characteristic impedance in ohms.
const Z: f64 = 50.;
/// Grid points per one-way delay.
const M: i32 = 4;
const STEPS: i32 = 20;
const REFERENCE: f64 = 3.;
const METHODS: [Integration; 3] = [
    Integration::BackwardEuler,
    Integration::Trapezoidal,
    Integration::Gear(2),
];
/// Drive at each grid point. Index 0 is the DC bias, which also holds
/// for all earlier time. The largest magnitude is 4 V.
const NEAR: [f64; 21] = [
    1., 1., 3., 3., -2., 0.5, 0.5, 0.5, 4., 4., 4., 4., 0., 0., 1., 2., 2., 2., 2., 2., 2.,
];
const FAR: [f64; 21] = [
    -1., -1., -1., 2., 2., 2., 0., 0., -3., -3., 1.5, 1.5, 1.5, 1.5, 0., 0., 0., 2., 2., 2., 2.,
];
/// Total attenuation in nepers.
const LOSSES: [f64; 5] = [0., 1e-10, 0.5, 4., 50.];

/// A 50 ohm line of length 2 whose total attenuation is `loss` nepers.
const fn distortionless(loss: f64) -> Rlgc {
    let per_metre = loss / LENGTH;
    Rlgc {
        resistance: Z * per_metre,
        inductance: INDUCTANCE,
        conductance: per_metre / Z,
        capacitance: CAPACITANCE,
        length: LENGTH,
    }
}

/// Exact traveling-wave constants of a distortionless line.
struct Wave {
    delay: f64,
    impedance: f64,
    transfer: f64,
}

impl Wave {
    fn of(line: Rlgc) -> Self {
        Self {
            delay: line.length * (line.inductance * line.capacitance).sqrt(),
            impedance: (line.inductance / line.capacitance).sqrt(),
            transfer: (-line.length * (line.resistance * line.conductance).sqrt()).exp(),
        }
    }

    fn time(&self, n: i32) -> f64 {
        f64::from(n) * self.delay / f64::from(M)
    }
}

/// Drive at grid index n, holding the DC bias before time zero.
fn at(drive: &[f64], n: i32) -> f64 {
    usize::try_from(n).map_or(drive[0], |i| drive[i])
}

fn close(got: f64, want: f64, scale: f64, what: &str) {
    assert!(
        (got - want).abs() <= 1e-11 * scale,
        "{what}: {got} vs {want}"
    );
}

/// Near voltage, differential far voltage and both inward port currents.
fn ports(point: &Point<'_, f64>, far_return: &str) -> Result<[f64; 4], Error> {
    let [near_current, far_current] = point.line_currents("O")?;
    Ok([
        point.voltage("a")?,
        point.voltage("b")? - point.voltage(far_return)?,
        near_current,
        far_current,
    ])
}

fn check(got: [f64; 4], want: [f64; 4], scales: [f64; 4], what: &str) {
    for (k, ((g, w), s)) in got.into_iter().zip(want).zip(scales).enumerate() {
        close(g, w, s, &format!("{what} port value {k}"));
    }
}

/// Matched source at the near end, far end returned to ground.
fn single_ended(line: Rlgc, load: Option<f64>) -> Result<(Circuit<'static>, f64), Error> {
    let mut parts = vec![
        ("V", "in", "0", Voltage(NEAR[0])),
        ("Rs", "in", "a", Resistor(Z)),
        ("O", "a", "0", DistributedLine(["b", "0"], line)),
    ];
    let gamma = match load {
        None => 1.,
        Some(0.) => {
            parts.push(("short", "b", "0", Voltage(0.)));
            -1.
        }
        Some(r) => {
            parts.push(("RL", "b", "0", Resistor(r)));
            (r - Z) / (r + Z)
        }
    };
    Ok((Circuit::new(parts)?, gamma))
}

/// A matched source launches s(t). The far end sees A s(t - TD) and
/// reflects gamma times it, which returns as gamma A² s(t - 2 TD).
fn reflected(wave: &Wave, gamma: f64, n: i32) -> [f64; 4] {
    let transfer = wave.transfer;
    let launched = at(&NEAR, n);
    let arriving = transfer * at(&NEAR, n - M);
    let near_v = (gamma * transfer * transfer).mul_add(at(&NEAR, n - 2 * M), launched) * 0.5;
    [
        near_v,
        1_f64.midpoint(gamma) * arriving,
        (launched - near_v) / Z,
        (gamma - 1.) * arriving / (2. * Z),
    ]
}

/// Matched sources at both ends with a 3 V reference at the far port.
fn two_way(element: &spicesharp::Element<'static>) -> Result<Circuit<'static>, Error> {
    Circuit::new([
        ("V", "in", "0", Voltage(NEAR[0])),
        ("Rs", "in", "a", Resistor(Z)),
        ("Vref", "ref", "0", Voltage(REFERENCE)),
        ("Vfar", "in2", "ref", Voltage(FAR[0])),
        ("Rf", "in2", "b", Resistor(Z)),
        ("O", "a", "0", *element),
    ])
}

/// Each matched end sees half its own drive plus the attenuated wave
/// launched from the other end one delay earlier.
fn crossing(wave: &Wave, n: i32) -> [f64; 4] {
    let (near_drive, far_drive) = (at(&NEAR, n), at(&FAR, n));
    let near_v = wave.transfer.mul_add(at(&FAR, n - M), near_drive) * 0.5;
    let far_v = wave.transfer.mul_add(at(&NEAR, n - M), far_drive) * 0.5;
    [
        near_v,
        far_v,
        (near_drive - near_v) / Z,
        (far_drive - far_v) / Z,
    ]
}

fn drives(n: i32) -> [(&'static str, f64); 2] {
    [("V", at(&NEAR, n)), ("Vfar", at(&FAR, n))]
}

#[test]
fn matched_drive_arrives_delayed_attenuated_and_echoes_from_the_load() -> Result<(), Error> {
    for loss in LOSSES {
        let line = distortionless(loss);
        let wave = Wave::of(line);
        close(wave.impedance, Z, Z, "impedance");
        close(wave.delay, 10e-9, 10e-9, "delay");
        close(wave.transfer, (-loss).exp(), (-loss).exp(), "attenuation");
        let t = wave.transfer;
        // Far-end values are relative to the transmission so that 50 Np
        // still checks the arriving wave rather than rounding noise.
        let scales = [4., 4. * t, 4. / Z, 4. * t / Z];
        for load in [Some(Z), Some(150.), Some(10.), None, Some(0.)] {
            let (circuit, gamma) = single_ended(line, load)?;
            let what = format!("loss {loss}, load {load:?}");
            check(
                ports(&circuit.op()?, "0")?,
                reflected(&wave, gamma, 0),
                scales,
                &format!("{what} at DC"),
            );
            for method in METHODS {
                let mut sim = circuit.transient(method)?;
                // NEAR changes at index 2, but the far end must hold its DC
                // prehistory until index 2 + M, and the echo reaches the
                // near end only at index 2 + 2M.
                for n in 1..=STEPS {
                    let point = sim.step(wave.time(n), &[("V", at(&NEAR, n))])?;
                    check(
                        ports(&point, "0")?,
                        reflected(&wave, gamma, n),
                        scales,
                        &format!("{what}, {method:?}, step {n}"),
                    );
                }
            }
        }
    }
    Ok(())
}

#[test]
fn waves_cross_in_both_directions_with_dc_prehistory_on_a_floating_return() -> Result<(), Error> {
    let scales = [4., 4., 4. / Z, 4. / Z];
    for loss in LOSSES {
        let line = distortionless(loss);
        let wave = Wave::of(line);
        let circuit = two_way(&DistributedLine(["b", "ref"], line))?;
        let dc = circuit.op()?;
        check(
            ports(&dc, "ref")?,
            crossing(&wave, 0),
            scales,
            &format!("loss {loss} DC"),
        );
        close(dc.current("Vref")?, 0., 1e-3, "return current at DC");
        for method in METHODS {
            let mut sim = circuit.transient(method)?;
            for n in 1..=STEPS {
                let point = sim.step(wave.time(n), &drives(n))?;
                let what = format!("loss {loss}, {method:?}, step {n}");
                check(ports(&point, "ref")?, crossing(&wave, n), scales, &what);
                // The far port current returns through its own terminal.
                close(point.current("Vref")?, 0., 1e-3, &what);
            }
        }
    }
    Ok(())
}

fn same(a: &Point<'_, f64>, b: &Point<'_, f64>) -> Result<(), Error> {
    for node in ["in", "a", "ref", "in2", "b"] {
        assert_eq!(
            a.voltage(node)?.to_bits(),
            b.voltage(node)?.to_bits(),
            "{node}"
        );
    }
    assert_eq!(
        a.line_currents("O")?.map(f64::to_bits),
        b.line_currents("O")?.map(f64::to_bits)
    );
    Ok(())
}

#[test]
fn rejected_and_abandoned_trials_do_not_advance_the_line() -> Result<(), Error> {
    let scales = [4., 4., 4. / Z, 4. / Z];
    let line = distortionless(0.5);
    let wave = Wave::of(line);
    let circuit = two_way(&DistributedLine(["b", "ref"], line))?;
    for method in METHODS {
        let mut sim = circuit.transient(method)?;
        for n in 1..=6 {
            sim.step(wave.time(n), &drives(n))?;
        }
        let mut reference = sim.clone();
        // Beyond one delay the incoming wave is not yet known.
        let beyond = wave.delay.mul_add(1.5, wave.time(6));
        assert!(sim.step(beyond, &[("V", 9.)]).is_err());
        assert!(sim.step(wave.time(6), &drives(6)).is_err());
        assert!(sim.step(wave.time(5), &drives(5)).is_err());
        assert!(sim.step(wave.time(7), &[("V", f64::NAN)]).is_err());
        assert!(sim.step(wave.time(7), &[("V", 1.), ("V", 2.)]).is_err());
        // An accepted step on a copy that is then discarded, as an
        // adaptive controller would after rejecting a larger interval.
        let mut trial = sim.clone();
        let point = trial.step(wave.time(8), &[("V", 9.), ("Vfar", -9.)])?;
        let near_v = wave.transfer.mul_add(at(&FAR, 4), 9.) * 0.5;
        let far_v = wave.transfer.mul_add(at(&NEAR, 4), -9.) * 0.5;
        check(
            ports(&point, "ref")?,
            [near_v, far_v, (9. - near_v) / Z, (-9. - far_v) / Z],
            scales,
            &format!("{method:?} abandoned trial"),
        );
        drop(trial);
        for n in 7..=STEPS {
            let point = sim.step(wave.time(n), &drives(n))?;
            same(&point, &reference.step(wave.time(n), &drives(n))?)?;
            check(
                ports(&point, "ref")?,
                crossing(&wave, n),
                scales,
                &format!("{method:?} after rejections, step {n}"),
            );
        }
    }
    Ok(())
}

#[test]
fn lossless_limit_matches_the_ideal_line_and_tiny_losses_survive() -> Result<(), Error> {
    let lossless = distortionless(0.);
    let wave = Wave::of(lossless);
    let ideal = two_way(&Line(TransmissionLine {
        far: ["b", "ref"],
        impedance: wave.impedance,
        delay: wave.delay,
    }))?;
    let exact = two_way(&DistributedLine(["b", "ref"], lossless))?;
    let tiny_line = distortionless(1e-10);
    let tiny_transfer = Wave::of(tiny_line).transfer;
    let tiny = two_way(&DistributedLine(["b", "ref"], tiny_line))?;
    for method in METHODS {
        let mut ideal_sim = ideal.transient(method)?;
        let mut exact_sim = exact.transient(method)?;
        let mut tiny_sim = tiny.transient(method)?;
        for n in 1..=STEPS {
            let time = wave.time(n);
            let reference = ports(&ideal_sim.step(time, &drives(n))?, "ref")?;
            let distributed = ports(&exact_sim.step(time, &drives(n))?, "ref")?;
            let lossy = ports(&tiny_sim.step(time, &drives(n))?, "ref")?;
            let what = format!("{method:?}, step {n}");
            check(distributed, reference, [4., 4., 4. / Z, 4. / Z], &what);
            check(
                distributed,
                crossing(&wave, n),
                [4., 4., 4. / Z, 4. / Z],
                &what,
            );
            // 1e-10 Np must change each port voltage by exactly
            // (A - 1) / 2 times the wave launched one delay earlier.
            let shift = (tiny_transfer - 1.) * 0.5;
            for (k, other) in [(0, &FAR), (1, &NEAR)] {
                let want = shift * at(other, n - M);
                let got = lossy[k] - distributed[k];
                assert!(
                    (got - want).abs() <= 1e-14,
                    "{what} port {k}: shift {got} vs {want}"
                );
            }
        }
    }
    Ok(())
}

#[test]
fn an_external_history_is_attenuated_once_at_arrival() -> Result<(), Error> {
    let line = distortionless(0.5);
    let (circuit, _) = single_ended(line, Some(Z))?;
    assert!(circuit.transient_point(1e9, &[]).is_err());
    let bound = circuit.with_line_inputs([("O", [4., 6.])])?;
    let p = bound.transient_point(1e9, &[])?;
    let gain = (-0.5_f64).exp();
    close(p.voltage("a")?, gain.mul_add(2., 0.5), 1., "near");
    close(p.voltage("b")?, gain * 3., 1., "far");
    let (wave, ratio) = line.distortionless(["b", "0"]).ok_or(Error::NonFinite)?;
    close(ratio, gain, 1., "attenuation");
    let [a, b] = p.outgoing_waves("O", ["a", "0"], wave)?;
    close(a, 1., 1., "next launch");
    close(b, 0., 1., "no reflection");
    Ok(())
}

#[test]
fn zero_storage_starts_empty_and_diffusive_limits_stay_distinct() -> Result<(), Error> {
    let cable = distortionless(0.5);
    let (circuit, _) = single_ended(cable, Some(Z))?;
    let mut sim = circuit.transient_with_ic(Integration::BackwardEuler, &[])?;
    let delay = Wave::of(cable).delay;
    close(
        sim.step(delay * 0.5, &[])?.voltage("b")?,
        0.,
        1.,
        "unfilled line",
    );
    close(
        sim.step(delay * 1.5, &[])?.voltage("b")?,
        0.5 * (-0.5_f64).exp(),
        1.,
        "first arrival",
    );
    for model in [
        Rlgc {
            conductance: cable.conductance * (1. + 1e-10),
            ..cable
        },
        Rlgc {
            resistance: 1e-40,
            ..distortionless(0.)
        },
        Rlgc {
            inductance: 0.,
            ..cable
        },
        Rlgc {
            capacitance: 0.,
            ..cable
        },
    ] {
        assert!(model.distortionless(["b", "0"]).is_none());
        let (c, _) = single_ended(model, Some(Z))?;
        let result = c.transient(Integration::BackwardEuler);
        if model.inductance > 0. && model.capacitance > 0. {
            let mut t = result?;
            let at = t.step(0.5 * delay, &[])?;
            close(
                at.voltage("b")?,
                c.op()?.voltage("b")?,
                1.,
                "steady dispersive line",
            );
        } else {
            assert!(result.is_err());
        }
    }
    Ok(())
}
