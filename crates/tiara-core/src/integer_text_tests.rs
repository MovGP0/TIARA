use super::*;

#[test]
fn parses_supported_signed_decimal_and_hexadecimal_forms() {
    assert_eq!(parse_i32("  +42"), Ok(42));
    assert_eq!(parse_i32("-2147483648"), Ok(i32::MIN));
    assert_eq!(parse_i32("0x7fffffff"), Ok(i32::MAX));
    assert_eq!(parse_i32("-$80000000"), Ok(i32::MIN));
    assert_eq!(parse_i32("x2a"), Ok(42));
}

#[test]
fn rejects_missing_digits_trailing_text_and_overflow() {
    for value in ["", "  ", "+", "0x", "42 ", "12ms", "2147483648"] {
        assert!(parse_i32(value).is_err(), "accepted {value:?}");
    }
}
