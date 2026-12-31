//! Independent text records and round trips.

use super::*;
use crate::filter_design::{check, tests::spec};

// Hand-authored H(s) = 2 * 50/(s+50). Its pole is deliberately unrelated
// to the design limits so an accidental re-synthesis cannot pass.
const ONE: &[u8] = b"ADFDcABL\nBench \x96 A\n0\n1\n2\n800\n-95\n1\n2000\n-70\n0\n-2\n0\n-40\n0\n10\n0\n500\n0\n2\n0\n0\n50\n0\n1\n50\n";

#[test]
fn response_comes_from_stored_sections_and_gain() -> Result<(), String> {
    let file = read(ONE)?;
    assert_eq!(file.description, "Bench – A");
    assert_eq!(file.spec.realisation, Realisation::Passive);
    assert_eq!(file.spec.edges, [10., 500.]);
    assert_eq!(file.spec.start_hz, 1.);
    assert_eq!(file.spec.stop_hz, 2000.);
    for point in &file.points {
        let w = TAU * point.hz;
        let db = 20. * (100. / w.hypot(50.)).log10();
        assert!((point.db - db).abs() < 1e-10);
        assert!((point.phase + w.atan2(50.).to_degrees()).abs() < 1e-10);
    }
    assert_eq!(write(&file.spec, Some(ONE))?, ONE);
    let mut changed = file.spec;
    changed.start_hz = 0.1;
    changed.realisation = Realisation::Active;
    let bytes = write(&changed, Some(ONE))?;
    let after = read(&bytes)?;
    assert_eq!(file.sections, after.sections);
    assert_eq!(file.description, after.description);
    assert_eq!(after.spec.start_hz, 0.1);
    assert_eq!(after.gain, 2.);
    assert_eq!(after.spec.realisation, Realisation::Active);
    let rows = lines(&bytes).collect::<Vec<_>>();
    assert_eq!(rows[7], b" 1.00000000000000E-0001");
    assert_eq!(rows[1], b"Bench \x96 A");
    assert_eq!(&rows[4..7], &[b"2".as_slice(), b"800", b"-95"]);
    changed.edges[0] = 100.;
    let edited = read(&write(&changed, Some(ONE))?)?;
    assert_ne!(file.sections, edited.sections);
    assert_eq!(edited.spec.edges, [100., 500.]);
    assert_eq!(edited.gain, 1.);
    assert_matches_design(&edited)
}

fn assert_matches_design(filter: &Filter) -> Result<(), String> {
    let design = math::calculate(&filter.spec)?;
    assert_eq!(design.order, filter.order);
    for p in &filter.points {
        let (db, phase) = design.response(p.hz);
        let distance = |db: f64, phase: f64| {
            num_complex::Complex64::from_polar(10_f64.powf(db / 20.), phase.to_radians())
        };
        assert!(
            (distance(p.db, p.phase) - distance(db, phase)).norm() < 1e-8,
            "at {} Hz, stored {} dB, expected {db} dB",
            p.hz,
            p.db
        );
    }
    Ok(())
}

#[test]
fn unequal_limits_survive_check_save_and_reopen() -> Result<(), String> {
    let input = b"ADFDcACS\nBand reject\n1\n2\n1\n100000\n-80\n1\n200000\n-80\n0\n-2\n-1\n-31\n-44\n400\n10000\n1600\n2500\n1\n1\n0\n1\n1\n2\n1\n";
    let filter = read(input)?;
    assert_eq!(filter.spec.pass_db2, Some(1.));
    assert_eq!(filter.spec.stop_db2, Some(44.));
    assert_eq!(filter.spec.edges, [400., 1600., 2500., 10000.]);
    let preview = check(&filter.spec)?;
    for (i, p) in preview.edges.iter().enumerate() {
        if i == 0 || i == 3 {
            assert!(p.db >= -1.000_001);
        } else {
            assert!(p.db <= -43.999_999);
        }
    }
    let mut edit = filter.spec;
    edit.pass_db2 = Some(0.5);
    edit.stop_db2 = Some(51.);
    let output = write(&edit, Some(input))?;
    let reopened = read(&output)?;
    let fields = lines(&output).collect::<Vec<_>>();
    assert_eq!(fields[11], b"-2.00000000000000E+0000");
    assert_eq!(fields[12], b"-5.00000000000000E-0001");
    assert_eq!(fields[13], b"-3.10000000000000E+0001");
    assert_eq!(fields[14], b"-5.10000000000000E+0001");
    assert_matches_design(&reopened)?;
    edit.pass_db2 = Some(0.);
    assert!(check(&edit).is_err());
    edit.pass_db2 = None;
    edit.stop_db2 = Some(f64::NAN);
    assert!(write(&edit, None).is_err());
    Ok(())
}

