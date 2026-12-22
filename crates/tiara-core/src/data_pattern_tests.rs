use super::*;

#[test]
fn fixed_methods_use_the_supplied_initial_and_keep_values_outside_the_range() {
    let width = PatternWidth::new(8).unwrap();
    let mut output = [0x55_u16; 6];
    let descriptor = PatternDescriptor {
        method: PatternMethod::FillOne,
        first: 1,
        last: 4,
        initial: 0xFF,
        ..PatternDescriptor::default()
    };

    generate_u16_pattern(&mut output, descriptor, width).unwrap();

    assert_eq!(output, [0x55, 0xFF, 0xFF, 0xFF, 0xFF, 0x55]);
}

#[test]
fn walking_methods_rotate_within_the_selected_width() {
    let width = PatternWidth::new(4).unwrap();
    let mut left = [0_u32; 5];
    let mut right = [0_u32; 5];

    generate_u32_pattern(
        &mut left,
        PatternDescriptor {
            method: PatternMethod::WalkOneLeft,
            first: 0,
            last: 4,
            initial: 1,
            ..PatternDescriptor::default()
        },
        width,
    )
    .unwrap();
    generate_u32_pattern(
        &mut right,
        PatternDescriptor {
            method: PatternMethod::WalkZeroRight,
            first: 0,
            last: 4,
            initial: 0b0111,
            ..PatternDescriptor::default()
        },
        width,
    )
    .unwrap();

    assert_eq!(left, [1, 2, 4, 8, 1]);
    assert_eq!(right, [0b0111, 0b1011, 0b1101, 0b1110, 0b0111]);
}

#[test]
fn count_methods_apply_the_recovered_wrap_rules() {
    let width = PatternWidth::new(16).unwrap();
    let mut up = [0_u32; 4];
    let mut down = [9_u32; 6];

    generate_u32_pattern(
        &mut up,
        PatternDescriptor {
            method: PatternMethod::CountUp,
            first: 0,
            last: 3,
            initial: 65_534,
            step: 2,
            ..PatternDescriptor::default()
        },
        width,
    )
    .unwrap();
    generate_u32_pattern(
        &mut down,
        PatternDescriptor {
            method: PatternMethod::CountDown,
            first: 0,
            last: 5,
            initial: 1,
            step: 1,
            limit: 3,
        },
        width,
    )
    .unwrap();

    assert_eq!(up, [65_534, 0, 2, 4]);
    assert_eq!(down, [1, 0, 4, 3, 9, 9]);
}

#[test]
fn a_nonzero_limit_can_shorten_the_effective_output_range() {
    let width = PatternWidth::new(8).unwrap();
    let mut output = [9_u32; 6];

    generate_u32_pattern(
        &mut output,
        PatternDescriptor {
            method: PatternMethod::FillZero,
            first: 1,
            last: 5,
            limit: 3,
            ..PatternDescriptor::default()
        },
        width,
    )
    .unwrap();

    assert_eq!(output, [9, 0, 0, 0, 9, 9]);
}

#[test]
fn invalid_ranges_do_not_change_the_output() {
    let width = PatternWidth::new(8).unwrap();
    let mut output = [7_u16; 3];
    let error = generate_u16_pattern(
        &mut output,
        PatternDescriptor {
            first: 1,
            last: 3,
            ..PatternDescriptor::default()
        },
        width,
    )
    .unwrap_err();

    assert!(matches!(error, PatternError::InvalidRange { .. }));
    assert_eq!(output, [7; 3]);
}

#[test]
fn method_defaults_cover_32_bit_values_without_shift_overflow() {
    let width = PatternWidth::new(32).unwrap();

    assert_eq!(PatternMethod::FillOne.default_initial(width), u32::MAX);
    assert_eq!(
        PatternMethod::WalkOneRight.default_initial(width),
        0x8000_0000
    );
    assert_eq!(
        PatternMethod::WalkZeroRight.default_initial(width),
        0x7FFF_FFFF
    );
}

#[test]
fn method_labels_cover_every_available_pattern() {
    let expected = [
        "Fill with 0",
        "Fill with 1",
        "Shift 1 left",
        "Shift 1 right",
        "Shift 0 left",
        "Shift 0 right",
        "Count up",
        "Count down",
    ];

    assert_eq!(
        PatternMethod::ALL.map(|method| method.to_string()),
        expected.map(str::to_owned)
    );
}

#[test]
fn pattern_errors_report_invalid_widths_and_ranges() {
    let invalid_width = PatternWidth::new(0).expect_err("zero-bit width");
    assert_eq!(
        invalid_width.to_string(),
        "Pattern width must be from 1 through 32 bits, got 0"
    );
    assert!(PatternWidth::new(33).is_err());

    let invalid_range = PatternError::InvalidRange {
        first: 4,
        last: 2,
        output_length: 3,
    };
    assert_eq!(
        invalid_range.to_string(),
        "Pattern range 4..=2 is outside an output of length 3"
    );
}
