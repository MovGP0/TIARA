use super::{Approximation, Design, Elements, Realisation, Selectivity, Spec, TAU, calculate};

fn lowpass() -> Spec {
    Spec {
        selectivity: Selectivity::Lowpass,
        approximation: Approximation::Butterworth,
        realisation: Realisation::Passive,
        amplifier: None,
        series_first: true,
        pass_db: 1.,
        stop_db: 36.,
        pass_db2: None,
        stop_db2: None,
        edges: vec![1000., 3000.],
        resistance: 50.,
        capacitance: 1e-9,
        start_hz: 100.,
        stop_hz: 10_000.,
    }
}

fn near(value: f64, expected: f64) {
    assert!((value - expected).abs() < 1e-8, "{value} != {expected}");
}

#[test]
fn single_pole_matches_the_terminated_rl_or_rc_divider() -> Result<(), String> {
    let mut spec = lowpass();
    spec.pass_db = 10. * 2_f64.log10();
    spec.stop_db = 10. * 10_f64.log10();
    for series_first in [true, false] {
        spec.series_first = series_first;
        let design = calculate(&spec)?;
        assert_eq!(design.order, 1);
        let omega = TAU * spec.edges[0];
        let time_constant = match design.ladder[0].elements {
            Elements::L(l) if series_first => l / (2. * spec.resistance),
            Elements::C(c) if !series_first => c * spec.resistance / 2.,
            _ => return Err("Incorrect low-pass branch".into()),
        };
        near(time_constant * omega, 1.);
        let (db, phase) = design.response(spec.edges[0]);
        near(db, -spec.pass_db);
        near(phase, -45.);
    }
    Ok(())
}

// Independently propagate the voltage and current from a 1 V load back
// to the source. Neither the prototype poles nor band mapping enter here.
fn ladder_response(design: &Design, source: f64, hz: f64) -> (f64, f64) {
    let omega = TAU * hz;
    let (mut vr, mut vi) = (1., 0.);
    let (mut ir, mut ii) = (design.load.recip(), 0.);
    for branch in design.ladder.iter().rev() {
        let reactance = match branch.elements {
            Elements::L(l) => omega * l,
            Elements::C(c) => -1. / (omega * c),
            Elements::Series { l, c } => omega.mul_add(l, -1. / (omega * c)),
            Elements::Parallel { l, c } => 1. / omega.mul_add(-c, 1. / (omega * l)),
        };
        if branch.series {
            vr = reactance.mul_add(-ii, vr);
            vi = reactance.mul_add(ir, vi);
        } else {
            ir += vi / reactance;
            ii -= vr / reactance;
        }
    }
    vr = source.mul_add(ir, vr);
    vi = source.mul_add(ii, vi);
    (
        20. * (design.drive / vr.hypot(vi)).log10(),
        -vi.atan2(vr).to_degrees(),
    )
}

#[test]
fn both_ladders_reproduce_the_poles_and_satisfy_all_edges() -> Result<(), String> {
    for (selectivity, edges, passes) in [
        (Selectivity::Lowpass, vec![1000., 3000.], vec![0]),
        (Selectivity::Highpass, vec![1000., 3000.], vec![1]),
        (
            Selectivity::Bandpass,
            vec![1000., 2000., 4000., 9000.],
            vec![1, 2],
        ),
        (
            Selectivity::Bandstop,
            vec![1000., 2000., 4000., 9000.],
            vec![0, 3],
        ),
    ] {
        for approximation in [
            Approximation::Butterworth,
            Approximation::Chebyshev,
            Approximation::Elliptic,
            Approximation::InverseChebyshev,
        ] {
            for series_first in [true, false] {
                let spec = Spec {
                    selectivity,
                    approximation,
                    realisation: Realisation::Active,
                    series_first,
                    edges: edges.clone(),
                    ..lowpass()
                };
                let design = calculate(&spec)?;
                for hz in design.notches() {
                    assert!(design.response(hz).0 < -250.);
                }
                for (i, &hz) in edges.iter().enumerate() {
                    let db = design.response(hz).0;
                    if passes.contains(&i) {
                        near(db, -spec.pass_db);
                    } else {
                        assert!(db <= -spec.stop_db + 1e-8);
                    }
                }
                for hz in [100., 1100., 2050., 3200., 6400., 9950.] {
                    let (db, angle) = design.response(hz);
                    let (gain, phase) = ladder_response(&design, spec.resistance, hz);
                    near(db, gain);
                    near((angle - phase + 180.).rem_euclid(360.), 180.);
                }
            }
        }
    }
    Ok(())
}

