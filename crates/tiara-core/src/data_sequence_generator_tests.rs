use crate::data_pattern::{PatternDescriptor, PatternMethod};

use super::*;

#[test]
fn every_data_sequence_error_has_specific_text() {
    use crate::data_pattern::PatternError;

    let cases = [
        (
            DataSequenceError::InvalidBitWidth(17),
            "Data width 17 is outside 1 through 16 bits.",
        ),
        (
            DataSequenceError::InvalidGridValue {
                row: 2,
                mode: DataRepresentation::Hexadecimal,
            },
            "Row 2 is not a valid Hex value.",
        ),
        (
            DataSequenceError::InvalidAddress(AddressField::PatternLow),
            "Affected address (low) is not a valid value.",
        ),
        (
            DataSequenceError::InvalidAddress(AddressField::PatternHigh),
            "Affected address (high) is not a valid value.",
        ),
        (
            DataSequenceError::InvalidAddress(AddressField::SimulationStart),
            "Start address is not a valid value.",
        ),
        (
            DataSequenceError::InvalidAddress(AddressField::SimulationStop),
            "Stop address is not a valid value.",
        ),
        (
            DataSequenceError::PatternRangeOrder,
            "Affected address (low) exceeds Affected address (high).",
        ),
        (
            DataSequenceError::SimulationRangeOrder,
            "Start address exceeds Stop address.",
        ),
        (
            DataSequenceError::PatternAddressExceedsCount,
            "Affected address (high) exceeds the sequence count.",
        ),
        (
            DataSequenceError::SimulationAddressExceedsCount,
            "Stop address exceeds the sequence count.",
        ),
        (
            DataSequenceError::ImportLengthMismatch {
                staged: 4,
                imported: 3,
            },
            "Imported word count 3 does not match staged word count 4.",
        ),
        (
            DataSequenceError::Pattern(PatternError::InvalidWidth { bits: 0 }),
            "Pattern width must be from 1 through 32 bits, got 0",
        ),
    ];

    for (error, expected) in cases {
        assert_eq!(error.to_string(), expected);
    }
}

fn pattern() -> PatternDescriptor {
    PatternDescriptor {
        method: PatternMethod::FillOne,
        first: 0,
        last: 1,
        initial: 0xF,
        step: 0,
        limit: 0,
    }
}

#[test]
fn grid_formats_binary_hexadecimal_and_internal_decimal() {
    assert_eq!(
        format_word(0x2A, 8, DataRepresentation::Binary),
        Ok("00101010".to_owned())
    );
    assert_eq!(
        format_word(0x2A, 8, DataRepresentation::Hexadecimal),
        Ok("2A".to_owned())
    );
    assert_eq!(
        format_word(0x2A, 8, DataRepresentation::Decimal),
        Ok("42".to_owned())
    );
    assert_eq!(format_address(3), "0003");
}

#[test]
fn grid_parser_keeps_the_low_sixteen_bits() {
    let words = parse_grid_words(
        &["1".to_owned(), "10000".to_owned()],
        DataRepresentation::Hexadecimal,
    );

    assert_eq!(words, Ok(vec![1, 0]));
}

#[test]
fn field_validation_checks_order_before_count_bounds() {
    let error = validate_generator_fields(pattern(), "2", "1", "0", "5", 1.0, 8, 4);

    assert_eq!(error, Err(DataSequenceError::PatternRangeOrder));
}

#[test]
fn field_validation_allows_high_equal_to_count() {
    let fields = validate_generator_fields(pattern(), "0", "4", "0", "4", 0.5, 8, 4);

    assert!(fields.is_ok());
}

#[test]
fn import_buffer_zero_fills_a_short_file_tail() {
    let mut imported = prepare_import_buffer(4, 8);
    imported.words[..2].copy_from_slice(&[0x12, 0x34]);
    let mut staged = [9, 9, 9, 9];

    let result = replace_staged_from_import(&mut staged, &imported);

    assert_eq!(result, Ok(()));
    assert_eq!(staged, [0x12, 0x34, 0, 0]);
}

#[test]
fn accepted_fill_clears_values_outside_the_generated_range() {
    let mut words = [9, 9, 9, 9];
    let descriptor = PatternDescriptor {
        first: 1,
        last: 2,
        ..pattern()
    };

    let result = fill_staged_words(&mut words, descriptor, 4);

    assert_eq!(result, Ok(()));
    assert_eq!(words, [0, 0xF, 0xF, 0]);
}
