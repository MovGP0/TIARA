use super::{MAX_SOURCE_BYTES, MAX_TEMPLATE_BYTES, encode};

// A synthetic prior record specifies the worksheet dialect. Nothing in
// these checks depends on an external installation or generated output.
const TEMPLATE: &[u8] = b"\xff\r\n.EQN 6 0 2 0\r\n1\x11\r\n";

fn appended(source: &str) -> Result<Vec<u8>, String> {
    let output = encode(TEMPLATE, &[], source)?;
    assert_eq!(&output[..TEMPLATE.len()], TEMPLATE);
    Ok(output[TEMPLATE.len()..].to_vec())
}

#[test]
fn assignments_precede_all_nonempty_lines_and_keep_supplied_order() -> Result<(), String> {
    let symbols = [("R2".into(), "1,5E3".into()), ("Vin".into(), "12".into())];
    let encoded = encode(TEMPLATE, &symbols, "\r\n V=R2·I\r\n\nP=Vin*I\n")?;
    let records = concat!(
        ".EQN 6 0 10 0\r\n{0:R}NAME[2:1.5*(10)^(3)\x11\r\n",
        ".EQN 6 0 12 0\r\n{0:Vin}NAME:12\x11\r\n",
        ".EQN 6 0 14 0\r\n{0:V}NAME:{0:R}NAME[2*{0:I}NAME\x11\r\n",
        ".EQN 6 0 16 0\r\n{0:P}NAME:{0:Vin}NAME*{0:I}NAME\x11\r\n",
        "\x11\r\n"
    );
    assert_eq!(encoded, [TEMPLATE, records.as_bytes()].concat());
    Ok(())
}

#[test]
fn fractions_exponents_and_both_index_forms_preserve_grouping() -> Result<(), String> {
    let body = appended(r"\i(P,in)=\f(\e(U,2),\i(R,12)+R)")?;
    assert_eq!(
        body,
        b".EQN 6 0 10 0\r\n{0:Pin}NAME:(({0:U}NAME)^(2))/({0:R}NAME[12+{0:R}NAME)\x11\r\n\x11\r\n"
    );
    Ok(())
}

#[test]
fn both_continuation_markers_and_split_assignments_keep_one_row() -> Result<(), String> {
    let body = appended("V(2)=\r\n +0.5*\\\r\nV1+|\nAbs(-2e-6)")?;
    assert_eq!(
        body,
        b".EQN 6 0 10 0\r\n{0:V}NAME(2):0.5*{0:V1}NAME+|(-2*(10)^(-6))\x11\r\n\x11\r\n"
    );
    Ok(())
}

#[test]
fn symbol_rewrites_and_degrees_are_limited_to_their_tokens() -> Result<(), String> {
    let body = appended(r"\s(f)=DegToRad(90)+\s(e)+30\s(°)+DegToRadians")?;
    assert_eq!(
        body,
        b".EQN 6 0 10 0\r\n{0:\\P}NAME:{0:deg}NAME*(90)+{0:\\F}NAME+30*{0:deg}NAME+{0:DegToRadians}NAME\x11\r\n\x11\r\n"
    );
    Ok(())
}

#[test]
fn require_unambiguous_template_and_preserve_its_trailer() -> Result<(), String> {
    let template = b".EQN 6 0 3 12\r\nA\x11\r\n";
    let encoded = encode(template, &[], "1")?;
    assert_eq!(
        &encoded[template.len()..],
        b".EQN 6 0 10 12\r\n1\x11\r\n\x11\r\n"
    );
    for invalid in [
        b"".as_slice(),
        b"X\r\n",
        b".EQN 6 0 2 0\r\n",
        b".EQN 6 0 2 0\r\nmissing terminator\r\n",
        &[template.as_slice(), TEMPLATE].concat(),
        &vec![0; MAX_TEMPLATE_BYTES + 1],
    ] {
        assert!(encode(invalid, &[], "1").is_err());
    }
    Ok(())
}

#[test]
fn refuse_unrepresentable_expressions_instead_of_truncating_the_worksheet() {
    for invalid in [
        "",
        "U=",
        "U=3|",
        "|\n\n",
        "a=(",
        "U=Ω",
        "A=1.2.3",
        "A=2 R",
        "1\x11",
        "A=2=3",
        "A=1e",
        "U=1e9999",
        r"\a(Click,https://example.org)",
        r"\o(X,^)",
        r"\f(1,)",
        r"\f(a=b,1)",
        r"\s(xx)",
        r"\i(,1)",
        r"\i(a,1+2)",
        r"\f(2,1",
        &"1".repeat(MAX_SOURCE_BYTES + 1),
    ] {
        assert!(appended(invalid).is_err(), "{invalid:?}");
    }
    for (name, value) in [
        ("", "1"),
        ("R1", "1k"),
        ("R", "NaN"),
        ("U", "1\r\n2"),
        ("2A", "3"),
    ] {
        assert!(encode(TEMPLATE, &[(name.into(), value.into())], "U=1").is_err());
    }
    let symbol = ("R1".into(), "1".into());
    assert!(encode(TEMPLATE, &[symbol.clone(), symbol], "U=1").is_err());
}