#[test]
fn even_chebyshev_allows_dc_ripple_and_unity_peaks() -> Result<(), String> {
    let mut spec = lowpass();
    spec.approximation = Approximation::Chebyshev;
    let first = calculate(&spec)?;
    spec.series_first = false;
    let dual = calculate(&spec)?;
    near(first.load * dual.load, spec.resistance.powi(2));
    assert!(first.load > spec.resistance);
    for design in [first, dual] {
        assert_eq!(design.order, 4);
        near(design.response(0.).0, -spec.pass_db);
        near(design.response(spec.edges[0] * (TAU / 16.).cos()).0, 0.);
    }
    Ok(())
}

#[test]
fn odd_chebyshev_has_matched_terminations_and_no_dc_dip() -> Result<(), String> {
    let spec = Spec {
        approximation: Approximation::Chebyshev,
        stop_db: 30.,
        ..lowpass()
    };
    let design = calculate(&spec)?;
    assert_eq!(design.order, 3);
    near(design.load, spec.resistance);
    near(design.response(0.).0, 0.);
    near(
        ladder_response(&design, spec.resistance, spec.edges[0]).0,
        -spec.pass_db,
    );
    Ok(())
}

#[test]
fn bandstop_center_is_a_finite_display_floor() -> Result<(), String> {
    let spec = Spec {
        selectivity: Selectivity::Bandstop,
        edges: vec![1000., 2000., 4000., 9000.],
        ..lowpass()
    };
    let design = calculate(&spec)?;
    assert_eq!(design.order, 10);
    near(design.response(3000.).0, -600.);
    Ok(())
}

#[test]
fn invalid_masks_and_unavailable_families_fail_explicitly() {
    for (spec, name) in [
        (
            Spec {
                approximation: Approximation::InverseChebyshev,
                ..lowpass()
            },
            "Inverse Chebyshev",
        ),
        (
            Spec {
                approximation: Approximation::Elliptic,
                edges: vec![1000., 1000.0001],
                stop_db: 240.,
                ..lowpass()
            },
            "order",
        ),
        (
            Spec {
                edges: vec![1000., 1010.],
                ..lowpass()
            },
            "order",
        ),
        (
            Spec {
                edges: vec![1000., 1000.],
                ..lowpass()
            },
            "Edge",
        ),
        (
            Spec {
                edges: vec![f64::NAN, 3000.],
                ..lowpass()
            },
            "Edge",
        ),
        (
            Spec {
                selectivity: Selectivity::Bandpass,
                ..lowpass()
            },
            "four",
        ),
        (
            Spec {
                start_hz: 1100.,
                ..lowpass()
            },
            "Response",
        ),
        (
            Spec {
                pass_db: 36.,
                ..lowpass()
            },
            "attenuation",
        ),
        (
            Spec {
                resistance: 0.,
                ..lowpass()
            },
            "resistance",
        ),
        (
            Spec {
                realisation: Realisation::Active,
                capacitance: f64::INFINITY,
                ..lowpass()
            },
            "capacitance",
        ),
    ] {
        assert!(
            calculate(&spec).is_err_and(|reason| reason.contains(name)),
            "{name}"
        );
    }
}

#[test]
fn series_arms_and_resonant_shunt_follow_the_chain_matrix() -> Result<(), String> {
    // A series 1 H arm on each side of a 2 F + 1/8 H shunt gives
    // H(s) = (1+s²/4) / [(1+s)(1+s+1.25s²)] between 1 Ω ports.
    let terms = super::ladder::ladder(&[(1., 0.), (0.4, 0.8), (0.4, -0.8)], &[2.])?;
    assert_eq!(terms.len(), 3);
    for ((value, zero), (expected, resonance)) in
        terms
            .into_iter()
            .zip([(1., None), (2., Some(2.)), (1., None)])
    {
        assert!((value - expected).abs() < 1e-13);
        assert_eq!(zero, resonance);
    }
    Ok(())
}
