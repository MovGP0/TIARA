use super::*;
use tiara_format_ports::Export;

pub(super) fn spec() -> Spec {
    Spec {
        selectivity: Selectivity::Lowpass,
        approximation: Approximation::Butterworth,
        realisation: Realisation::Passive,
        amplifier: None,
        series_first: true,
        pass_db: 3.,
        stop_db: 50.,
        pass_db2: None,
        stop_db2: None,
        edges: vec![10_000., 100_000.],
        resistance: 1000.,
        capacitance: 1e-9,
        start_hz: 1000.,
        stop_hz: 1e6,
    }
}

#[test]
fn preview_shows_normalized_voltage_and_exports_the_complete_ac_deck() -> Result<(), String> {
    let spec = spec();
    let preview = check(&spec)?;
    assert_eq!(preview.order, 3);
    assert_eq!(preview.parts.len(), 6);
    assert!(preview.netlist.contains(".AC DEC 64 1000 1000000"));
    assert_eq!(preview.netlist.lines().last(), Some(".END"));
    assert!((preview.edges[0].db + spec.pass_db).abs() < 1e-8);
    let loss = 10_f64.powf(spec.pass_db / 10.) - 1.;
    let expected = -10.
        * loss
            .mul_add((spec.edges[1] / spec.edges[0]).powi(6), 1.)
            .log10();
    assert!((preview.edges[1].db - expected).abs() < 1e-8);
    assert!(preview.points.windows(2).all(|p| p[0].hz < p[1].hz));
    assert!(
        preview
            .points
            .iter()
            .all(|p| p.db.is_finite() && p.phase.is_finite())
    );
    Ok(())
}

#[test]
fn every_family_and_topology_survives_the_editor_file_round_trip() -> Result<(), String> {
    for selectivity in [
        Selectivity::Lowpass,
        Selectivity::Highpass,
        Selectivity::Bandpass,
        Selectivity::Bandstop,
    ] {
        let edges = match selectivity {
            Selectivity::Lowpass | Selectivity::Highpass => vec![1e4, 1e5],
            _ => vec![5e3, 2e4, 4e4, 1e5],
        };
        for realisation in [Realisation::Passive, Realisation::Active] {
            for approximation in [
                Approximation::Butterworth,
                Approximation::Chebyshev,
                Approximation::Elliptic,
                Approximation::InverseChebyshev,
            ] {
                if realisation == Realisation::Passive
                    && approximation == Approximation::InverseChebyshev
                {
                    continue;
                }
                for series_first in [true, false] {
                    let spec = Spec {
                        selectivity,
                        realisation,
                        approximation,
                        series_first,
                        edges: edges.clone(),
                        ..spec()
                    };
                    round_trip(&spec).map_err(|why| format!("{spec:?}: {why}"))?;
                }
            }
        }
    }
    Ok(())
}

fn round_trip(spec: &Spec) -> Result<(), String> {
    let (design, document, deck) = synthesize(spec)?;
    let saved = crate::macro_file::Macro {
        circuit: document,
        ..Default::default()
    };
    let mut bytes = Vec::new();
    crate::macro_file::Tsm
        .export(&saved, &mut bytes)
        .map_err(|why| why.to_string())?;
    let reopened = crate::macro_file::decode(&bytes).map_err(|why| why.to_string())?;
    let restored = spice_netlist::of(&reopened.circuit, &deck.title);
    assert_eq!(restored.lines, deck.lines);
    let mut frequencies = spec.edges.clone();
    frequencies.extend([1250., 12_800., 31_000., 258_000.]);
    frequencies.extend(design.notches());
    frequencies.sort_by(f64::total_cmp);
    verify(&reopened.circuit, &restored, &design, &frequencies)
}

#[test]
fn changed_load_is_detected_before_acceptance() -> Result<(), String> {
    let spec = spec();
    let (design, document, mut deck) = synthesize(&spec)?;
    let load = deck
        .lines
        .iter_mut()
        .find(|line| line.starts_with("R2 "))
        .ok_or("missing load")?;
    *load = format!("{} 1", load.rsplit_once(' ').ok_or("missing load value")?.0);
    assert!(
        verify(&document, &deck, &design, &spec.edges)
            .is_err_and(|e| e.contains("AC verification"))
    );
    Ok(())
}
