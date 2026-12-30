//! TIARA-klgf.26.3 and .4. Check capacitances, gains and charge history.
use tiara_spice::{
    Channel, Circuit, Complex64 as C,
    Element::{Mos1, Voltage},
    Error, Integration, Mos1Capacitances, Mos1Geometry, Mos1Model,
};

fn close(got: f64, want: f64) {
    assert!(
        (got - want).abs() < 1e-9_f64.mul_add(want.abs(), 1e-14),
        "{got:e} expected {want:e}"
    );
}
fn fixture(model: &Mos1Model, [d, g, s, b]: [f64; 4]) -> Result<Circuit<'static>, Error> {
    Circuit::new([
        ("D", "d", "0", Voltage(d)),
        ("G", "g", "0", Voltage(g)),
        ("S", "s", "0", Voltage(s)),
        ("B", "b", "0", Voltage(b)),
        ("M", "d", "s", Mos1("g", "b", *model)),
    ])
}

const BOTH: [(Channel, f64); 2] = [(Channel::N, 1.), (Channel::P, -1.)];
// Calculate epsilon_0 independently from the CODATA 2022 magnetic
// constant and the exact speed of light, allowing for tabular rounding.
const LIGHT_SPEED: f64 = 299_792_458.;
const MU_0: f64 = 1.256_637_061_27e-6;
const OXIDE: f64 = 3.9 / (MU_0 * LIGHT_SPEED * LIGHT_SPEED * 1e-7);

#[test]
fn oxide_thickness_controls_charge_but_only_implicit_kp() -> Result<(), Error> {
    let frequency = 1e8;
    let omega = std::f64::consts::TAU * frequency;
    for (channel, sign) in BOTH {
        for kp in [None, Some(40e-6)] {
            for factor in [1., 2.] {
                let model = Mos1Model {
                    channel,
                    vto: sign,
                    kp,
                    tox: factor * 1e-7,
                    mobility: 600.,
                    geometry: Mos1Geometry {
                        width: 10e-6,
                        length: 2e-6,
                        ..Default::default()
                    },
                    ..Default::default()
                };
                let biased = fixture(&model, [sign * 2., sign * 2., 0., 0.])?;
                let off = fixture(&model, [sign * 2., 0., 0., 0.])?;
                // Remove the unchanged body junction and numerical shunt.
                let current = biased.op()?.current("M")? - off.op()?.current("M")?;
                let [id, ig, _, _] = biased.ac(frequency, &[("G", C::ONE)])?.mos1_currents("M")?;
                // Saturation, 1 V overdrive. W/L is 5, mobility is 0.06 m²/(V s).
                let cox = OXIDE / factor;
                let gm = 5. * kp.unwrap_or(0.06 * cox);
                close(current, sign * 0.5 * gm);
                close(id.re, gm);
                close(ig.im, omega * (2. / 3.) * cox * 10e-6 * 2e-6);
            }
        }
    }
    Ok(())
}

#[test]
fn meyer_regions_and_physical_overlaps() -> Result<(), Error> {
    for (channel, sign) in BOTH {
        let model = Mos1Model {
            channel,
            vto: sign,
            phi: 0.8,
            tox: 1e-7,
            ld: 1e-6,
            geometry: Mos1Geometry {
                width: 20e-6,
                length: 7e-6,
                multiplier: 3.,
                ..Default::default()
            },
            capacitances: Mos1Capacitances {
                cgso: 1e-10,
                cgdo: 2e-10,
                cgbo: 3e-10,
                ..Default::default()
            },
            ..Default::default()
        };
        let oxide = OXIDE * 20e-6 * 5e-6 * 3.;
        let omega = std::f64::consts::TAU * 1e8;
        for (gate, drain, shares) in [
            (-0.1, 2., [0., 0., 1.]),
            (0.6, 2., [0., 0., 0.5]),
            (0.8, 2., [1. / 3., 0., 0.25]),
            (1., 2., [2. / 3., 0., 0.]),
            (2., 2., [2. / 3., 0., 0.]),
            (2., 0.5, [16. / 27., 10. / 27., 0.]),
            (2., 0., [0.5, 0.5, 0.]),
        ] {
            for reverse in [false, true] {
                let (d, s) = if reverse { (0., drain) } else { (drain, 0.) };
                let net = fixture(&model, [d, gate, s, 0.].map(|v| sign * v))?;
                let [id, ig, source, bulk] = net.ac(1e8, &[("G", C::ONE)])?.mos1_currents("M")?;
                let mut expected = shares.map(|f| oxide * f);
                if reverse {
                    expected.swap(0, 1);
                }
                for ((current, intrinsic), overlap) in [source, id, bulk]
                    .into_iter()
                    .zip(expected)
                    .zip([6e-15, 12e-15, 4.5e-15])
                {
                    close(-current.im, omega * (intrinsic + overlap));
                }
                close(ig.im + id.im + source.im + bulk.im, 0.);
            }
        }
        let p = fixture(&model, [3. * sign, 2. * sign, 0., 0.])?.op()?;
        close(
            p.current("M")?,
            sign.mul_add(3.03e-12, sign * 0.5 * 600. * 1e-4 * OXIDE * 12.),
        );
    }
    Ok(())
}

