#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::{Arguments, decode, parse};
use crate::spice_commands::parse_number;

fn decimal(token: &str) -> Result<f64, String> {
    token.parse().map_err(|_| format!("Cannot decode {token}"))
}

#[test]
fn two_numbers_keep_the_ceiling_inherited_and_the_start_at_zero() {
    assert_eq!(
        decode(&["0.125", "12.5"], decimal).unwrap(),
        Arguments {
            print_step: 0.125,
            final_time: 12.5,
            no_print_until: 0.0,
            step_ceiling: None,
            startup_requested: false,
        }
    );
}

#[test]
fn optional_numbers_retain_distinct_display_start_and_step_ceiling() {
    let actual = decode(&["0.1", "15", "3", "0.025"], decimal).unwrap();
    assert_eq!(actual.print_step, 0.1);
    assert_eq!(actual.final_time, 15.0);
    assert_eq!(actual.no_print_until, 3.0);
    assert_eq!(actual.step_ceiling, Some(0.025));
    assert!(!actual.startup_requested);
    assert_eq!(
        decode(&["0.1", "15", "3"], decimal).unwrap().step_ceiling,
        None
    );
}

#[test]
fn zero_print_step_is_valid_and_does_not_manufacture_samples() {
    let actual = decode(&["0", "1"], decimal).unwrap();
    assert_eq!(actual.print_step, 0.0);
    assert_eq!(actual.step_ceiling, None);
}

#[test]
fn print_step_larger_than_duration_is_not_rejected_by_an_invented_rule() {
    assert_eq!(decode(&["10", "1"], decimal).unwrap().print_step, 10.0);
}

#[test]
fn startup_keywords_set_the_same_flag_at_every_optional_argument_boundary() {
    for keyword in ["UIC", "skipbp"] {
        for values in [
            vec!["0", "1", keyword],
            vec!["0", "1", "0.25", keyword],
            vec!["0", "1", "0.25", "0.01", keyword],
        ] {
            assert!(decode(&values, decimal).unwrap().startup_requested);
        }
    }
}

#[test]
fn incomplete_extra_and_misplaced_tokens_are_refused() {
    for values in [
        vec![],
        vec!["1"],
        vec!["1", "UIC"],
        vec!["1", "2", "3", "4", "5"],
        vec!["1", "2", "UIC", "SKIPBP"],
        vec!["1", "2", "UIC", "0.1"],
        vec!["1", "2", "unknown"],
    ] {
        assert!(decode(&values, decimal).is_err(), "{values:?}");
    }
}

#[test]
fn invalid_ranges_do_not_return_partial_requests() {
    for values in [
        vec!["-1", "2"],
        vec!["0", "0"],
        vec!["0", "-1"],
        vec!["0", "2", "-1"],
        vec!["0", "2", "2"],
        vec!["0", "2", "3"],
        vec!["0", "2", "0", "0"],
        vec!["0", "2", "0", "-1"],
    ] {
        assert!(decode(&values, decimal).is_err(), "{values:?}");
    }
}

#[test]
fn nonfinite_numbers_are_refused_in_each_position() {
    for bad in ["NaN", "inf", "-inf", "1e999"] {
        for index in 0..4 {
            let mut values = ["0.1", "2", "0", "0.01"];
            values[index] = bad;
            assert!(decode(&values, decimal).is_err(), "{values:?}");
        }
    }
}

#[test]
fn numeric_language_is_supplied_and_tokens_are_not_rewritten() {
    let tokens = ["custom-step", "custom-end", "UIC"];
    let actual = decode(&tokens, |token| match token {
        "custom-step" => Ok(0.25),
        "custom-end" => Ok(4.0),
        _ => Err("Unexpected numeric token".into()),
    })
    .unwrap();
    assert_eq!(actual.print_step, 0.25);
    assert_eq!(actual.final_time, 4.0);
    assert_eq!(tokens, ["custom-step", "custom-end", "UIC"]);
    assert!(actual.startup_requested);
}

#[test]
fn numeric_diagnostic_identifies_the_argument_and_preserves_the_cause() {
    assert_eq!(
        decode(&["0", "bad"], decimal).unwrap_err(),
        ".tran final time: Cannot decode bad"
    );
}

#[test]
fn spice_literals_preserve_exponents_and_case_insensitive_scales() {
    for (token, expected) in [
        ("-2.5e-2KOhm", -25.0),
        ("+1.25E+2uF", 125.0e-6),
        ("3MEG", 3e6),
        ("4M", 4e-3),
        (".5Mil", 12.7e-6),
        ("3.4V", 3.4),
        ("2k2", 22e3),
    ] {
        let actual = parse_number(token).unwrap();
        assert!(
            (actual - expected).abs() <= expected.abs() * 1e-14,
            "{token}"
        );
    }
    for token in [
        "1e", "1e+", "1e999", "1e308T", "1.2.3k", "1 k", "NaN", "inf", "",
    ] {
        assert!(parse_number(token).is_err(), "{token}");
    }
}

#[test]
fn parses_transient_source_with_units_whitespace_comment_and_startup() {
    let arguments = parse(" \t50ns\t20u 2.5e-6  10N sKiPbP ; setup for the transient run").unwrap();
    assert!((arguments.print_step - 50e-9).abs() < 1e-22);
    assert!((arguments.final_time - 20e-6).abs() < 1e-19);
    assert_eq!(arguments.no_print_until, 2.5e-6);
    assert_eq!(arguments.step_ceiling, Some(10e-9));
    assert!(arguments.startup_requested);
}
