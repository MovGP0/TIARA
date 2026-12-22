use super::*;

mod tests {
    use super::*;

    #[test]
    fn a_cell_is_twenty_four_bytes_with_six_of_them_unread() {
        assert_eq!(CELL_SIZE, 24);
        assert_eq!(TYPE_CODE_OFFSET, 0);
        assert_eq!(VALUE_OFFSET, 8);
        // Two for the code, six nobody reads, sixteen for the value.
        assert_eq!(VALUE_OFFSET - (TYPE_CODE_OFFSET + 2), 6);
    }

    #[test]
    fn a_number_and_a_floating_value_hold_nothing_that_needs_releasing() {
        assert!(!owns_something(EMPTY));
        assert!(!owns_something(INTEGER));
        assert!(!owns_something(DOUBLE));
    }

    #[test]
    fn both_kinds_of_text_do() {
        assert!(owns_something(TEXT));
        assert!(owns_something(NARROW_TEXT));
        assert!(owns_something(FOREIGN_TEXT));
    }

    #[test]
    fn so_does_anything_carrying_the_array_bit() {
        assert!(owns_something(ARRAY));
        assert!(owns_something(ARRAY | INTEGER));
    }

    #[test]
    fn the_mask_asks_about_eight_simple_codes_that_hold_nothing() {
        // A cell passing the test is therefore not proof anything is held.
        assert_eq!(asked_to_release_nothing(), [8, 9, 10, 11, 12, 13, 14, 15]);
    }

    #[test]
    fn none_of_the_codes_actually_stored_are_among_them() {
        let over_eager = asked_to_release_nothing();
        for code in [EMPTY, INTEGER, DOUBLE] {
            assert!(!over_eager.contains(&code), "{code}");
        }
    }

    #[test]
    fn a_kind_is_stored_as_a_plain_number_until_the_table_is_ready() {
        let table = [0x0Cu16, INTEGER, DOUBLE];
        for kind in OBSERVED_KINDS {
            assert_eq!(code_for_kind(&table, false, kind), INTEGER, "{kind}");
        }
    }

    #[test]
    fn the_choice_is_discarded_without_a_word_when_it_is_not() {
        // Two different kinds, one answer, no complaint.
        let table = [0x0Cu16, INTEGER, DOUBLE];

        assert_eq!(
            code_for_kind(&table, false, 1),
            code_for_kind(&table, false, 2)
        );
    }

    #[test]
    fn once_it_is_ready_the_kind_chooses() {
        let table = [0x0Cu16, INTEGER, DOUBLE];

        assert_eq!(code_for_kind(&table, true, 1), INTEGER);
        assert_eq!(code_for_kind(&table, true, 2), DOUBLE);
    }

    #[test]
    fn the_negative_kind_reads_in_front_of_the_table() {
        // Used throughout the default style sheet, and nothing checks it.
        assert!(reads_outside_the_table(3, -4));
        assert!(OBSERVED_KINDS.contains(&-4));
    }

    #[test]
    fn a_kind_past_the_end_is_not_checked_either() {
        assert!(reads_outside_the_table(3, 3));
        assert!(reads_outside_the_table(3, 100));
        assert!(!reads_outside_the_table(3, 2));
    }

    #[test]
    fn an_empty_table_puts_every_kind_outside_it() {
        for kind in OBSERVED_KINDS {
            assert!(reads_outside_the_table(0, kind), "{kind}");
        }
    }

    #[test]
    fn the_two_setters_that_name_their_own_code_name_these() {
        assert_eq!(code_for_double(), DOUBLE);
        assert_eq!(code_for_text(), TEXT);
        assert_ne!(code_for_text(), NARROW_TEXT);
    }

    #[test]
    fn the_narrower_text_is_released_and_copied_but_never_stored() {
        assert!(emptied_before_release(NARROW_TEXT));
        assert!(owns_something(NARROW_TEXT));
        assert_ne!(code_for_text(), NARROW_TEXT);
        assert_ne!(code_for_double(), NARROW_TEXT);
    }

    #[test]
    fn releasing_a_text_empties_the_code_first() {
        assert!(emptied_before_release(TEXT));
        assert!(emptied_before_release(NARROW_TEXT));
    }

    #[test]
    fn nothing_else_needs_that_because_nothing_else_is_released_in_two_steps() {
        assert!(!emptied_before_release(INTEGER));
        assert!(!emptied_before_release(DOUBLE));
        assert!(!emptied_before_release(FOREIGN_TEXT));
    }