#[test]
fn all_ac_ports_match_dc_differences_in_both_directions() -> Result<(), Error> {
    for (channel, sign) in BOTH {
        let model = Mos1Model {
            channel,
            vto: sign,
            kp: Some(2e-4),
            gamma: 0.4,
            lambda: 0.05,
            rd: Some(30.),
            rs: Some(20.),
            ..Default::default()
        };
        for values in [
            [0.35, 2., 0., -0.1],
            [0., 2., 0.35, -0.1],
            [3., 2., 0., -0.1],
        ] {
            let dc = values.map(|v| v * sign);
            let net = fixture(&model, dc)?;
            for (i, port) in ["D", "G", "S", "B"].into_iter().enumerate() {
                let at = |delta: f64| {
                    let mut changed = dc;
                    changed[i] += delta;
                    fixture(&model, changed)?.op()?.mos1_currents("M")
                };
                let plus = at(1e-5)?;
                let minus = at(-1e-5)?;
                let ac = net.ac(1e3, &[(port, C::ONE)])?.mos1_currents("M")?;
                for j in 0..4 {
                    close(ac[j].re, (plus[j] - minus[j]) / 2e-5);
                    close(ac[j].im, 0.);
                }
            }
        }
    }
    Ok(())
}

#[test]
fn bulk_depletion_includes_sidewall_and_explicit_override() -> Result<(), Error> {
    let model = Mos1Model {
        geometry: Mos1Geometry {
            area: [2e-10, 3e-10],
            perimeter: [4e-5, 6e-5],
            multiplier: 2.,
            ..Default::default()
        },
        capacitances: Mos1Capacitances {
            cj: 0.01,
            cjsw: 1e-8,
            cbs: Some(1e-12),
            mjsw: 0.,
            ..Default::default()
        },
        ..Default::default()
    };
    for (body, scale) in [
        (-2.4, 0.5),
        (0., 1.),
        (0.4, 2_f64.sqrt()),
        (0.48, 1.1 * 2_f64.sqrt()),
    ] {
        let net = fixture(&model, [0., -1., 0., body])?;
        let [drain, gate, source, bulk] = net.ac(1e6, &[("B", C::ONE)])?.mos1_currents("M")?;
        let omega = std::f64::consts::TAU * 1e6;
        close(-drain.im, 2. * omega * scale.mul_add(2e-12, 4e-13));
        close(-source.im, 2. * omega * scale.mul_add(1e-12, 6e-13));
        close(gate.im, 0.);
        close(bulk.im, -drain.im - source.im);
    }
    Ok(())
}

#[test]
fn gate_bulk_overlap_retains_history_across_retry_and_restart() -> Result<(), Error> {
    for (channel, sign) in BOTH {
        let model = Mos1Model {
            channel,
            capacitances: Mos1Capacitances {
                cgbo: 1e-8,
                ..Default::default()
            },
            ..Default::default()
        };
        let net = fixture(&model, [0., sign, 0., 0.])?;
        for method in [Integration::BackwardEuler, Integration::Trapezoidal] {
            let mut run = net.transient(method)?;
            let mut previous = sign;
            let mut derivative = 0.;
            for (step, gate) in [(1, sign), (2, 0.), (3, -sign), (4, sign)] {
                let t = f64::from(step) * 1e-9;
                if step == 4 {
                    run.restart();
                }
                let mut copy = run.clone();
                assert!(run.step(t, &[("M", 2.)]).is_err());
                let point = run.step(t, &[("G", gate)])?;
                assert_eq!(copy.step(t, &[("G", gate)])?, point);
                let delta = (gate - previous) * 1e-3;
                derivative = if method == Integration::Trapezoidal && (2..4).contains(&step) {
                    2_f64.mul_add(delta, -derivative)
                } else {
                    delta
                };
                previous = gate;
                let [drain, ig, source, body] = point.mos1_currents("M")?;
                close(ig, derivative);
                close(body, -derivative);
                close(drain + source, 0.);
            }
        }
    }
    Ok(())
}

