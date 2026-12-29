use super::*;
use Complex64 as C;

fn expression(text: &str) -> Definition {
    Definition {
        name: "Gain".into(),
        expression: text.into(),
        x_expression: None,
    }
}

fn signal(name: &str, unit: &str, values: Vec<C>) -> Signal {
    Signal {
        name: name.into(),
        unit: unit.into(),
        complex: true,
        values,
    }
}

fn close(actual: C, expected: C) {
    assert!(
        (actual - expected).norm() < 1e-12 * expected.norm().max(1.0),
        "{actual} != {expected}"
    );
}

#[test]
fn rc_response_preserves_the_nonuniform_axis_and_chains_phasors() -> Result<(), String> {
    // Closed-form response of a single-pole low-pass with quadrature drive.
    let hz = [2.0, 25.0, 100.0, 1000.0, 4500.0];
    let cutoff = 100.0_f64;
    let mut signals = vec![
        signal("V(AMP_IN)", "V", vec![C::new(0.0, 2.0); hz.len()]),
        signal(
            "V(AMP_OUT)",
            "V",
            hz.iter()
                .map(|&f| {
                    let x = f / cutoff;
                    C::new(2.0 * x, 2.0) / x.mul_add(x, 1.0)
                })
                .collect(),
        ),
    ];
    let transfer = evaluate(&expression("AMP_OUT(s)/V(amp_in)"), &hz, &signals)?;
    assert_eq!(transfer.inputs, [0, 1]);
    assert_eq!(transfer.signal.name, "Gain");
    assert_eq!(transfer.signal.unit, "");
    assert!(transfer.signal.complex);
    signals.push(transfer.signal);
    let project = |text, unit| -> Result<Vec<C>, String> {
        let definition = Definition {
            name: "projection".into(),
            ..expression(text)
        };
        let result = evaluate(&definition, &hz, &signals)?;
        assert_eq!(result.signal.unit, unit);
        assert!(!result.signal.complex);
        assert_eq!(result.signal.values.len(), hz.len());
        assert!(result.signal.values.iter().all(|v| v.im == 0.0));
        Ok(result.signal.values)
    };
    let axis = project("frequency", "Hz")?;
    let magnitude = project("mag(Gain(s))", "")?;
    let phase = project("phase(Gain)", "deg")?;
    let db = project("db(gaIn)", "dB")?;
    let check = project("sqrt(real(Gain)^2 + imag(Gain)^2)", "")?;
    let phase_from_arc = project("radtodeg(arc(gain))", "deg")?;
    for (i, &f) in hz.iter().enumerate() {
        let x = f / cutoff;
        let expected = 1.0 / x.hypot(1.0);
        assert_eq!(axis[i], C::from(f));
        close(magnitude[i], expected.into());
        close(check[i], expected.into());
        close(phase[i], (-x.atan().to_degrees()).into());
        close(phase_from_arc[i], phase[i]);
        close(db[i], (-10.0 * x.mul_add(x, 1.0).log10()).into());
    }
    Ok(())
}

#[test]
fn derived_units_match_impedance_admittance_and_voltage_references() -> Result<(), String> {
    let signals = [
        signal("V(out)", "V", vec![C::new(3.0, 4.0)]),
        signal("I(load)", "A", vec![C::new(0.0, 0.5)]),
        signal("H(z)", "Ω", vec![C::from(10.0)]),
        signal("H(y)", "S", vec![C::from(0.1)]),
    ];
    for (text, unit, expected) in [
        ("V(out)/I(load)", "Ω", C::new(8.0, -6.0)),
        ("i(load)/v(out)", "S", C::new(0.08, 0.06)),
        ("v(out)*conj(i(load))", "VA", C::new(2.0, -1.5)),
        ("mag(h(z))*h(y)", "", C::from(1.0)),
        ("conj(out(s))", "V", C::new(3.0, -4.0)),
        ("sqrt(real(v(out))^2 + imag(v(out))^2)", "V", C::from(5.0)),
        ("abs(V(out))", "V", C::from(5.0)),
        ("db(v(out))", "dBV", C::from(20.0 * 5_f64.log10())),
        ("db(i(load))", "dBA", C::from(20.0 * 0.5_f64.log10())),
        ("db(h(z))", "dB re 1 Ω", C::from(20.0)),
        ("db(y(s))", "dB re 1 S", C::from(-20.0)),
        ("1/f", "s", C::from(0.01)),
    ] {
        let answer = evaluate(&expression(text), &[100.0], &signals)?;
        assert_eq!(answer.signal.unit, unit, "{text}");
        close(answer.signal.values[0], expected);
    }
    Ok(())
}