    #[test]
    fn a_cell_holding_a_number_copies_as_a_plain_move() {
        assert!(copies_as_plain_bytes(INTEGER));
        assert!(copies_as_plain_bytes(DOUBLE));
        assert!(copies_as_plain_bytes(EMPTY));
    }

    #[test]
    fn a_cell_holding_a_text_does_not() {
        assert!(!copies_as_plain_bytes(TEXT));
        assert!(!copies_as_plain_bytes(NARROW_TEXT));
    }

    #[test]
    fn which_route_a_copy_takes_is_decided_by_the_source_alone() {
        // The destination is released either way, so it cannot be what
        // chooses.
        assert!(copies_as_plain_bytes(INTEGER));
        assert!(!copies_as_plain_bytes(TEXT));
    }

    #[test]
    fn a_cell_copied_onto_itself_is_left_alone() {
        // Without the test the release would throw the value away first.
        assert!(!copy_does_anything(true));
        assert!(copy_does_anything(false));
    }

    #[test]
    fn copying_a_by_reference_text_leaves_two_cells_pointing_at_one_value() {
        assert!(copy_shares_the_value(BY_REFERENCE | TEXT));
        assert!(copy_shares_the_value(BY_REFERENCE | NARROW_TEXT));
    }

    #[test]
    fn copying_a_text_held_outright_does_not() {
        assert!(!copy_shares_the_value(TEXT));
        assert!(!copy_shares_the_value(NARROW_TEXT));
        assert!(!copy_shares_the_value(INTEGER));
    }

    #[test]
    fn a_by_reference_code_still_reads_as_owning_something() {
        // So the release runs on it, and it is the copy that has to know
        // better.
        assert!(owns_something(BY_REFERENCE | TEXT));
    }
}

mod setter_tests {
    use super::*;

    #[test]
    fn every_setter_stores_a_code_that_is_accounted_for() {
        for setter in SETTERS {
            assert!(
                setter.width == 1 || setter.width == 2 || setter.width == 4 || setter.width == 8,
                "{:#010X}",
                setter.routine
            );
            assert!(setter.code > 0, "{:#010X}", setter.routine);
        }
    }

    #[test]
    fn no_routine_is_listed_twice() {
        let mut routines: Vec<u32> = SETTERS.iter().map(|setter| setter.routine).collect();
        let before = routines.len();
        routines.sort_unstable();
        routines.dedup();

        assert_eq!(routines.len(), before);
    }

    #[test]
    fn there_are_more_routines_than_codes() {
        let mut codes: Vec<u16> = SETTERS.iter().map(|setter| setter.code).collect();
        codes.sort_unstable();
        codes.dedup();

        assert_eq!(SETTERS.len(), 22);
        assert_eq!(codes.len(), 18);
    }

    #[test]
    fn four_codes_can_be_stored_by_two_routines_each() {
        assert_eq!(codes_with_two_setters(), [0x3, 0x5, 0x6, 0x7]);
    }

    #[test]
    fn three_of_those_pairs_store_the_code_and_the_value_in_opposite_orders() {
        // Which is visible from outside: the two orders leave a half-done cell
        // in opposite states.
        assert_eq!(disagree_about_order(), [0x5, 0x6, 0x7]);
    }

    #[test]
    fn the_fourth_pair_is_the_same_routine_twice() {
        let ways = setters_for(0x3);

        assert_eq!(ways.len(), 2);
        assert_eq!(ways[0].code, ways[1].code);
        assert_eq!(ways[0].width, ways[1].width);
        assert_eq!(ways[0].code_first, ways[1].code_first);
        assert_ne!(ways[0].routine, ways[1].routine);
    }

    #[test]
    fn the_value_goes_first_for_the_scaled_and_floating_types_and_only_those() {
        assert_eq!(stored_value_first(), [0x4, 0x5, 0x6, 0x7]);
    }

    #[test]
    fn the_single_precision_type_has_no_code_first_twin() {
        // So it is the one of the four that cannot be stored both ways.
        assert_eq!(setters_for(0x4).len(), 1);
        assert!(!codes_with_two_setters().contains(&0x4));
    }

    #[test]
    fn the_two_ways_of_storing_a_double_agree_on_everything_but_the_order() {
        let ways = setters_for(DOUBLE);

        assert_eq!(ways.len(), 2);
        assert_eq!(ways[0].width, ways[1].width);
        assert_ne!(ways[0].code_first, ways[1].code_first);
    }