#[test]
fn initial_meyer_capacitance_and_body_charge_are_seeded() -> Result<(), Error> {
    for (channel, sign) in BOTH {
        let model = Mos1Model {
            channel,
            vto: sign,
            tox: 1e-7,
            kp: Some(1e-5),
            capacitances: Mos1Capacitances {
                cbs: Some(1e-12),
                ..Default::default()
            },
            ..Default::default()
        };
        let net = fixture(&model, [3. * sign, 2. * sign, 0., 0.])?;
        let mut run = net.transient_with_ic(Integration::BackwardEuler, &[])?;
        assert!(run.set_mos1_ic("M", f64::NAN, 0., 0.).is_err());
        assert!(run.set_mos1_ic("G", 0., 0., 0.).is_err());
        run.set_mos1_ic("M", 0., 3. * sign, -2.4 * sign)?;
        let point = run.step(1e-9, &[])?;
        // Accumulation to saturation. VGB falls from 2.4 to 2 V.
        let oxide = OXIDE * 1e-8;
        let gate_source = sign * oxide * 2. / 3. / 1e-9;
        let gate_body = -sign * oxide * 0.2 / 1e-9;
        // Q(-2.4) = 2 PB CBS (1 - sqrt(1 + 2.4/PB)).
        let body_source = sign * 1.6e-12 / 1e-9;
        let dc = net.op()?.mos1_currents("M")?;
        let currents = point.mos1_currents("M")?;
        for (i, want) in [
            0.,
            gate_body + gate_source,
            -gate_source - body_source,
            body_source - gate_body,
        ]
        .into_iter()
        .enumerate()
        {
            close(currents[i] - dc[i], want);
        }
        assert!(run.set_mos1_ic("M", 0., 0., 0.).is_err());
        let held = run.step(2e-9, &[])?.mos1_currents("M")?;
        for (actual, expected) in held.into_iter().zip(dc) {
            close(actual, expected);
        }
    }
    Ok(())
}

#[test]
fn dc_isolated_gate_holds_explicit_charge() -> Result<(), Error> {
    let model = Mos1Model {
        capacitances: Mos1Capacitances {
            cgso: 1e-8,
            ..Default::default()
        },
        ..Default::default()
    };
    let net = Circuit::new([("M", "0", "0", Mos1("g", "0", model))])?;
    assert!(matches!(
        net.transient(Integration::BackwardEuler),
        Err(Error::Singular(_))
    ));
    let mut run = net.transient_with_ic(Integration::BackwardEuler, &[])?;
    run.set_mos1_ic("M", 1.5, 0., 0.)?;
    close(run.step(1e-6, &[])?.voltage("g")?, 1.5);
    Ok(())
}

#[test]
fn forward_body_gain_is_the_derivative_of_the_threshold_extension() -> Result<(), Error> {
    for (channel, sign) in BOTH {
        let model = Mos1Model {
            channel,
            vto: sign,
            kp: Some(1e-3),
            gamma: 0.4,
            phi: 0.64,
            ..Default::default()
        };
        for reverse in [false, true] {
            let at = |body: f64| {
                let mut dc = [3., 2., 0., body];
                if reverse {
                    dc.swap(0, 2);
                }
                fixture(&model, dc.map(|v| sign * v))
            };
            let terminal = if reverse { 2 } else { 0 };
            let high =
                |v: f64| -> Result<f64, Error> { Ok(at(v)?.op()?.mos1_currents("M")?[terminal]) };
            // dVth/dVBS = -0.4 / (2 * sqrt(0.64)) = -0.25.
            // At 0.2 V forward bias the overdrive is 1.05 V.
            let expected = 0.25_f64.mul_add(1.05e-3, -1e-12);
            let slope = (high(0.20001)? - high(0.19999)?) / (sign * 2e-5);
            close(slope, expected);
            let gain = at(0.2)?.ac(1000., &[("B", C::ONE)])?.mos1_currents("M")?[terminal];
            close(gain.re, slope);
        }
    }
    Ok(())
}

