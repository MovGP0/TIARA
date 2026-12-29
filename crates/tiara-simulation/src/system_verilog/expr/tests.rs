use super::{Expr, Value};
use tiara_hdl_syntax::{Language, tokens};

fn parse(source: &str) -> Result<Expr, String> {
    let words = tokens(source, Language::Verilog).map_err(|why| why.to_string())?;
    let mut rest = words.as_slice();
    let expr = Expr::parse(&mut rest)?;
    if rest.is_empty() {
        Ok(expr)
    } else {
        Err(format!("Unexpected trailing tokens {rest:?}"))
    }
}

fn evaluate(source: &str, width: Option<usize>) -> Result<Value, String> {
    parse(source)?.eval(&|_| None, width)
}

#[test]
fn assignments_propagate_before_arithmetic_but_keep_self_determined_inputs() -> Result<(), String> {
    for (source, width, expected) in [
        ("4'hf + 4'b1", 5, "10000"),
        ("(4'hf + 4'b1) >> 1", 5, "01000"),
        ("4'hf + 4'b1", 4, "0000"),
        ("4'hf + 4'b1 == 5'd16", 4, "0001"),
        ("{4'hf + 4'b1, 1'b1}", 6, "000001"),
        ("3'd7 * 3'd7", 6, "110001"),
        ("1 - 2", 5, "11111"),
        ("'1", 7, "1111111"),
        ("'z", 3, "zzz"),
        ("'x", 4, "xxxx"),
        ("~'0", 3, "111"),
        ("2'b10 << 64", 3, "000"),
        ("1 | 2 & 4", 3, "001"),
        ("1 + 2 * 3", 3, "111"),
        ("(1 + 2) * 3", 4, "1001"),
        ("9 % 5 + 6 / 3", 3, "110"),
        ("64'hffff_ffff_ffff_ffff + 1", 1, "0"),
    ] {
        let v = evaluate(source, Some(width))?;
        assert_eq!(v.width(), width);
        assert_eq!(v.format('b'), expected, "{source}");
    }
    Ok(())
}

#[test]
fn unknowns_are_preserved_merged_or_masked_by_the_operator() -> Result<(), String> {
    for (source, expected) in [
        ("4'bx0z1 & 4'b0110", "00x0"),
        ("4'bx0z1 | 4'b0110", "x111"),
        ("4'bx0z1 ^ 4'b0110", "x1x1"),
        ("~4'bx0z1", "x1x0"),
        ("2'bxz == 2'bxz", "x"),
        ("2'bxz === 2'bxz", "1"),
        ("2'bxz !== 2'bxx", "1"),
        ("2'bx0 != 2'bx1", "1"),
        ("'z <= 1", "x"),
        ("'z && 0", "0"),
        ("'x || 1", "1"),
        ("!2'bx1", "0"),
        ("&3'bx10", "0"),
        ("~|3'bx10", "0"),
        ("^3'b111", "1"),
        ("2'b11 >> 'z", "xx"),
        ("4'b1010 / 4'b0000", "xxxx"),
        ("4'b1010 + 4'b00z0", "xxxx"),
        ("'x ? 4'b1z10 : 4'b1z00", "1zx0"),
        ("0 ? 2'b00 : 1 ? 2'b10 : 2'b01", "10"),
        ("5'hz", "zzzzz"),
        ("4'b1z01[2]", "z"),
        ("4'b1z01[5:2]", "xx1z"),
        ("4'b0010['x]", "x"),
    ] {
        assert_eq!(evaluate(source, None)?.format('b'), expected, "{source}");
    }
    Ok(())
}

#[test]
fn signals_indices_and_delimiters_are_visible_to_the_caller() -> Result<(), String> {
    let words = tokens(
        "{Data[i], Data[3:2], en} == 4'b1100, next",
        Language::Verilog,
    )
    .map_err(|why| why.to_string())?;
    let mut rest = words.as_slice();
    let expr = Expr::parse(&mut rest)?;
    assert_eq!(rest, [",", "next"]);
    assert_eq!(expr.names(), ["Data", "i", "Data", "en"]);
    assert!(expr.eval(&|_| None, None).is_err());
    let lookup = |name: &str| match name {
        "Data" => Some(Value::new(10, 0, 4)),
        "i" => Some(Value::new(1, 0, 2)),
        "en" => Some(Value::new(0, 0, 1)),
        _ => None,
    };
    assert_eq!(expr.eval(&lookup, None)?.truth(), Some(true));
    Ok(())
}

#[test]
fn formatting_uses_packed_width_and_marks_partially_unknown_digits() -> Result<(), String> {
    let value = evaluate("12'h02f", None)?;
    assert_eq!(value.format('h'), "02f");
    assert_eq!(value.format('o'), "0057");
    assert_eq!(value.format('d'), "47");
    assert_eq!(value.bit(0), '1');
    assert_eq!(value.bit(99), 'X');
    assert_eq!(Value::high_z(4).bit(2), 'Z');
    assert_eq!(evaluate("8'bxz01_zzzz", None)?.format('h'), "Xz");
    assert_eq!(evaluate("8'b0001_zzzz", None)?.format('d'), "Z");
    Ok(())
}

#[test]
fn oversized_unsupported_or_malformed_inputs_are_refused() {
    for source in [
        "65'd0",
        "0'd1",
        "8'sh01",
        "4'b1234",
        "18446744073709551616",
        "{64'b0,1'b0}",
        "1[0:1]",
        "1[64:1]",
        "1 +",
        "++a",
        "1**2",
        "{3{1'b0}}",
        "foo()",
        "$signed(1)",
        "1 ? 0",
        "1 = = 1",
        "1[foo:0]",
    ] {
        assert!(evaluate(source, None).is_err(), "{source}");
    }
    assert!(evaluate("1", Some(65)).is_err());
    assert!(evaluate("1", Some(0)).is_err());
    assert!(parse(&"!".repeat(10_000)).is_err());
    assert!(parse(&"1 + ".repeat(10_000)).is_err());
}
