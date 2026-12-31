use super::{Error, Names, evaluate, evaluate_native, evaluate_with};

#[test]
fn native_analysis_scales_literals_without_changing_spice_or_function_names() {
    for (text, expected) in [
        ("1M", 1e6),
        ("1m", 1e-3),
        ("1meg", 1e6),
        ("1MHz / 1mHz", 1e9),
        ("MAX(2.5e-1M, 10k) + 2m", 250_000.002),
        ("2µs + 1μs", 3e-6),
    ] {
        assert!(near(evaluate_native(text).unwrap(), expected), "{text}");
    }
    assert!(near(evaluate("1M").unwrap(), 1e-3));
    assert_eq!(evaluate_native("M"), Err(Error::Unknown("M".to_owned())));
    assert!(evaluate_native(&"1M+".repeat(100)).is_err());
}

#[test]
fn every_expression_error_has_a_specific_message() {
    assert_eq!(
        Error::EndedTooSoon.to_string(),
        "the expression ends too soon"
    );
    assert_eq!(Error::Unexpected('@').to_string(), "'@' means nothing here");
    assert_eq!(
        Error::NotANumber(".".to_owned()).to_string(),
        "'.' is not a number"
    );
    assert_eq!(
        Error::Unknown("x".to_owned()).to_string(),
        "nothing defines 'x'"
    );
    assert_eq!(
        Error::NoSuchFunction("f".to_owned()).to_string(),
        "there is no function 'f'"
    );
    assert_eq!(Error::Unbalanced.to_string(), "the brackets do not match");
    assert_eq!(
        Error::LeftOver("x".to_owned()).to_string(),
        "'x' is left over"
    );
    assert_eq!(
        Error::Circular("x".to_owned()).to_string(),
        "'x' is defined in terms of itself"
    );
}

/// Close enough for a number that went through floating point.
fn near(left: f64, right: f64) -> bool {
    (left - right).abs() < 1e-9 * right.abs().max(1.0)
}

#[test]
fn a_bare_number_is_itself() {
    assert!(near(evaluate("42").unwrap(), 42.0));
    assert!(near(evaluate("4.7").unwrap(), 4.7));
    assert!(near(evaluate(" 2.5e3 ").unwrap(), 2500.0));
    assert!(near(evaluate("1e-3").unwrap(), 0.001));
}

#[test]
fn the_operators_bind_the_way_arithmetic_does() {
    assert!(near(evaluate("2+3*4").unwrap(), 14.0));
    assert!(near(evaluate("(2+3)*4").unwrap(), 20.0));
    assert!(near(evaluate("10/4").unwrap(), 2.5));
    assert!(near(evaluate("10-4-3").unwrap(), 3.0));
    assert!(near(evaluate("2^3").unwrap(), 8.0));
    // A power groups to the right, so this is two to the ninth.
    assert!(near(evaluate("2^3^2").unwrap(), 512.0));
}

#[test]
fn a_leading_minus_is_a_sign_and_not_a_subtraction() {
    assert!(near(evaluate("-5").unwrap(), -5.0));
    assert!(near(evaluate("3*-2").unwrap(), -6.0));
    assert!(near(evaluate("--4").unwrap(), 4.0));
    assert!(near(evaluate("-2^2").unwrap(), -4.0));
    assert!(near(evaluate("2^-3").unwrap(), 0.125));
}

#[test]
fn the_engineering_suffixes_mean_what_they_do_in_spice() {
    assert!(near(evaluate("1k").unwrap(), 1e3));
    assert!(near(evaluate("4.7K").unwrap(), 4700.0));
    assert!(near(evaluate("10u").unwrap(), 1e-5));
    assert!(near(evaluate("100n").unwrap(), 1e-7));
    assert!(near(evaluate("2p").unwrap(), 2e-12));
    assert!(near(evaluate("3G").unwrap(), 3e9));
}

#[test]
fn a_million_is_meg_because_m_is_a_thousandth() {
    assert!(near(evaluate("1m").unwrap(), 1e-3));
    assert!(near(evaluate("1meg").unwrap(), 1e6));
    assert!(near(evaluate("1MEG").unwrap(), 1e6));
    // And the one that would otherwise be wrong by a billion.
    assert!(near(evaluate("2M").unwrap(), 2e-3));
}

#[test]
fn a_unit_after_a_number_does_not_change_what_it_is_worth() {
    assert!(near(evaluate("10Ohm").unwrap(), 10.0));
    assert!(near(evaluate("1kOhm").unwrap(), 1000.0));
    assert!(near(evaluate("10uF").unwrap(), 1e-5));
}

#[test]
fn a_name_stands_for_what_it_was_given() {
    let mut names = Names::new();
    names.insert("Vcc".to_owned(), 12.0);
    names.insert("gain".to_owned(), 2.5);

    assert!(near(evaluate_with("Vcc", &names).unwrap(), 12.0));
    assert!(near(evaluate_with("2*Vcc", &names).unwrap(), 24.0));
    // Case does not matter, because the editor already refuses two names
    // that differ only in case.
    assert!(near(evaluate_with("vcc*GAIN", &names).unwrap(), 30.0));
}

#[test]
fn a_name_nothing_defines_says_so() {
    assert_eq!(evaluate("Vcc"), Err(Error::Unknown("Vcc".to_owned())));
}

#[test]
fn the_usual_functions_are_there() {
    assert!(near(evaluate("sqrt(2)").unwrap(), std::f64::consts::SQRT_2));
    assert!(near(evaluate("abs(-3)").unwrap(), 3.0));
    assert!(near(evaluate("max(2,7)").unwrap(), 7.0));
    assert!(near(evaluate("min(2,7)").unwrap(), 2.0));
    assert!(near(evaluate("pow(2,10)").unwrap(), 1024.0));
    assert!(near(evaluate("log(1000)").unwrap(), 3.0));
    assert!(near(evaluate("exp(0)").unwrap(), 1.0));
    assert!(near(evaluate("sin(0)").unwrap(), 0.0));
    assert!(near(evaluate("cos(pi)").unwrap(), -1.0));
}

#[test]
fn a_function_nothing_defines_says_so() {
    assert_eq!(
        evaluate("wobble(2)"),
        Err(Error::NoSuchFunction("wobble".to_owned()))
    );
    // And one given the wrong number of arguments.
    assert_eq!(
        evaluate("sqrt(1,2)"),
        Err(Error::NoSuchFunction("sqrt".to_owned()))
    );
}

#[test]
fn what_is_wrong_is_said_rather_than_guessed_at() {
    assert_eq!(evaluate(""), Err(Error::EndedTooSoon));
    assert_eq!(evaluate("2+"), Err(Error::EndedTooSoon));
    assert_eq!(evaluate("(2+3"), Err(Error::Unbalanced));
    assert_eq!(evaluate("2 3"), Err(Error::LeftOver("3".to_owned())));
    assert_eq!(evaluate("#"), Err(Error::Unexpected('#')));
}

#[test]
fn an_expression_of_several_parts_comes_out_whole() {
    let mut names = Names::new();
    names.insert("Vin".to_owned(), 5.0);
    names.insert("R".to_owned(), 1e3);

    assert!(near(
        evaluate_with("sqrt(2)*Vin/2", &names).unwrap(),
        std::f64::consts::SQRT_2 * 2.5
    ));
    assert!(near(evaluate_with("Vin/R", &names).unwrap(), 5e-3));
    assert!(near(
        evaluate_with("(Vin + 1) * 2k", &names).unwrap(),
        12_000.0
    ));
}
