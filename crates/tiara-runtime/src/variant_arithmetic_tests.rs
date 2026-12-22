use super::*;

const EVERY_WIDTH: [Width; 6] = [
    Width::Floating,
    Width::Date,
    Width::Integer32,
    Width::Integer64,
    Width::Unsigned64,
    Width::Currency,
];

#[test]
fn the_operation_numbers_run_from_zero_with_no_gaps() {
    // Which is what a table looks like when nothing was removed from it.
    for (at, (code, _)) in OPERATION_CODES.iter().enumerate() {
        assert_eq!(*code, i32::try_from(at).expect("a small table"));
    }
}

#[test]
fn a_number_outside_the_table_asks_for_nothing() {
    assert_eq!(operation_for(-1), None);
    assert_eq!(operation_for(11), None);
    assert_eq!(operation_for(0), Some(Operation::Add));
    assert_eq!(operation_for(10), Some(Operation::Xor));
}

#[test]
fn no_operation_is_numbered_twice() {
    let mut operations: Vec<Operation> = OPERATION_CODES.iter().map(|(_, held)| *held).collect();
    let before = operations.len();
    operations.sort_unstable();
    operations.dedup();

    assert_eq!(operations.len(), before);
}

#[test]
fn each_width_stores_its_own_code_and_they_are_all_different() {
    let mut codes: Vec<u16> = EVERY_WIDTH
        .iter()
        .map(|width| result_code(*width))
        .collect();
    let before = codes.len();
    codes.sort_unstable();
    codes.dedup();

    assert_eq!(codes.len(), before);
}

#[test]
fn the_floating_routine_does_the_four_ordinary_operations_and_no_more() {
    for (_, operation) in OPERATION_CODES {
        let ordinary = matches!(
            operation,
            Operation::Add | Operation::Subtract | Operation::Multiply | Operation::Divide
        );

        assert_eq!(
            accepts(Width::Floating, operation),
            ordinary,
            "{operation:?}"
        );
    }
}

#[test]
fn a_date_can_be_added_and_subtracted_and_nothing_else() {
    assert!(accepts(Width::Date, Operation::Add));
    assert!(accepts(Width::Date, Operation::Subtract));
    assert!(!accepts(Width::Date, Operation::Multiply));
    assert!(!accepts(Width::Date, Operation::And));
}

#[test]
fn the_whole_number_routines_accept_every_operation() {
    for width in [Width::Integer32, Width::Integer64, Width::Unsigned64] {
        for (_, operation) in OPERATION_CODES {
            assert!(accepts(width, operation), "{width:?} {operation:?}");
        }
    }
}

#[test]
fn dividing_is_always_handed_to_the_floating_routine() {
    for width in [
        Width::Integer32,
        Width::Integer64,
        Width::Unsigned64,
        Width::Currency,
    ] {
        assert!(defers_to_floating(width, Operation::Divide), "{width:?}");
    }
}

#[test]
fn which_is_why_dividing_whole_numbers_needs_an_operation_of_its_own() {
    assert!(!defers_to_floating(
        Width::Integer32,
        Operation::IntegerDivide
    ));
    assert_ne!(Operation::Divide, Operation::IntegerDivide);
}

#[test]
fn the_floating_routine_does_not_defer_to_itself() {
    for (_, operation) in OPERATION_CODES {
        assert!(!defers_to_floating(Width::Floating, operation));
        assert!(!defers_to_floating(Width::Date, operation));
    }
}

#[test]
fn only_the_narrowest_whole_number_routine_notices_overflow() {
    assert!(notices_overflow(Width::Integer32));
    assert!(!notices_overflow(Width::Integer64));
    assert!(!notices_overflow(Width::Unsigned64));
}

#[test]
fn so_the_same_overflow_is_handled_in_opposite_ways_by_width() {
    // Narrow: quietly becomes a floating value. Wide: quietly wraps.
    assert!(notices_overflow(Width::Integer32));
    assert!(!notices_overflow(Width::Integer64));
}

#[test]
fn the_checked_operations_are_the_three_that_can_grow_a_value() {
    assert_eq!(OVERFLOW_CHECKED.len(), 3);
    assert!(OVERFLOW_CHECKED.contains(&Operation::Add));
    assert!(OVERFLOW_CHECKED.contains(&Operation::Subtract));
    assert!(OVERFLOW_CHECKED.contains(&Operation::Multiply));
}

#[test]
fn dividing_whole_numbers_and_taking_a_remainder_are_not_checked() {
    // So the most negative value divided by minus one overflows silently.
    assert!(!OVERFLOW_CHECKED.contains(&Operation::IntegerDivide));
    assert!(!OVERFLOW_CHECKED.contains(&Operation::Modulo));
}

#[test]
fn a_shift_count_is_masked_to_the_width_being_shifted() {
    assert_eq!(shift_count_mask(Width::Integer32), 31);
    assert_eq!(shift_count_mask(Width::Integer64), 63);
    assert_eq!(shift_count_mask(Width::Unsigned64), 63);
}

#[test]
fn so_shifting_by_the_whole_width_is_shifting_by_nothing() {
    assert_eq!(0x20 & shift_count_mask(Width::Integer32), 0);
    assert_eq!(0x40 & shift_count_mask(Width::Integer64), 0);
    assert_eq!(0x21 & shift_count_mask(Width::Integer32), 1);
}

#[test]
fn shifting_down_fills_with_zeros_in_every_whole_number_width() {
    // Consistent across the family, which makes it a decision rather than
    // a slip in one routine.
    assert!(shift_down_fills_with_zeros(Width::Integer32));
    assert!(shift_down_fills_with_zeros(Width::Integer64));
    assert!(shift_down_fills_with_zeros(Width::Unsigned64));
}