#[test]
fn every_family_writes_complete_native_sections() -> Result<(), String> {
    for (code, shape, edges) in [
        ("L", Selectivity::Lowpass, vec![200., 800.]),
        ("H", Selectivity::Highpass, vec![200., 800.]),
        ("P", Selectivity::Bandpass, vec![100., 400., 1000., 5000.]),
        ("S", Selectivity::Bandstop, vec![100., 400., 1000., 5000.]),
    ] {
        for (family, approximation) in [
            ("B", Approximation::Butterworth),
            ("C", Approximation::Chebyshev),
            ("E", Approximation::Elliptic),
            ("I", Approximation::InverseChebyshev),
        ] {
            let input = Spec {
                selectivity: shape,
                edges: edges.clone(),
                approximation,
                realisation: Realisation::Active,
                start_hz: 1.,
                stop_hz: 1e5,
                stop_db2: (shape == Selectivity::Bandpass).then_some(65.),
                ..spec()
            };
            let output = write(&input, None)?;
            assert!(output.starts_with(format!("ADFDcA{family}{code}\r\n").as_bytes()));
            assert!(output.ends_with(b"\r\n"));
            let file = read(&output)?;
            assert_eq!(file.spec.edges, edges);
            if shape == Selectivity::Bandpass {
                assert_eq!(file.spec.stop_db2, Some(65.));
                assert_eq!(file.spec.pass_db2, None);
            }
            assert_matches_design(&file)?;
            assert_eq!(write(&file.spec, Some(&output))?, output);
        }
    }
    Ok(())
}

#[test]
fn incomplete_and_malformed_records_are_never_reused() {
    let data = lines(ONE).collect::<Vec<_>>();
    for cut in 0..data.len() {
        let partial = data[..cut].join(&b'\n');
        assert!(read(&partial).is_err());
        assert!(write(&spec(), Some(&partial)).is_err());
    }
    for (index, replacement) in [
        (0, "ADFDcIBL"),
        (0, "ADFDcAZL"),
        (0, "ADFDcABZ"),
        (2, "2"),
        (3, "0"),
        (3, "335"),
        (3, "2"),
        (3, "3"),
        (7, "-3"),
        (8, "100"),
        (10, "9"),
        (11, ""),
        (13, "NaN"),
        (15, "inf"),
        (17, "8"),
        (19, "1e400"),
        (21, "missing"),
        (23, "1"),
        (24, "0"),
    ] {
        let mut bad = data.clone();
        bad[index] = replacement.as_bytes();
        assert!(
            read(&bad.join(&b'\n')).is_err(),
            "row {} {replacement}",
            index + 1
        );
    }
    assert!(read(&[ONE, b"3\n"].concat()).is_err());
    assert!(read(&vec![0; MAX_BYTES + 1]).is_err());
}

// The four original examples are optional, local evidence only.
#[test]
fn local_analog_examples_preserve_coefficients_and_bytes() -> Result<(), String> {
    let Some(dir) = std::env::var_os("TIARA_DTB_EXAMPLES") else {
        return Ok(());
    };
    for (shape, suffix) in [
        (Selectivity::Lowpass, "LP"),
        (Selectivity::Highpass, "HP"),
        (Selectivity::Bandpass, "BP"),
        (Selectivity::Bandstop, "BS"),
    ] {
        let path = std::path::Path::new(&dir).join(format!("ANA_{suffix}_B_.DTB"));
        let bytes = std::fs::read(path).map_err(|why| why.to_string())?;
        let original = read(&bytes)?;
        assert_eq!(original.spec.selectivity, shape);
        assert_eq!(original.spec.approximation, Approximation::Butterworth);
        assert_eq!(original.spec.realisation, Realisation::Active);
        assert_eq!(original.sections.len(), 2);
        let transport = serde_json::to_string(&original.spec).unwrap();
        let mut settings: Spec = serde_json::from_str(&transport).unwrap();
        assert_eq!(write(&settings, Some(&bytes))?, bytes);
        check(&settings)?;
        settings.stop_db += 5.;
        let edited = read(&write(&settings, Some(&bytes))?)?;
        assert_ne!(original.sections, edited.sections);
        assert_matches_design(&edited)?;
    }
    Ok(())
}
