use super::{Design, TAU};
use crate::filter_design::{Spec, math::calculate, tests::spec};
use crate::filter_report::{Approximation, Realisation, Selectivity};
use num_complex::Complex64;

fn compare(design: &Design, hz: f64) -> Result<(), String> {
    let s = Complex64::new(0., TAU * hz);
    let transfer = design.transfer_sections()?;
    let mut order = 0;
    let mut value = Complex64::new(transfer.gain, 0.);
    for (index, [b2, b1, b0, a2, a1, a0]) in transfer.sections.into_iter().enumerate() {
        assert!(a1 > 0. && a0 > 0.);
        if a2 == 0. {
            assert_eq!(index, 0);
            assert_eq!(b2, 0.);
            order += 1;
        } else {
            assert!(a2 > 0.);
            order += 2;
        }
        value *= ((b2 * s + b1) * s + b0) / ((a2 * s + a1) * s + a0);
    }
    assert_eq!(order, design.order);
    let (db, phase) = design.response(hz);
    let expected = Complex64::from_polar(10_f64.powf(db / 20.), phase.to_radians());
    // At a transmission zero the phase is undefined. Compare the
    // complex values to measure both gain and phase away from zeros.
    let error = (value - expected).norm();
    assert!(error < 1e-10, "{hz} Hz, {value} vs {expected}");
    Ok(())
}

#[test]
fn even_chebyshev_keeps_gain_separate_from_unity_dc_sections() -> Result<(), String> {
    let input = Spec {
        approximation: Approximation::Chebyshev,
        pass_db: 1.,
        stop_db: 36.,
        edges: vec![1000., 3000.],
        ..spec()
    };
    let design = calculate(&input)?;
    assert_eq!(design.order, 4);
    let transfer = design.transfer_sections()?;
    assert!(20_f64.mul_add(transfer.gain.log10(), input.pass_db).abs() < 1e-12);
    assert!(
        transfer
            .sections
            .iter()
            .all(|s| (s[2] / s[5] - 1.).abs() < 1e-12)
    );
    Ok(())
}

#[test]
fn exported_sections_match_every_family_at_edges_notches_and_across_bands() -> Result<(), String> {
    for (selectivity, edges) in [
        (Selectivity::Lowpass, vec![1000., 3000.]),
        (Selectivity::Highpass, vec![1000., 3000.]),
        (Selectivity::Bandpass, vec![1000., 2000., 4000., 9000.]),
        (Selectivity::Bandstop, vec![1000., 2000., 4000., 9000.]),
    ] {
        for approximation in [
            Approximation::Butterworth,
            Approximation::Chebyshev,
            Approximation::Elliptic,
            Approximation::InverseChebyshev,
        ] {
            let input = Spec {
                selectivity,
                approximation,
                realisation: Realisation::Active,
                pass_db: 1.,
                stop_db: 36.,
                edges: edges.clone(),
                start_hz: 1.,
                ..spec()
            };
            let design = calculate(&input)?;
            for hz in edges
                .iter()
                .copied()
                .chain(design.notches())
                .chain([100., 1100., 1900., 3000., 3800., 4500., 9800., 1e5])
            {
                compare(&design, hz)?;
            }
        }
    }
    Ok(())
}

#[test]
fn butterworth_sections_cover_odd_and_even_prototypes_and_widely_separated_poles()
-> Result<(), String> {
    for (selectivity, edges, order) in [
        (Selectivity::Lowpass, vec![1e3, 1e6], 1),
        (Selectivity::Highpass, vec![1e3, 1e6], 1),
        (Selectivity::Lowpass, vec![1e3, 1e4], 3),
        (Selectivity::Highpass, vec![1e3, 1e4], 3),
        (Selectivity::Bandpass, vec![100., 1e3, 2e3, 3e4], 4),
        (Selectivity::Bandstop, vec![1e3, 3e3, 3.5e3, 9e3], 6),
        (Selectivity::Bandpass, vec![1e-3, 0.01, 1e8, 1e9], 6),
        (Selectivity::Bandstop, vec![1e-3, 0.01, 1e8, 1e9], 6),
    ] {
        let input = Spec {
            selectivity,
            edges,
            start_hz: 1e-3,
            stop_hz: 1e10,
            ..spec()
        };
        let design = calculate(&input)?;
        assert_eq!(design.order, order);
        for hz in input.edges {
            compare(&design, hz)?;
        }
    }
    Ok(())
}