#[test]
fn so_shifting_a_negative_value_down_makes_it_positive() {
    let held: u32 = 0xFFFF_FFFF;

    assert!(shift_down_fills_with_zeros(Width::Integer32));
    assert_eq!(held >> 1, 0x7FFF_FFFF);
}

#[test]
fn money_is_four_decimal_places_held_as_a_whole_number() {
    assert_eq!(MONEY_SCALE, 10_000);
}

#[test]
fn a_bitwise_operation_on_money_falls_through_to_thirty_two_bits() {
    // Done on the scaled values, with the scale neither removed nor put
    // back.
    for operation in [
        Operation::And,
        Operation::Or,
        Operation::Xor,
        Operation::ShiftLeft,
        Operation::ShiftRight,
        Operation::IntegerDivide,
        Operation::Modulo,
    ] {
        assert!(money_falls_through(operation), "{operation:?}");
    }
}

#[test]
fn the_four_ordinary_operations_on_money_do_not() {
    for operation in [
        Operation::Add,
        Operation::Subtract,
        Operation::Multiply,
        Operation::Divide,
    ] {
        assert!(!money_falls_through(operation), "{operation:?}");
    }
}

#[test]
fn one_way_of_dividing_money_answers_a_floating_value_instead() {
    assert!(money_answers_a_floating_value(
        false,
        true,
        Operation::Divide
    ));
}

#[test]
fn and_it_depends_on_which_side_the_plain_operand_is() {
    // So a division and the same division with the operands exchanged
    // differ in type and not only in value.
    assert!(money_answers_a_floating_value(
        false,
        true,
        Operation::Divide
    ));
    assert!(!money_answers_a_floating_value(
        true,
        false,
        Operation::Divide
    ));
}

#[test]
fn nothing_else_leaves_that_routine_as_anything_but_money() {
    for operation in [Operation::Add, Operation::Subtract, Operation::Multiply] {
        for left in [true, false] {
            for right in [true, false] {
                assert!(
                    !money_answers_a_floating_value(left, right, operation),
                    "{operation:?} {left} {right}"
                );
            }
        }
    }
    assert!(!money_answers_a_floating_value(
        true,
        true,
        Operation::Divide
    ));
}

#[test]
fn multiplying_and_dividing_money_rounds_and_adding_does_not() {
    assert!(money_result_is_rounded(Operation::Multiply));
    assert!(money_result_is_rounded(Operation::Divide));
    assert!(!money_result_is_rounded(Operation::Add));
    assert!(!money_result_is_rounded(Operation::Subtract));
}

#[test]
fn the_narrow_whole_numbers_all_flatten_to_one_width() {
    for code in [0x10u16, 0x11, 0x12] {
        assert_eq!(flattened_code(code, true, false, false), Some(INTEGER));
    }
}

#[test]
fn an_unsigned_value_above_the_signed_limit_flattens_to_a_floating_one() {
    // And stops being exact above fifty-three bits.
    assert_eq!(flattened_code(0x13, true, false, false), Some(INTEGER));
    assert_eq!(flattened_code(0x13, true, true, false), Some(DOUBLE));
}

#[test]
fn a_wide_value_that_fits_flattens_to_the_narrow_width() {
    assert_eq!(flattened_code(0x14, true, false, false), Some(INTEGER));
    assert_eq!(flattened_code(0x14, true, false, true), Some(INTEGER));
}

#[test]
fn one_that_does_not_fit_is_settled_by_a_global() {
    // So whether a large whole number survives exactly is decided
    // somewhere else entirely.
    assert_eq!(flattened_code(0x14, false, false, false), Some(0x14));
    assert_eq!(flattened_code(0x14, false, false, true), Some(DOUBLE));
}

#[test]
fn flattening_a_text_changes_which_kind_of_text_it_is() {
    assert_eq!(flattened_code(0x102, true, false, false), Some(0x8));
}

#[test]
fn a_code_the_flattening_does_not_change_answers_nothing() {
    assert_eq!(flattened_code(INTEGER, true, false, false), None);
    assert_eq!(flattened_code(DOUBLE, true, false, false), None);
}

#[test]
fn a_cell_pointing_at_another_is_followed_to_the_end() {
    assert!(follows_a_pointing_cell(POINTS_AT_ANOTHER_CELL));
    assert!(!follows_a_pointing_cell(INTEGER));
    assert!(!follows_a_pointing_cell(0x102));
}

#[test]
fn nothing_counts_how_far_it_is_followed() {
    // Recorded because a cell made to point at itself would not come
    // back: there is no depth to compare against.
    assert_eq!(POINTS_AT_ANOTHER_CELL, 0x400C);
}

#[test]
fn an_ordinary_code_flattens_by_being_copied() {
    assert!(flattens_by_copying(INTEGER));
    assert!(flattens_by_copying(DOUBLE));
    assert!(flattens_by_copying(0x10E));
}

#[test]
fn the_bound_is_tested_against_the_low_twelve_bits_only() {
    // So the flags above them do not take a code out of the range.
    assert!(flattens_by_copying(0x4000 | 0x5));
    assert!(!flattens_by_copying(0x10F));
}

#[test]
fn anything_holding_many_values_does_not() {
    assert!(!flattens_by_copying(0x2000));
    assert!(!flattens_by_copying(0x2000 | INTEGER));
}

#[test]
fn the_left_hand_cell_is_released_by_the_same_test_the_setters_use() {
    assert!(releases_the_left_hand_cell(0x102));
    assert!(!releases_the_left_hand_cell(INTEGER));
    assert!(!releases_the_left_hand_cell(DOUBLE));
}
