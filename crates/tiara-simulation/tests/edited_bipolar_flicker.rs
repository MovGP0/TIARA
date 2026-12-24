use tiara_simulation::editable_netlist::{Diagnostic, compile};

fn device(instance: &str, fields: &str) -> String {
    format!(
        "Flicker\nVin b 0 0.6 AC 1\nVcc rail 0 5\nRload rail out 100\nQ1 out b 0 amp {instance}\n.model amp NPN(IS=10f BF=100 BR=2 RB=100 {fields})\n.noise V(out) Vin DEC 10 1 1Meg\n.end"
    )
}

#[test]
fn parallel_copies_and_larger_junctions_have_distinct_flicker_powers() -> Result<(), Diagnostic> {
    for af in [0.5_f64, 1., 1.5, 2.] {
        let fields = format!("KF=1e-12 AF={af}");
        let single = compile(&device("", &fields))?.noise()?;
        let reference = single.rows[0][9].unwrap().powi(2);
        for (area, copies) in [(1_f64, 4_u32), (2., 2), (4., 1)] {
            let count = copies;
            let copies = f64::from(count);
            let cards = format!("area={area} m={copies}");
            let run = compile(&device(&cards, &fields))?.noise()?;
            assert_eq!(run.columns[9], "Q1 flicker [V/√Hz]");
            // Intrinsic base voltage and the flicker-to-output transfer
            // stay nearly fixed as RB falls inversely with the total area.
            // Compare powers using the measured signal gain to account
            // for the shunts. A unit Vin injects 1/RB at the internal base.
            let rb = 100. / (area * copies);
            let one = reference / (single.rows[0][4].unwrap() * 100.).powi(2);
            for row in &run.rows {
                let current = (row[9].unwrap() / (row[4].unwrap() * rb)).powi(2);
                let ratio = current * row[0].unwrap() / one;
                let expected = copies * area.powf(af);
                assert!(
                    (ratio / expected - 1.).abs() < 1e-7,
                    "{ratio} vs {expected}"
                );
            }
            let parallel = (1..=count)
                .map(|id| format!("Q{id} out b 0 amp area={area}"))
                .collect::<Vec<_>>()
                .join("\n");
            let deck = device("", &fields).replace("Q1 out b 0 amp ", &parallel);
            let separate = compile(&deck)?.noise()?;
            let sum = separate
                .columns
                .iter()
                .enumerate()
                .filter(|(_, name)| name.contains("flicker"))
                .map(|(i, _)| separate.rows[0][i].unwrap().powi(2))
                .sum::<f64>();
            assert!((sum / run.rows[0][9].unwrap().powi(2) - 1.).abs() < 1e-7);
        }
    }
    Ok(())
}

#[test]
fn supported_model_fields_preserve_the_white_spectrum() -> Result<(), Diagnostic> {
    let white = compile(&device("", ""))?.noise()?;
    let flicker = compile(&device("", "kf=1e-12 af=1.5"))?.noise()?;
    assert_eq!(white.columns.len() + 1, flicker.columns.len());
    for (a, b) in white.rows.iter().zip(flicker.rows) {
        assert_eq!(a[4..9], b[4..9]);
        assert_eq!(a[9], b[10]);
        let total = a[1].unwrap().hypot(b[9].unwrap());
        assert!((total / b[1].unwrap() - 1.).abs() < 1e-12);
    }
    Ok(())
}

#[test]
fn invalid_bipolar_flicker_fields_select_the_error() {
    for (instance, fields, token) in [
        ("", "AF=0", "0"),
        ("", "AF=-1", "-1"),
        ("", "KF=-1p", "-1p"),
        ("", "KF=1p kf=2p", "kf"),
        ("m=100", "KF=1e-12 AF=200", "100"),
    ] {
        let text = device(instance, fields);
        let err = compile(&text).and_then(|p| p.noise()).unwrap_err();
        assert_eq!(&text[err.bytes], token, "{}", err.message);
    }
}