    #[test]
    fn signedness_is_in_the_code_alone_and_not_in_how_much_is_written() {
        // A small signed number and a plain word are both two bytes.
        for (first, second) in [(0x2u16, 0x12u16), (0x10, 0x11), (0x14, 0x15)] {
            let a = setters_for(first);
            let b = setters_for(second);

            assert_eq!(a[0].width, b[0].width, "{first:#x} {second:#x}");
            assert_ne!(first, second);
        }
    }

    #[test]
    fn true_is_every_bit_set_and_not_one() {
        assert_eq!(boolean_as_stored(true), TRUE_AS_STORED);
        assert_eq!(boolean_as_stored(false), 0);
        assert_ne!(boolean_as_stored(true), 1);
    }

    #[test]
    fn so_a_boolean_read_as_a_number_is_minus_one() {
        // The wrap is the point: the same two bytes read as a signed number.
        assert_eq!(
            i16::from_le_bytes(boolean_as_stored(true).to_le_bytes()),
            -1
        );
    }

    #[test]
    fn a_boolean_is_as_wide_as_a_small_number_which_is_why_that_matters() {
        assert_eq!(setters_for(0xB)[0].width, setters_for(0x2)[0].width);
    }

    #[test]
    fn the_five_setters_that_take_a_reference_all_store_a_code_that_holds_one() {
        for setter in SETTERS.iter().filter(|setter| setter.takes_a_reference) {
            assert!(owns_something(setter.code), "{:#06X}", setter.code);
        }
        assert_eq!(
            SETTERS
                .iter()
                .filter(|setter| setter.takes_a_reference)
                .count(),
            5
        );
    }

    #[test]
    fn one_code_that_is_stored_is_among_the_ones_the_mask_over_reports() {
        // So the mask being a bit test is not merely hypothetical: a cell
        // holding a boolean is asked to release something every time it is
        // reused, and nothing happens.
        let over_reported = asked_to_release_nothing();
        let stored_and_flagged: Vec<u16> = SETTERS
            .iter()
            .filter(|setter| !setter.takes_a_reference)
            .map(|setter| setter.code)
            .filter(|code| over_reported.contains(code))
            .collect();

        assert_eq!(stored_and_flagged, [0xB]);
    }

    #[test]
    fn every_other_setter_that_takes_no_reference_stores_a_code_that_holds_nothing() {
        for setter in SETTERS
            .iter()
            .filter(|setter| !setter.takes_a_reference && setter.code != 0xB)
        {
            assert!(!owns_something(setter.code), "{:#06X}", setter.code);
        }
    }

    #[test]
    fn the_two_interface_codes_are_stored_identically() {
        let first = setters_for(INTERFACE_CODES[0]);
        let second = setters_for(INTERFACE_CODES[1]);

        assert_eq!(first[0].width, second[0].width);
        assert_eq!(first[0].code_first, second[0].code_first);
        assert_eq!(first[0].takes_a_reference, second[0].takes_a_reference);
        assert_ne!(INTERFACE_CODES[0], INTERFACE_CODES[1]);
    }

    #[test]
    fn every_setter_that_takes_a_reference_writes_eight_bytes_first() {
        // Blanked before the code is set, so a half-done cell holds nothing
        // rather than something stale.
        for setter in SETTERS.iter().filter(|setter| setter.takes_a_reference) {
            assert_eq!(setter.width, 8, "{:#010X}", setter.routine);
            assert!(setter.code_first, "{:#010X}", setter.routine);
        }
    }

    #[test]
    fn emptying_a_cell_holding_a_number_is_one_store() {
        assert!(empties_by_writing_the_code_alone(INTEGER));
        assert!(empties_by_writing_the_code_alone(DOUBLE));
        assert!(empties_by_writing_the_code_alone(EMPTY));
    }

    #[test]
    fn emptying_one_holding_a_text_is_not() {
        assert!(!empties_by_writing_the_code_alone(TEXT));
        assert!(!empties_by_writing_the_code_alone(NARROW_TEXT));
        for code in INTERFACE_CODES {
            assert!(!empties_by_writing_the_code_alone(code), "{code:#x}");
        }
    }

    #[test]
    fn the_two_setters_given_routines_of_their_own_are_in_the_table_too() {
        assert!(SETTERS.iter().any(|setter| setter.routine == 0x0046_8860));
        assert!(SETTERS.iter().any(|setter| setter.routine == 0x0046_8A10));
        assert_eq!(setters_for(TEXT).len(), 1);
    }
}
