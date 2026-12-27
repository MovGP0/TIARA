use super::translate;

#[test]
fn assignments_use_the_complete_visible_model_and_stop_at_configuration() -> Result<(), String> {
    let source = "R=3\r\n\r\nU=12\r\nI=\\f(U,R)\r\n@ Interpreter configuration\r\n\\q(unsupported)";
    assert_eq!(
        translate(source)?,
        "Begin\n  R := 3;\n  U := 12;\n  I := ((U)/(R));\n  I =\nEnd;"
    );
    assert_eq!(
        translate("  \r\n @ Interpreter configuration\ninvalid ;")?,
        ""
    );
    assert!(translate("R=1\n@ interpreter configuration").is_err());
    Ok(())
}

#[test]
fn supports_source_continuations_and_scaled_symbolic_node_voltages() -> Result<(), String> {
    let source = "R1=1k\n\\i(R,2)=1k\nV1=10\nV(2) =\n(R2·V1) / \\\n(R1 + |\nR2)";
    let program = translate(source)?;
    assert_eq!(
        program,
        "Begin\n  R1 := 1k;\n  R2 := 1k;\n  V1 := 10;\n  V_2 := (R2*V1) / (R1 + R2);\n  V_2 =\nEnd;"
    );
    Ok(())
}

#[test]
fn generated_functions_precede_evaluations_and_group_all_operands() -> Result<(), String> {
    let program = translate("V(2,t)=\\e(e,-t)\nF(x)=\\e(x+1,2)\nF(V_2(0))")?;
    assert_eq!(
        program,
        "Function V_2(t);\nBegin\n  V_2 := Exp(-t);\nEnd;\nFunction F(x);\nBegin\n  F := ((x+1)^(2));\nEnd;\nBegin\n  F(V_2(0)) =\nEnd;"
    );
    let plain = translate(r"sin(9E1\s(°))+cos(π)+\s(p)")?;
    assert_eq!(plain, "Begin\n  sin(DegToRad(9E1))+cos(pi)+pi =\nEnd;");
    Ok(())
}

#[test]
fn periodic_branches_distinguish_the_period_from_time() -> Result<(), String> {
    let source = r"\d(<fbegin> period)
T=4
<abegin>
wave(t)=
(0 <= t) and (t < T/2) =>
1
(T/2 <= t) and (t < T) =>
-1
<aend>
<fend>
wave(5)";
    let program = translate(source)?;
    assert_eq!(
        program,
        "Function wave(t);\nBegin\n  period := 4;\n  t := mod(t, period);\n  If (0 <= t) and (t < period/2) Then\n    wave := 1\n  Else\n  If (period/2 <= t) and (t < period) Then\n    wave := -1;\nEnd;\nBegin\n  wave(5) =\nEnd;"
    );
    assert!(translate(&source.replace("<fend>", "")).is_err());
    assert!(translate(&source.replace("<aend>", "")).is_err());
    assert!(translate(&source.replace("-1", "")).is_err());
    Ok(())
}

#[test]
fn long_statement_wraps_after_a_sign_without_splitting_an_exponent() -> Result<(), String> {
    let source = format!("R={}1E-4+2", "1+".repeat(245));
    let generated = translate(&source)?;
    assert!(generated.contains("1E-4+\n2;"), "{generated}");
    assert!(
        translate(&format!("{}1", "1+".repeat(8_200))).is_err_and(|e| e.contains("token limit"))
    );
    Ok(())
}

#[test]
fn refuse_invalid_syntax_oversized_output_and_malformed_blocks() {
    for invalid in [
        "U=3\n<abegin>",
        "Time shift: 2",
        "A=while",
        "A=3;B=4",
        "A=(",
        "A=3+",
        "A=3\\",
        "A=1.2.3",
        "F(a,A)=1",
        "x===1",
        "a=\\a(Link,destination)",
        r"\o(U,^)",
        r"\f(A,)",
        r"\i(R,1+2)",
        r"\s(xx)",
        "x=3 V",
        "A=Ω",
        &"x=1\n".repeat(12_000),
        &"1".repeat(65_537),
        &format!("{}a{}", "(".repeat(24), ")".repeat(24)),
    ] {
        assert!(translate(invalid).is_err(), "{invalid:?}");
    }
    assert!(translate("U=10\r\n\r\nU=\\f(1)").is_err_and(|e| e.contains("line 3")));
}
