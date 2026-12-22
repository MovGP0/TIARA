use super::*;

fn assert_close(actual: f64, expected: f64) {
    let tolerance = f64::EPSILON.max(expected.abs() * f64::EPSILON);
    assert!((actual - expected).abs() <= tolerance);
}

#[test]
fn automatic_scale_uses_thousand_steps_and_optional_digits() {
    assert_eq!(format_display_value(0.001_25, 3), "1.25m");
    assert_eq!(format_display_value(1_500.0, 3), "1.5k");
    assert_eq!(format_display_value(0.0, 3), "0");
}

#[test]
fn parser_accepts_decimal_scientific_and_engineering_values() {
    for (source, expected) in [
        ("1.25", 1.25),
        ("2e3", 2_000.0),
        ("3.3k", 3_300.0),
        ("4MEG", 4_000_000.0),
        ("6M", 6_000_000.0),
        ("6m", 0.006),
        ("5µ", 0.000_005),
    ] {
        let Ok(actual) = parse_engineering_number(source) else {
            panic!("{source} must be a valid engineering number");
        };
        assert_close(actual, expected);
    }
    assert!(parse_engineering_number("4watts").is_err());
}

#[test]
fn prefix_style_selects_the_micro_character() {
    assert_eq!(
        format_engineering_with_prefix(
            0.000_001,
            Some(2),
            EngineeringScale::Automatic,
            PrefixStyle::Spice,
        ),
        "1u"
    );
    assert_eq!(
        format_engineering_with_prefix(
            0.000_001,
            Some(2),
            EngineeringScale::Automatic,
            PrefixStyle::Si,
        ),
        "1µ"
    );
}

#[test]
fn unscaled_mode_does_not_attach_a_prefix() {
    assert_eq!(
        format_engineering_with_prefix(
            1_500.0,
            Some(2),
            EngineeringScale::Unscaled,
            PrefixStyle::Spice,
        ),
        "1500"
    );
}

#[test]
fn values_outside_the_engineering_range_use_scientific_notation() {
    assert_eq!(format_display_value(1e15, 2), "1E+15");
    assert_eq!(format_display_value(1e-16, 2), "1E-16");
}

#[test]
fn decimal_step_moves_between_adjacent_decade_grid_points() {
    assert_close(
        step_decimal_value(9.0, DecimalStepDirection::Increase, 1e-6),
        10.0,
    );
    assert_close(
        step_decimal_value(10.0, DecimalStepDirection::Decrease, 1e-6),
        9.0,
    );
    assert_close(
        step_decimal_value(12.5, DecimalStepDirection::Decrease, 1e-6),
        10.0,
    );
    assert_close(
        step_decimal_value(-10.0, DecimalStepDirection::Increase, 1e-6),
        -9.0,
    );
}

#[test]
fn decimal_step_uses_the_supplied_zero_step() {
    assert_close(
        step_decimal_value(0.0, DecimalStepDirection::Increase, 1e-6),
        1e-6,
    );
    assert_close(
        step_decimal_value(0.0, DecimalStepDirection::Decrease, 1e-12),
        -1e-12,
    );
    assert!(step_decimal_value(f64::NAN, DecimalStepDirection::Increase, 1.0).is_nan());
}
