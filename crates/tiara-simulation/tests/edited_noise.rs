use tiara_simulation::editable_netlist::{Diagnostic, compile};
const K4: f64 = 4. * 1.380_649e-23 * 300.15;

#[test]
fn separate_tina_sweep_and_inline_spice_counts_are_independent() -> Result<(), Diagnostic> {
    for (suffix, grid) in [
        ("", vec![10., 100., 1000.]),
        ("lin 3 10 100", vec![10., 55., 100.]),
        ("oct 1 10 79", vec![10., 20., 40.]),
        ("dec 1 10 9999", vec![10., 100., 1000.]),
        ("lin 1 10 10", vec![10.]),
    ] {
        let text = format!(
            "Output probe\nVin A 0 DC 3 AC 21\nR1 a Out 1k\nR2 out 0 1k\n.ac dec 2 10 1k\n.noise V(out, 0) vin {suffix}\n.end"
        );
        let result = compile(&text)?.noise()?;
        assert_eq!(result.source, "Vin");
        assert_eq!(result.probe, "V(Out,0)");
        assert_eq!(result.rows.len(), grid.len());
        assert_eq!(result.columns[2], "Input [V/√Hz]");
        assert_eq!(result.columns[5], "R1 thermal [V/√Hz]");
        for (row, hz) in result.rows.iter().zip(grid) {
            let want = (K4 * 500.).sqrt();
            for (value, expected) in row.iter().zip([
                hz,
                want,
                2. * want,
                want * (hz - 10.).sqrt(),
                0.5,
                want / 2_f64.sqrt(),
                want / 2_f64.sqrt(),
            ]) {
                assert!(
                    value.is_some_and(|v| (v - expected).abs() <= 1e-12 * expected.max(1e-30)),
                    "{value:?} vs {expected}"
                );
            }
        }
    }
    Ok(())
}

#[test]
fn current_probe_and_nulls_retain_dimensions_and_output() -> Result<(), Diagnostic> {
    let s = "Differential\nI1 0 p 0\nR1 p 0 1k\nR2 n 0 2k\n.noise V(p,n) I1 LIN 2 10 20\n.end";
    let r = compile(s)?.noise()?;
    assert_eq!(r.columns[2], "Input [A/√Hz]");
    assert_eq!(r.columns[4], "Transimpedance [Ω]");
    assert!(r.rows[0][2].is_some_and(|i| (i * 1e3 / (K4 * 3000.).sqrt() - 1.).abs() < 1e-12));
    let r = compile(&s.replace("V(p,n)", "V(n)"))?.noise()?;
    assert_eq!(r.rows[0][2], None);
    assert!(r.rows[1][3].is_some_and(|v| (v / (K4 * 2000. * 10.).sqrt() - 1.).abs() < 1e-12));
    Ok(())
}

#[test]
fn bad_sweep_and_unsupported_device_select_the_offending_card() {
    for (extra, control, bad) in [
        ("", ".noise V(a) V1 dec 0 1 10", "0"),
        ("", ".noise V(a) V1 lin 2 1 bad", "bad"),
        (
            "",
            ".noise V(a) V1 oct 65536 1 4",
            ".noise V(a) V1 oct 65536 1 4",
        ),
        ("", ".noise V(a) V1", ".noise V(a) V1"),
        (
            "D3 a 0 foo\n.model foo D(N=2)\n",
            ".noise V(a) V1 lin 1 1 1",
            "D3",
        ),
        (
            "M2 a a 0 0 foo\n.model foo NMOS(level=1)\n",
            ".noise V(a) V1 lin 1 1 1",
            "M2",
        ),
    ] {
        let text = format!("µ sensor\nV1 a 0 0.1\nR1 a 0 1k\n{extra}{control}\n.end");
        let error = compile(&text).and_then(|p| p.noise()).unwrap_err();
        assert_eq!(&text[error.bytes], bad, "{}", error.message);
    }
}
