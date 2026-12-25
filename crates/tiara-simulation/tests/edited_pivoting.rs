//! Solve the authored equations and retain the original option span on failure.
use tiara_simulation::editable_netlist::{Diagnostic, TransientRun, compile};

fn rejected(text: &str, error: &Diagnostic) {
    assert_eq!(&text[error.bytes.clone()], "PiVtOl", "{error:?}");
    assert!(error.message.contains("PIVTOL"), "{error:?}");
}

#[test]
fn absolute_pivot_diagnostic_survives_every_analysis() -> Result<(), Diagnostic> {
    let source = "High impedance µ\nI1 0 x DC 1e-14 AC 1e-14\nR1 x 0 1e14\n.options PiVtOl=1e-13\n.dc I1 LIST 1e-14 2e-14\n.ac LIN 2 10 100\n.noise V(x) I1 LIN 1 10 10\n.tran 1u 2u\n.end";
    rejected(source, &compile(source)?.dc_nodal_voltages().unwrap_err());
    rejected(
        source,
        &compile(source)?.ac_nodal_voltages(10.).unwrap_err(),
    );
    rejected(source, &compile(source)?.dc_transfer(None).unwrap_err());
    rejected(source, &compile(source)?.ac_transfer(None).unwrap_err());
    rejected(source, &compile(source)?.noise().unwrap_err());
    rejected(source, &compile(source)?.transient(None).unwrap_err());
    for key in ["PiVtOl=1e-15", "pivrel=1", ""] {
        let deck = source.replace("PiVtOl=1e-13", key);
        let point = compile(&deck)?.dc_nodal_voltages()?;
        assert!((point[0].volts - 1.).abs() < 1e-12);
        assert!((compile(&deck)?.ac_nodal_voltages(10.)?[0].magnitude - 1.).abs() < 1e-12);
        compile(&deck)?.dc_transfer(None)?;
        compile(&deck)?.ac_transfer(None)?;
        compile(&deck)?.noise()?;
        compile(&deck)?.transient(None)?;
    }
    Ok(())
}

#[test]
fn relative_threshold_affects_the_next_column_without_changing_the_equations()
-> Result<(), Diagnostic> {
    // A = [[1/2, 5/8], [1/4, 1/4]], b = [9/8, 1/2].
    // The second row wins on scale when eligible. Then |U22| is 1/8.
    // The larger pivot in the first row leaves only 1/16.
    let text = "Rows\nR1 x 0 2\nG1 x 0 y 0 0.625\nR2 y 0 4\nG2 y 0 x 0 0.25\nI1 0 x 1.125\nI2 0 y 0.5\n.options PiVtOl=0.1 PIVREL=0.5\n.end";
    let rows = compile(text)?.dc_nodal_voltages()?;
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().all(|v| (v.volts - 1.).abs() < 1e-12));
    let strict = text.replace("PIVREL=0.5", "PIVREL=1");
    let err = compile(&strict)?.dc_nodal_voltages().unwrap_err();
    rejected(&strict, &err);
    assert!(err.message.contains("column y"));
    let relaxed = strict.replace("PiVtOl=0.1", "PiVtOl=0.0625");
    assert!(
        compile(&relaxed)?
            .dc_nodal_voltages()?
            .iter()
            .all(|v| (v.volts - 1.).abs() < 1e-12)
    );
    Ok(())
}

#[test]
fn late_sweep_and_time_step_keep_the_option_span() -> Result<(), Diagnostic> {
    let sweep =
        "Resistance\nI1 0 out 1m\nR1 out 0 1\n.DC R1 LIST 1 10 1000\n.options PiVtOl=10m\n.end";
    rejected(sweep, &compile(sweep)?.dc_transfer(None).unwrap_err());
    let step = "Capacitor\nI1 0 out 1m\nR1 out 0 1k\nC1 out 0 1p\n.tran 1u 2u UIC\n.options PiVtOl=10m\n.end";
    rejected(step, &compile(step)?.transient(None).unwrap_err());
    let diode =
        "Local\nI1 0 out 1p\nD1 out 0 d\n.model d D(IS=1p)\n.options PiVtOl=10m\n.tran 1u 2u\n.end";
    rejected(diode, &compile(diode)?.transient(None).unwrap_err());
    Ok(())
}

#[test]
fn invalid_options_select_the_value_and_duplicates_select_the_key() {
    for (options, bad) in [
        ("PIVREL=0", "0"),
        ("PIVREL=1.1", "1.1"),
        ("PIVTOL=-1p", "-1p"),
        ("PIVTOL=0", "0"),
        ("PIVTOL=1f\n.OPTIONS pivtol=2p", "pivtol"),
        ("PIVREL=1 PivRel=1m", "PivRel"),
    ] {
        let text = format!("µ\nV1 x 0 1\n.options {options}\n.end");
        let err = compile(&text).unwrap_err();
        assert_eq!(&text[err.bytes], bad);
    }
}

#[test]
fn winding_cutset_uses_the_same_limits_at_startup() -> Result<(), Diagnostic> {
    let source = "Cutset\nI1 0 a PWL(0 0 1m 1)\nL1 a 0 1m\nL2 a 0 2m\n.options PiVtOl=0.01 PIVREL=1\n.tran 1u 5u UIC\n.end";
    let err = compile(source)?.transient(None).unwrap_err();
    rejected(source, &err);
    // The last pivot in the island-offset and winding-slope system is L1 + L2.
    assert!(err.message.contains("equation 3"), "{err:?}");
    let deck = source.replace("PiVtOl=0.01", "PiVtOl=1e-12");
    let TransientRun::Results(table) = compile(&deck)?.transient(None)? else {
        panic!("missing transient")
    };
    // The parallel pair sees the ramp derivative times the parallel inductance.
    let expected = 1000. / (1. / 0.001 + 1. / 0.002);
    assert!((table.column("V(a)").unwrap()[0] - expected).abs() < 1e-12);
    Ok(())
}

#[test]
fn explicit_pivot_settings_neither_mask_singularity_nor_clamp_a_divider() -> Result<(), Diagnostic>
{
    let text = "Tiny\nV1 x 0 5\nR1 x out 3f\nR2 out 0 2f\n.options PIVREL=1m PiVtOl=1e-18\n.end";
    let rows = compile(text)?.dc_nodal_voltages()?;
    assert!((rows.iter().find(|r| r.node == "out").unwrap().volts - 2.).abs() < 1e-12);
    let singular = text.replace("R1 x out 3f", "V2 x 0 6");
    let error = compile(&singular)?.dc_nodal_voltages().unwrap_err();
    assert!(error.message.contains("Singular"), "{error:?}");
    Ok(())
}
