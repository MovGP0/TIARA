use super::*;
use crate::filter_design::{check, tests::spec};

fn active(amplifier: Amplifier) -> Spec {
    Spec {
        amplifier: Some(amplifier),
        realisation: Realisation::Active,
        ..spec()
    }
}

fn user() -> SpiceAmplifier {
    SpiceAmplifier {
        model: "myamp".into(),
        source: ".SUBCKT MyAmp out im ip\nE1 out 0 ip im 100000\n.ENDS".into(),
        positive: "ip".into(),
        negative: "IM".into(),
        output: "out".into(),
        positive_rail: None,
        negative_rail: None,
        supply: None,
    }
}

#[test]
fn ideal_coil_and_finite_amplifiers() -> Result<(), String> {
    let ideal = check(&active(Amplifier::Ideal))?;
    assert!((ideal.edges[0].db + 3.).abs() < 1e-8);
    assert!(ideal.target_edges.is_none());
    for model in [Amplifier::Standard, Amplifier::Spice(user())] {
        let actual = check(&active(model))?;
        let target = actual.target_edges.ok_or("missing target")?;
        assert!((target[0].db + 3.).abs() < 1e-8);
        assert!((actual.edges[0].db - target[0].db).abs() > 1e-6);
        assert!(
            actual
                .points
                .iter()
                .all(|p| p.db.is_finite() && p.phase.is_finite())
        );
    }
    Ok(())
}

#[test]
fn pin_and_rail_permutations_are_explicit_and_saved() -> Result<(), String> {
    let mut op = user();
    op.source = ".SUBCKT MyAmp im vss out vdd ip
E1 out 0 ip im 100000
R1 vdd vss 1meg
.ENDS"
        .into();
    assert!(op.wrapper().is_err());
    op.positive_rail = Some("vdd".into());
    op.negative_rail = Some("vss".into());
    op.supply = Some(12.);
    let wrapper = op.wrapper()?;
    assert!(wrapper.contains("Xuser n vss out vdd p MyAmp"));
    let inputs = active(Amplifier::Spice(op.clone()));
    let file = crate::filter_design::macro_text(&inputs)?;
    let saved = crate::macro_file::decode(file.as_bytes()).map_err(|why| why.to_string())?;
    let instance = saved
        .circuit
        .parts()
        .iter()
        .find(|p| p.kind == "Macro")
        .ok_or("missing simulated inductor")?;
    let model = saved
        .circuit
        .macro_body(instance.id)
        .and_then(Document::macro_interface)
        .ok_or("missing amplifier mapping")?;
    let Source::Spice {
        embedded: Some(text),
        ..
    } = &model.source
    else {
        return Err("missing embedded source".into());
    };
    assert!(text.contains(&wrapper));
    std::mem::swap(&mut op.positive, &mut op.negative);
    assert!(op.wrapper().is_err_and(|why| why.contains("polarity")));
    op.negative.clone_from(&op.positive);
    assert!(op.wrapper().is_err_and(|why| why.contains("exactly once")));
    Ok(())
}

#[test]
fn unsuitable_amplifier_never_falls_back_to_gyrators() {
    for source in [
        ".include missing.lib",
        ".subckt MyAmp out im ip\nR1 out im 1k\n.ends",
        ".subckt MyAmp out im ip\nE1 out 0 ip im 100000\nV1 aux 0 AC 1\n.ends",
    ] {
        let op = SpiceAmplifier {
            source: source.into(),
            ..user()
        };
        assert!(check(&active(Amplifier::Spice(op))).is_err());
    }
    assert!(
        check(&Spec {
            amplifier: Some(Amplifier::Ideal),
            ..spec()
        })
        .is_err()
    );
}

#[test]
fn actual_gain_and_phase_follow_common_and_differential_modes() -> Result<(), String> {
    use num_complex::Complex64 as C;
    use std::f64::consts::TAU;
    for model in [Amplifier::Standard, Amplifier::Spice(user())] {
        let single = Spec {
            stop_db: 15.,
            ..active(model)
        };
        let curve = check(&single)?;
        assert_eq!(curve.order, 1);
        // A single series L sees source and load R. Its normalized
        // pole is 1/epsilon. Each op-amp coil uses Rg² C = L.
        let loss = (10_f64.powf(single.pass_db / 10.) - 1.).sqrt();
        let l = 2. * single.resistance * loss / (TAU * single.edges[0]);
        let rg = (l / single.capacitance).sqrt();
        for point in &curve.points {
            let gain = if matches!(single.amplifier, Some(Amplifier::Standard)) {
                100_000. / C::new(1., point.hz / 100.)
            } else {
                C::new(100_000., 0.)
            };
            // For equal (opposite) terminal voltages the shared resistor
            // sees zero (twice) the internal input voltage. Solve the
            // two loops as scalar dividers under those symmetries.
            let mode = |scale: f64| {
                let k = C::new(1., -scale / (TAU * point.hz * rg * single.capacitance));
                let integrator = gain * k / (gain + k);
                let inverter = gain * (2. - integrator) / (gain + 2.);
                let y = (1. - inverter) / rg;
                1. / (1. + single.resistance * y)
            };
            let expected: C = mode(0.) - mode(2.);
            let measured = C::from_polar(10_f64.powf(point.db / 20.), point.phase.to_radians());
            assert!(
                (expected - measured).norm() < 1e-8,
                "{} Hz: {measured} vs {expected}",
                point.hz
            );
        }
    }
    Ok(())
}
