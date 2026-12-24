use tiara_simulation::editable_netlist::{Diagnostic, compile};
fn deck(fields: &str) -> String {
    format!(
        "Flicker\nI1 0 out 1m\nD1 out 0 m\n.model m D(IS=10f RS=10 {fields})\n.noise V(out) I1 DEC 1 1 100\n.end"
    )
}

#[test]
fn flicker_coefficients_add_one_independent_source_without_disturbing_white_noise()
-> Result<(), Diagnostic> {
    let white = compile(&deck(""))?.noise()?;
    let result = compile(&deck("kf=1e-15 Af=2"))?.noise()?;
    assert_eq!(result.columns[6], "D1 flicker [V/√Hz]");
    for (a, b) in white.rows.iter().zip(&result.rows) {
        assert_eq!(a[4], b[4]);
        assert_eq!(a[5], b[5]);
        assert_eq!(a[6], b[7]);
        let hz = b[0].unwrap();
        let junction = b[4].unwrap() - 10.;
        let power = 1e-15 * 1e-6 / hz * junction.powi(2);
        assert!((b[6].unwrap().powi(2) / power - 1.).abs() < 1e-7);
        let base = a[1].unwrap();
        let total = base.mul_add(base, power);
        assert!((b[1].unwrap().powi(2) / total - 1.).abs() < 1e-7);
    }
    Ok(())
}
#[test]
fn bad_flicker_parameters_select_their_source() {
    for (fields, token) in [
        ("KF=-1p", "-1p"),
        ("AF=0", "0"),
        ("AF=-1", "-1"),
        ("KF=1 KF=2", "KF"),
        ("EF=1", "EF"),
    ] {
        let text = deck(fields);
        let error = compile(&text).unwrap_err();
        assert_eq!(&text[error.bytes], token);
    }
}
