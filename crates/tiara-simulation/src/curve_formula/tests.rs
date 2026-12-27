use super::Definition;

fn definition(expression: &str) -> Definition {
    Definition {
        name: "VRL".into(),
        expression: expression.into(),
        x_expression: None,
    }
}

#[test]
fn evaluates_captured_transient_columns_without_resampling() -> Result<(), String> {
    let columns = ["Time", "VG1", "VF1", "V_L[3,1]"].map(String::from);
    let rows = vec![
        vec![0.0, 3.0, 5.0, -2.0],
        vec![0.5, 5.0, 3.0, 2.0],
        vec![0.5, 0.0, 1.0, -1.0],
    ];
    let result = definition("VG1(t) - vf1(t)").evaluate(&columns, &rows, true)?;
    for (sample, row) in result.iter().zip(&rows) {
        assert_eq!(*sample, [row[0], row[1] - row[2]]);
    }
    let mut xy = definition("abs(V_L[3,1](t)) + 2*t");
    xy.x_expression = Some("VG1(t)-VF1(t)".into());
    for (point, row) in xy.evaluate(&columns, &rows, true)?.iter().zip(&rows) {
        assert_eq!(
            *point,
            [row[1] - row[2], 2.0f64.mul_add(row[0], row[3].abs())]
        );
    }
    Ok(())
}

#[test]
fn operators_powers_and_real_functions_use_the_original_axis() -> Result<(), String> {
    let columns = ["time", "V(1)"].map(String::from);
    let rows = vec![vec![1e-6, -2.0]];
    for (expression, expected) in [
        ("-V(1)(t)^2+2^3^2*1e-1", 47.2),
        ("radtodeg(atan(tan(degtorad(30))))", 30.0),
        ("abs(V(1)(t)) + log10(100)*ln(exp(2))", 6.0),
        ("sin(degtorad(90)) + cos(0) + 2^-1", 2.5),
    ] {
        let result = definition(expression).evaluate(&columns, &rows, true)?;
        assert!((result[0][1] - expected).abs() < 1e-12, "{expression}");
    }
    let sweep =
        definition("V1 + V(1) / 2").evaluate(&["V1".into(), "V(1)".into()], &rows, false)?;
    assert_eq!(sweep[0], [rows[0][0], rows[0][0] + rows[0][1] / 2.0]);
    Ok(())
}

#[test]
fn refuse_mixed_voltage_and_current_sums_but_allow_power() -> Result<(), String> {
    let columns = ["time", "V(1)", "I(V1)"].map(String::from);
    let rows = vec![vec![0.0, 3.0, 2.0]];
    assert!(
        definition("2*V(1)(t)-abs(I(V1)(t))")
            .evaluate(&columns, &rows, true)
            .is_err_and(|why| why.contains("voltage and current"))
    );
    let power = definition("V(1)(t)*I(V1)(t)").evaluate(&columns, &rows, true)?;
    assert_eq!(power[0], [0.0, rows[0][1] * rows[0][2]]);
    Ok(())
}

#[test]
fn native_signed_signal_and_sweep_suffixes_resolve_to_exact_inputs() -> Result<(), String> {
    let columns = ["time", "IN+", "IN-"].map(String::from);
    let rows = vec![vec![2.0, 7.0, 3.0]];
    let diff = definition("IN+(t)-IN-(t)").evaluate_with_inputs(&columns, &rows, true)?;
    assert_eq!(diff.points, [[2.0, 4.0]]);
    assert_eq!(diff.inputs, [1, 2]);
    let columns = ["V1", "VM1", "I_VID"].map(String::from);
    let mut xy = definition("VM1(x)/2 + x");
    xy.x_expression = Some("-I_VID(x)".into());
    let path = xy.evaluate_with_inputs(&columns, &rows, false)?;
    assert_eq!(path.points, [[-3.0, 5.5]]);
    assert_eq!(path.inputs, [2, 1, 0]);
    Ok(())
}

#[test]
fn invalid_input_fails_without_exposing_a_partial_result() {
    let columns = ["time", "out"].map(String::from);
    let rows = vec![vec![0.0, 1.0], vec![1.0, 0.0]];
    for expression in [
        "",
        "out(s)",
        "1/out(t)",
        "ln(out(t))",
        "1/(1/out(t))",
        "1e999",
        "out(t)+",
        "(out(t)",
        "arc(out(t))",
        "out(t);x",
        "2**3",
        "2out(t)",
        "out(t)out(t)",
    ] {
        assert!(
            definition(expression)
                .evaluate(&columns, &rows, true)
                .is_err(),
            "{expression}"
        );
    }
    assert!(
        definition(&"-".repeat(512))
            .evaluate(&columns, &rows, true)
            .is_err()
    );
    assert!(
        definition("out(t)")
            .evaluate(&columns, &[vec![0.0, f64::NAN]], true)
            .is_err()
    );
    assert!(
        definition("out(t)")
            .evaluate(&columns, &[vec![0.0]], true)
            .is_err()
    );
    assert!(
        definition("1")
            .evaluate(&["time".into(), "out".into(), "OUT".into()], &rows, true)
            .is_err()
    );
    for name in ["", "1name", "a+b", "OUT"] {
        let mut bad = definition("out(t)");
        bad.name = name.into();
        assert!(bad.evaluate(&columns, &rows, true).is_err());
    }
}

#[test]
fn filters_keep_signal_bindings_and_operate_on_the_result_of_arithmetic() -> Result<(), String> {
    let columns = ["Time", "V_L[3,1]", "Smooth"].map(String::from);
    let rows = vec![
        vec![0.0, 0.0, 2.0],
        vec![1.0, 1.0, 5.0],
        vec![2.0, 3.0, 2.0],
    ];
    let eval = definition("smooth(abs(V_L[3,1](t)-Smooth(t)),3)")
        .evaluate_with_inputs(&columns, &rows, true)?;
    assert_eq!(eval.inputs, [1, 2]);
    for (point, expected) in eval.points.iter().zip([3.0, 7.0 / 3.0, 2.5]) {
        assert!((point[1] - expected).abs() < 1e-12);
    }
    assert_eq!(
        definition("Smooth(t)").evaluate(&columns, &rows, true)?[1],
        [1., 5.]
    );
    let mut invalid = definition("lowpass(Smooth(t),1000)");
    invalid.x_expression = Some("2*t".into());
    assert!(invalid.evaluate(&columns, &rows, true).is_err());
    assert!(
        definition("median(Smooth(t),2)")
            .evaluate(&columns, &rows, true)
            .is_err()
    );
    assert!(
        definition("lowpass(Smooth(x),1000)")
            .evaluate(&columns, &rows, false)
            .is_err()
    );
    Ok(())
}
