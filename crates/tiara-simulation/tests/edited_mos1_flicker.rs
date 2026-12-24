//! The AC probe excites the same terminals as the channel noise current.
use tiara_simulation::editable_netlist::{Diagnostic, compile};
const DECK: &str = "MOS1 flicker at unit overdrive\nVdd rail 0 5\nVg gate 0 2\nRload rail out 100\nIprobe 0 out 0 AC 1\nM1 out gate 0 0 amp W=20u L=3u\n.model amp NMOS(LEVEL=1 KP=100u VTO=1 LD=0.5u TOX=100n KF=1e-22 AF=1.5 NLEV=1)\n.noise V(out) Iprobe DEC 10 1 1Meg\n.end";
fn spectrum(text: &str) -> Result<Vec<f64>, Diagnostic> {
    let s = compile(text)?.noise()?;
    assert_eq!(s.rows.len(), 61);
    let cols = s
        .columns
        .iter()
        .enumerate()
        .filter_map(|(i, name)| name.contains("flicker").then_some(i))
        .collect::<Vec<_>>();
    assert!(!cols.is_empty());
    Ok(s.rows
        .iter()
        .map(|r| {
            let Some(gain) = r[4] else {
                panic!("missing current probe gain")
            };
            cols.iter()
                .map(|&i| {
                    let Some(density) = r[i] else {
                        panic!("missing flicker density")
                    };
                    (density / gain).powi(2)
                })
                .sum()
        })
        .collect())
}

#[test]
fn explicit_selectors_match_power_and_frequency_for_parallel_devices() -> Result<(), Diagnostic> {
    let cox = 3.9 / (1.256_637_061_27e-6 * 299_792_458_f64.powi(2) * 1e-7);
    for nlev in 0..=3 {
        let single = DECK.replace("NLEV=1", &format!("nlev={nlev}"));
        let card = "M1 out gate 0 0 amp W=20u L=3u";
        let triple = single.replace(card, &format!("{card} M=3"));
        let copies = single.replace(
            card,
            &format!(
                "{card}\n{}\n{}",
                card.replace("M1", "M2"),
                card.replace("M1", "M3")
            ),
        );
        let one = spectrum(&single)?;
        let combined = spectrum(&triple)?;
        let three = spectrum(&copies)?;
        for (i, p) in one.iter().enumerate() {
            let hz = 10_f64.powf(f64::from(u32::try_from(i).unwrap()) / 10.);
            // 500 uA in saturation with gm = 1 mS. Effective gate area
            // 40 square micrometres, effective length squared 4.
            let expected = 1e-22 / cox
                * match nlev {
                    0 => 0.0005_f64.powf(1.5) / (4e-12 * hz),
                    1 => 0.0005_f64.powf(1.5) / (40e-12 * hz),
                    _ => 1e-6 / (40e-12 * hz.powf(1.5)),
                };
            for actual in [*p, combined[i] / 3., three[i] / 3.] {
                assert!(
                    (actual / expected - 1.).abs() < 1e-9,
                    "NLEV={nlev}, {hz}, {actual:e} vs {expected:e}"
                );
            }
        }
    }
    Ok(())
}

#[test]
fn invalid_noise_parameters_highlight_the_model_token() {
    for (fields, token) in [
        ("KF=1p TOX=100n", "KF"),
        ("NLEV=3 KF=1p", "KF"),
        ("NLEV=3.5", "3.5"),
        ("NLEV=-1", "-1"),
        ("KF=-1p", "-1p"),
        ("AF=0", "0"),
        ("AF=-2", "-2"),
        ("NLEV=0 nlev=1", "nlev"),
    ] {
        let text = DECK.replace("TOX=100n KF=1e-22 AF=1.5 NLEV=1", fields);
        let err = compile(&text).and_then(|p| p.noise()).unwrap_err();
        assert_eq!(&text[err.bytes], token, "{}", err.message);
    }
}

#[test]
fn zero_coefficient_preserves_original_white_noise() -> Result<(), Diagnostic> {
    let no_kf = DECK.replace(" KF=1e-22 AF=1.5 NLEV=1", "");
    let zero = DECK.replace("KF=1e-22", "KF=0");
    let a = compile(&no_kf)?.noise()?;
    let b = compile(&zero)?.noise()?;
    assert_eq!(a.rows, b.rows);
    assert_eq!(a.columns, b.columns);
    assert!(a.columns.iter().all(|n| !n.contains("flicker")));
    Ok(())
}