#[test]
fn analytic_functions_and_precedence_use_the_complex_plane() -> Result<(), String> {
    let signals = [signal("H(A_#14)", "", vec![C::new(-1.0, 0.0)])];
    for (text, expected) in [
        ("exp(j*pi)", C::from(-1.0)),
        ("ln(j)", C::new(0.0, std::f64::consts::FRAC_PI_2)),
        ("sqrt(A_#14(s))", C::i()),
        ("j^2", C::from(-1.0)),
        ("2^3^2 - 2*3 + -2^2", C::from(502.0)),
        ("sin(degtorad(90)) + cos(0) + tan(0)", C::from(2.0)),
        ("sin(j)", C::new(0.0, 1_f64.sinh())),
        ("radtodeg(atan(1))", C::from(45.0)),
        ("log10(1e-3)", C::from(-3.0)),
    ] {
        let answer = evaluate(&expression(text), &[100.0], &signals)?;
        close(answer.signal.values[0], expected);
    }
    Ok(())
}

#[test]
fn unsupported_formulas_have_no_partial_output_or_mutation() {
    let hz = [1.0, 3.0];
    let signals = [
        signal("V(out)", "V", vec![C::i(), C::default()]),
        signal("I(out)", "A", vec![C::from(2.0); 2]),
    ];
    for text in [
        "out(s)",
        "v(out)+i(out)",
        "1+v(out)",
        "v(out)^j",
        "sqrt(v(out))",
        "db(v(out))",
        "phase(v(out))",
        "1/v(out)",
        "imag(i(out))/0",
        "cos(v(out))",
        "log10(0)",
        "ln(-1)",
        "exp(1000)",
        "1e999",
        "v(out) suffix",
        "missing(s)",
        "1+2)",
        "1..0",
        "system(1)",
        "1;run()",
        "smooth(1,3)",
        &"(".repeat(4096),
        &"-".repeat(4097),
        &"-".repeat(250),
    ] {
        assert!(
            evaluate(&expression(text), &hz, &signals).is_err(),
            "Accepted {text}"
        );
    }
    let bad = evaluate(&expression("phase(V(out))"), &hz, &signals).err();
    assert!(bad.is_some_and(|text| text.contains("3 Hz")));
    assert_eq!(signals[0].values, [C::i(), C::default()]);
    assert!(evaluate(&expression("V(out)"), &hz, &signals).is_ok());
    let mut xy = expression("v(out)");
    xy.x_expression = Some("f".into());
    assert!(evaluate(&xy, &hz, &signals).is_err());
}

#[test]
fn match_complete_terminal_labels_and_reject_ambiguous_aliases() -> Result<(), String> {
    let signals = [
        signal("H(a)", "", vec![C::from(2.0)]),
        signal("H(a-b)", "", vec![C::from(3.0)]),
        signal("H(input #1)", "", vec![C::from(4.0)]),
        signal("a", "", vec![C::from(5.0)]),
    ];
    let output = evaluate(
        &expression("A-B(s) + H(a)*a - input #1(s) + H(A)"),
        &[1.0],
        &signals,
    )?;
    assert_eq!(output.inputs, [0, 1, 2, 3]);
    close(output.signal.values[0], C::from(11.0));
    assert!(evaluate(&expression("a(s)"), &[1.0], &signals).is_err());
    Ok(())
}

#[test]
fn large_grid_times_expression_is_bounded_before_sampling() {
    let hz: Vec<_> = (1..=12_000).map(f64::from).collect();
    let inputs = [signal("H(n)", "", vec![C::i(); hz.len()])];
    let formula = expression(&format!("H(n){}", "+1".repeat(2000)));
    let failure = evaluate(&formula, &hz, &inputs).err();
    assert!(failure.is_some_and(|why| why.contains("operation limit")));
}

#[test]
fn rejects_malformed_or_ambiguous_inputs() {
    let mut signals = [signal("source", "", vec![C::i(); 2])];
    let definition = expression("source");
    let hz = [2.0, 5.0];
    for name in ["", "1x", "J", "PI", "frequency", "SOURCE", "bad name"] {
        let mut bad = definition.clone();
        bad.name = name.into();
        assert!(evaluate(&bad, &hz, &signals).is_err());
    }
    for grid in [[2.0, 2.0], [1.0, f64::INFINITY], [-1.0, 4.0], [5.0, 2.0]] {
        assert!(evaluate(&definition, &grid, &signals).is_err());
    }
    assert!(evaluate(&definition, &[1.0], &signals).is_err());
    signals[0].complex = false;
    assert!(evaluate(&definition, &hz, &signals).is_err());
    signals[0].complex = true;
    signals[0].values[1].re = f64::NAN;
    assert!(evaluate(&definition, &hz, &signals).is_err());
}