#[test]
fn reverse_junction_is_continuous_across_three_thermal_voltages() -> Result<(), Error> {
    let model = Mos1Model {
        saturation_current: 1e-9,
        ..Default::default()
    };
    let vt = 1.380_649e-23 * 300.15 / 1.602_176_634e-19;
    let at = |v: f64| fixture(&model, [0., -1., 0., v]);
    let center = -3. * vt;
    let h = vt * 1e-4;
    let slope =
        (at(center - h)?.op()?.current("M")? - at(center + h)?.op()?.current("M")?) / (2. * h);
    let net = at(center)?;
    close(slope, 1e-9_f64.mul_add((-3_f64).exp() / vt, 1e-12));
    close(-net.ac(1000., &[("B", C::ONE)])?.current("M")?.re, slope);
    close(
        -net.op()?.current("M")?,
        1e-9_f64.mul_add((-3_f64).exp_m1(), center * 1e-12),
    );
    Ok(())
}

#[test]
fn weak_inversion_partitions_symmetrically_through_reversal() -> Result<(), Error> {
    let model = Mos1Model {
        vto: 1.,
        phi: 0.8,
        tox: 1e-7,
        ..Default::default()
    };
    let oxide = OXIDE * 1e-8;
    let omega = std::f64::consts::TAU * 1e6;
    // At -PHI/4 overdrive the gate couples to bulk and each end
    // of an unbiased channel through one quarter of the oxide value.
    for drain in [-1e-12, 0., 1e-12] {
        let net = fixture(&model, [drain, 0.8, 0., 0.])?;
        let [id, ig, source, body] = net.ac(1e6, &[("G", C::ONE)])?.mos1_currents("M")?;
        for current in [id, source, body] {
            close(-current.im, 0.25 * omega * oxide);
        }
        close(ig.im, 0.75 * omega * oxide);
    }
    Ok(())
}

#[test]
fn externally_timed_history_matches_native_trapezoidal_steps() -> Result<(), Error> {
    use tiara_spice::Mos1Step;
    for (channel, sign) in BOTH {
        let model = Mos1Model {
            channel,
            vto: sign,
            tox: 1e-7,
            capacitances: Mos1Capacitances {
                cgso: 1e-8,
                cgdo: 2e-8,
                cgbo: 1e-8,
                cbs: Some(1e-12),
                cbd: Some(3e-12),
                ..Default::default()
            },
            ..Default::default()
        };
        let mut previous = Mos1Step::default();
        let original = fixture(&model, [0.; 4])?;
        let mut run = original.transient(Integration::Trapezoidal)?;
        for (i, bias) in [[2., 3., -0.1], [0.5, 0.2, -0.4], [0.1, 0., 0.]]
            .into_iter()
            .enumerate()
        {
            let now = bias.map(|v| sign * v);
            let actual = run.step(
                [1e-9, 2e-9, 3e-9][i],
                &[("G", now[0]), ("D", now[1]), ("B", now[2])],
            )?;
            let circuit = fixture(&model, [now[1], now[0], 0., now[2]])?;
            let slope = if i == 0 { 1e9 } else { 2e9 };
            let external = circuit.transient_point_with_mos1(slope, &[], &[("M", previous)])?;
            for (value, expected) in external
                .mos1_currents("M")?
                .into_iter()
                .zip(actual.mos1_currents("M")?)
            {
                close(value, expected);
            }
            let changes = model.charge_changes(previous.voltage, now)?;
            previous.carry = std::array::from_fn(|j| slope.mul_add(changes[j], -previous.carry[j]));
            previous.voltage = now;
        }
        assert!(
            original
                .transient_point_with_mos1(1e9, &[], &[("M", previous); 2])
                .is_err()
        );
        assert!(
            original
                .transient_point_with_mos1(1e9, &[], &[("G", previous)])
                .is_err()
        );
    }
    Ok(())
}
