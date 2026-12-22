use super::*;

mod tests {
    use super::*;
    use crate::variant_value::{DOUBLE, INTEGER};

    #[test]
    fn no_kind_is_listed_twice_across_the_two_tables() {
        let mut codes: Vec<u16> = READ_AS_INTEGER
            .iter()
            .chain(ALSO_READ.iter())
            .map(|row| row.code)
            .collect();
        let before = codes.len();
        codes.sort_unstable();
        codes.dedup();

        assert_eq!(codes.len(), before);
    }

    #[test]
    fn an_empty_cell_reads_as_zero_and_nothing_is_said() {
        assert_eq!(conversion_for(0), Some(Conversion::SilentlyZero));
    }

    #[test]
    fn a_null_cell_reads_as_zero_too_unless_a_global_says_otherwise() {
        // So the difference between empty and null is not what they mean but
        // whether anyone is told.
        assert_eq!(conversion_for(NULL_CODE), Some(Conversion::ZeroOrRaised));
        assert!(null_is_reported(true));
        assert!(!null_is_reported(false));
    }

    #[test]
    fn so_a_null_reaching_arithmetic_cannot_be_told_from_a_zero() {
        assert!(!null_is_reported(false));
        assert_eq!(conversion_for(0), Some(Conversion::SilentlyZero));
    }

    #[test]
    fn a_boolean_is_widened_keeping_its_sign() {
        // Which is the same conclusion the setter reaches from the other side.
        assert_eq!(conversion_for(0xB), Some(Conversion::SignExtended));
        assert_eq!(
            i32::from(i16::from_le_bytes(
                crate::variant_value::boolean_as_stored(true).to_le_bytes()
            )),
            -1
        );
    }

    #[test]
    fn the_signed_narrow_kinds_keep_their_sign_and_the_unsigned_ones_do_not() {
        assert_eq!(conversion_for(0x2), Some(Conversion::SignExtended));
        assert_eq!(conversion_for(0x10), Some(Conversion::SignExtended));
        assert_eq!(conversion_for(0x11), Some(Conversion::ZeroExtended));
        assert_eq!(conversion_for(0x12), Some(Conversion::ZeroExtended));
    }

    #[test]
    fn floating_values_and_dates_are_rounded_and_money_is_rounded_differently() {
        assert_eq!(conversion_for(0x4), Some(Conversion::Rounded));
        assert_eq!(conversion_for(DOUBLE), Some(Conversion::Rounded));
        assert_eq!(conversion_for(0x7), Some(Conversion::Rounded));
        assert_eq!(conversion_for(0x6), Some(Conversion::RoundedAsMoney));
        assert_ne!(Conversion::Rounded, Conversion::RoundedAsMoney);
    }

    #[test]
    fn everything_rounded_or_widened_from_further_out_is_range_checked() {
        for row in READ_AS_INTEGER.iter().chain(ALSO_READ.iter()) {
            let needs_checking = matches!(
                row.conversion,
                Conversion::Rounded | Conversion::RoundedAsMoney | Conversion::RefusedWhenTooLarge
            ) || row.code == 0x14;

            assert_eq!(row.range_checked, needs_checking, "{:#x}", row.code);
        }
    }

    #[test]
    fn an_unsigned_narrow_value_above_the_signed_limit_is_refused_outright() {
        // While the flattening in the same unit makes it a floating value.
        assert_eq!(conversion_for(0x13), Some(Conversion::RefusedWhenTooLarge));
        assert_eq!(
            crate::variant_arithmetic::flattened_code(0x13, true, true, false),
            Some(DOUBLE)
        );
    }

    #[test]
    fn all_three_kinds_of_string_are_parsed() {
        for code in [0x8u16, 0x100, 0x101, 0x102] {
            assert_eq!(conversion_for(code), Some(Conversion::Parsed), "{code:#x}");
        }
    }

    #[test]
    fn both_interfaces_are_asked_the_same_way() {
        // Matching that they are stored the same way.
        assert_eq!(conversion_for(0x9), Some(Conversion::AskedOfAnInterface));
        assert_eq!(conversion_for(0xD), Some(Conversion::AskedOfAnInterface));
    }

    #[test]
    fn a_cell_holding_a_cell_is_followed_by_calling_the_reader_again() {
        assert_eq!(conversion_for(0xC), Some(Conversion::Followed));
    }

    #[test]
    fn a_kind_the_reader_does_not_know_answers_nothing_here() {
        assert_eq!(conversion_for(0xE), None);
        assert_eq!(conversion_for(0x800), None);
    }

    #[test]
    fn the_pointing_half_is_shorter_than_the_direct_one() {
        assert!(READ_BY_REFERENCE.len() < READ_AS_INTEGER.len() + ALSO_READ.len());
    }

    #[test]
    fn seven_kinds_are_handled_directly_but_not_through_a_pointer() {
        // So the same value read the two ways takes different routes.
        assert_eq!(
            missing_from_the_pointing_half(),
            [0x0, 0x1, 0x9, 0xD, 0x100, 0x101, 0x102]
        );
    }

    #[test]
    fn a_custom_handler_is_offered_the_kind_only_when_the_cell_holds_it_outright() {
        assert!(tries_a_custom_handler(false));
        assert!(!tries_a_custom_handler(true));
    }

    #[test]
    fn only_the_pointing_bit_is_taken_off_before_the_second_decision() {
        assert_eq!(WITHOUT_THE_POINTING_BIT, !BY_REFERENCE);
        // So a cell holding many values by reference keeps the bit that says
        // so, and then matches nothing.
        assert_eq!((0x2000 | BY_REFERENCE) & WITHOUT_THE_POINTING_BIT, 0x2000);
    }

    #[test]
    fn the_unsigned_wide_reader_handles_seven_kinds_itself() {
        assert_eq!(UNSIGNED_WIDE_READS_ITSELF.len(), 7);
        assert!(UNSIGNED_WIDE_READS_ITSELF.contains(&0x15));
    }

    #[test]
    fn it_cannot_reach_the_top_of_its_own_range_for_anything_else() {
        // Read as signed first, and refused there before this reader sees it.
        assert!(reaches_its_whole_range(0x15));
        assert!(reaches_its_whole_range(BY_REFERENCE | 0x15));
        assert!(!reaches_its_whole_range(DOUBLE));
        assert!(!reaches_its_whole_range(0x14));
    }

    #[test]
    fn five_of_the_six_readers_name_the_width_they_answer() {
        assert_eq!(
            REPORTED_TARGETS
                .iter()
                .filter(|(_, said, answers)| said == answers)
                .count(),
            5
        );
    }

    #[test]
    fn the_unsigned_wide_one_names_the_unsigned_narrow_width_instead() {
        // Only visible by laying the six side by side.
        assert_eq!(misreport_their_target(), [0x0046_3A50]);
        let (_, said, answers) = REPORTED_TARGETS[2];
        assert_eq!(said, 0x13);
        assert_eq!(answers, 0x15);
    }

    #[test]
    fn every_reader_is_listed_once_and_answers_a_distinct_width() {
        let mut answers: Vec<u16> = REPORTED_TARGETS
            .iter()
            .map(|(_, _, answers)| *answers)
            .collect();
        let before = answers.len();
        answers.sort_unstable();
        answers.dedup();

        assert_eq!(answers.len(), before);
    }

    #[test]
    fn a_status_of_zero_is_the_only_one_that_means_nothing_went_wrong() {
        assert!(!status_means_failure(0));
        assert!(status_means_failure(1));
        assert!(status_means_failure(-1));
    }

    #[test]
    fn the_two_failures_are_raised_from_different_places() {
        assert_ne!(
            raised_at(Failure::OperationNotPossible),
            raised_at(Failure::NoHandlerForTheKind)
        );
    }

    #[test]
    fn the_custom_range_is_a_closed_one() {
        let registered = vec![Some(0x1000u32); 0x700];

        assert_eq!(
            find_handler(FIRST_CUSTOM_KIND, &registered, 0, true),
            Lookup::Found
        );
        assert_eq!(
            find_handler(LAST_CUSTOM_KIND, &registered, 0, true),
            Lookup::Found
        );
        assert_eq!(
            find_handler(FIRST_CUSTOM_KIND - 1, &registered, 0, true),
            Lookup::RefusedOutright
        );
        assert_eq!(
            find_handler(LAST_CUSTOM_KIND + 1, &registered, 0, true),
            Lookup::RefusedOutright
        );
    }

    #[test]
    fn a_kind_outside_the_range_is_refused_before_the_lock_is_taken() {
        // So the registry says no in two ways at very different prices.
        let registered: Vec<Option<u32>> = Vec::new();

        assert_eq!(
            find_handler(0x50, &registered, 0, true),
            Lookup::RefusedOutright
        );
        assert_eq!(
            find_handler(0x200, &registered, 0, true),
            Lookup::LookedForAndMissing
        );
    }

    #[test]
    fn a_slot_holding_the_unusable_value_counts_as_empty() {
        // A registered-but-unusable state, distinct from unregistered.
        let mut registered = vec![None; 0x700];
        registered[0] = Some(0xDEAD);

        assert_eq!(
            find_handler(FIRST_CUSTOM_KIND, &registered, 0xDEAD, true),
            Lookup::LookedForAndMissing
        );
        assert_eq!(
            find_handler(FIRST_CUSTOM_KIND, &registered, 0x1, true),
            Lookup::Found
        );
    }

    #[test]
    fn nothing_is_found_while_the_table_has_not_been_made() {
        let registered = vec![Some(0x1000u32); 0x700];

        assert_eq!(
            find_handler(0x200, &registered, 0, false),
            Lookup::RefusedOutright
        );
    }

    #[test]
    fn a_kind_past_the_end_of_a_short_table_is_simply_missing() {
        let registered = vec![Some(0x1000u32); 4];

        assert_eq!(find_handler(0x103, &registered, 0, true), Lookup::Found);
        assert_eq!(
            find_handler(0x104, &registered, 0, true),
            Lookup::LookedForAndMissing
        );
    }

    #[test]
    fn storing_the_narrower_string_never_leaves_that_kind_in_the_cell() {
        assert!(narrow_text_goes_through_a_temporary());
        assert_eq!(
            crate::variant_arithmetic::flattened_code(0x102, true, false, false),
            Some(0x8)
        );
    }

    #[test]
    fn the_third_kind_of_text_costs_two_full_cell_copies() {
        assert_eq!(FOREIGN_TEXT_CELL_OPERATIONS, 4);
    }

    #[test]
    fn the_plain_whole_number_is_the_one_kind_taken_as_it_stands() {
        let as_it_stands: Vec<u16> = READ_AS_INTEGER
            .iter()
            .filter(|row| row.conversion == Conversion::AsItStands)
            .map(|row| row.code)
            .collect();

        assert!(as_it_stands.contains(&INTEGER));
        // And the wide one, which is taken as it stands but checked first.
        assert_eq!(as_it_stands, [0x3, 0x14]);
    }
}

mod conversion_tests {
    use super::*;

    #[test]
    fn every_conversion_through_the_platform_uses_the_users_own_locale() {
        // So the same file read on two machines need not give the same
        // numbers.
        assert_eq!(CONVERSION_LOCALE, 0x400);
    }

    #[test]
    fn a_text_the_platform_reads_is_not_tried_again() {
        assert_eq!(text_attempts(0), [TextAttempt::ThePlatform]);
    }

    #[test]
    fn a_text_it_does_not_recognise_gets_two_more_attempts() {
        assert_eq!(
            text_attempts(TEXT_NOT_A_NUMBER),
            [
                TextAttempt::ThePlatform,
                TextAttempt::ItsOwnNumberParse,
                TextAttempt::ItsOwnBooleanParse,
            ]
        );
    }

    #[test]
    fn any_other_failure_raises_at_once() {
        for status in [1, -1, i32::from_le_bytes(0x8000_4005u32.to_le_bytes())] {
            assert_eq!(
                text_attempts(status),
                [TextAttempt::ThePlatform],
                "{status}"
            );
        }
    }

    #[test]
    fn so_the_word_for_truth_written_out_reads_as_a_number() {
        assert!(text_attempts(TEXT_NOT_A_NUMBER).contains(&TextAttempt::ItsOwnBooleanParse));
    }

    #[test]
    fn and_it_reads_as_a_different_number_from_a_boolean_that_was_stored() {
        // Every bit set when stored, a single byte when parsed.
        assert_eq!(TRUE_FROM_TEXT, 1);
        assert_ne!(
            u32::from(crate::variant_value::TRUE_AS_STORED),
            TRUE_FROM_TEXT
        );
    }

    #[test]
    fn a_value_too_large_is_refused_against_the_caller() {
        assert_eq!(RANGE_ERROR, 4);
        assert!(refused_at_the_callers_address());
    }

    #[test]
    fn money_is_rounded_to_the_nearest_and_to_the_even_one_on_a_tie() {
        assert_eq!(round_money(25_000, RoundingMode::Nearest), 2);
        assert_eq!(round_money(35_000, RoundingMode::Nearest), 4);
        assert_eq!(round_money(14_000, RoundingMode::Nearest), 1);
        assert_eq!(round_money(16_000, RoundingMode::Nearest), 2);
    }

    #[test]
    fn a_positive_value_below_one_rounds_to_zero_when_it_should_round_to_one() {
        // The recovered boundary: the downward branch is taken whenever the
        // whole part is less than one rather than less than zero.
        assert_eq!(round_money(6_000, RoundingMode::Nearest), 0);
        assert_eq!(round_money(9_999, RoundingMode::Nearest), 0);
        assert!(rounds_the_wrong_way(6_000));
    }

    #[test]
    fn its_negative_counterpart_rounds_correctly() {
        // So the fault is not symmetric, which is what says it is a boundary
        // and not a convention.
        assert_eq!(round_money(-6_000, RoundingMode::Nearest), -1);
        assert!(!rounds_the_wrong_way(-6_000));
    }

    #[test]
    fn a_value_below_a_half_rounds_to_zero_either_way_and_is_right_to() {
        assert_eq!(round_money(4_000, RoundingMode::Nearest), 0);
        assert_eq!(round_money(-4_000, RoundingMode::Nearest), 0);
        assert!(!rounds_the_wrong_way(4_000));
        assert!(!rounds_the_wrong_way(-4_000));
    }

    #[test]
    fn only_values_below_one_are_rounded_the_wrong_way() {
        for scaled in [
            15_000i64, 25_000, 60_000, 123_456, -60_000, 0, 1, 5_000, 4_000,
        ] {
            assert!(!rounds_the_wrong_way(scaled), "{scaled}");
        }
        // Above a half and below one, and nowhere else.
        for scaled in [5_001i64, 6_000, 7_500, 9_999] {
            assert!(rounds_the_wrong_way(scaled), "{scaled}");
        }
    }

    #[test]
    fn rounding_asks_the_processor_which_way_it_is_set() {
        // So a money result depends on state the caller did not pass in.
        assert_eq!(round_money(14_000, RoundingMode::Nearest), 1);
        assert_eq!(round_money(14_000, RoundingMode::TowardPositive), 2);
    }

    #[test]
    fn rounding_downward_carries_only_a_negative_remainder() {
        assert_eq!(round_money(-6_000, RoundingMode::TowardNegative), -1);
        assert_eq!(round_money(6_000, RoundingMode::TowardNegative), 0);
    }

    #[test]
    fn rounding_toward_zero_is_never_tested_for_and_is_right_anyway() {
        // The truncating division that opened the routine is left standing.
        for scaled in [6_000i64, -6_000, 19_999, -19_999] {
            assert_eq!(
                round_money(scaled, RoundingMode::TowardZero),
                scaled / MONEY_SCALE,
                "{scaled}"
            );
        }
    }

    #[test]
    fn rounding_upward_does_not_reach_a_whole_part_of_zero_either() {
        // The same boundary seen from the other mode: upward sits in the
        // branch a whole part of zero never enters, so it cannot carry there
        // either.
        assert_eq!(round_money(6_000, RoundingMode::TowardPositive), 0);
        assert_eq!(round_money(9_999, RoundingMode::TowardPositive), 0);
        // And it carries perfectly well once the whole part is one or more.
        assert_eq!(round_money(14_000, RoundingMode::TowardPositive), 2);
    }

    #[test]
    fn both_interfaces_are_asked_of_the_platform() {
        assert_eq!(asked_of(0x9), Some(AskedOf::ThePlatform));
        assert_eq!(asked_of(0xD), Some(AskedOf::ThePlatform));
    }

    #[test]
    fn the_third_kind_of_text_is_asked_of_an_installed_routine() {
        assert_eq!(asked_of(0x101), Some(AskedOf::AnInstalledRoutine));
        assert!(reads_the_result_again());
    }

    #[test]
    fn a_custom_kind_is_asked_of_whatever_registered_for_it() {
        assert_eq!(asked_of(0x200), Some(AskedOf::ARegisteredHandler));
        assert_eq!(
            asked_of(LAST_CUSTOM_KIND),
            Some(AskedOf::ARegisteredHandler)
        );
    }

    #[test]
    fn an_ordinary_kind_is_asked_of_nobody() {
        assert_eq!(asked_of(crate::variant_value::INTEGER), None);
        assert_eq!(asked_of(crate::variant_value::DOUBLE), None);
        assert_eq!(asked_of(0x800), None);
    }

    #[test]
    fn the_narrower_and_wider_strings_are_not_asked_of_anyone() {
        // They are parsed here, which is why they have a path of their own.
        assert_eq!(asked_of(0x100), Some(AskedOf::ARegisteredHandler));
        assert_eq!(conversion_for(0x100), Some(Conversion::Parsed));
        assert_eq!(conversion_for(0x102), Some(Conversion::Parsed));
    }
}

mod matrix_tests {
    use super::*;

    const EVERY_TARGET: [Target; 6] = [
        Target::Integer32,
        Target::Integer64,
        Target::Unsigned64,
        Target::Floating,
        Target::Date,
        Target::Money,
    ];

    #[test]
    fn five_of_the_six_readers_handle_an_identical_set_of_kinds() {
        let template = kinds_handled(Target::Integer32);

        assert_eq!(template.len(), 22);
        for target in [
            Target::Integer64,
            Target::Floating,
            Target::Date,
            Target::Money,
        ] {
            assert_eq!(kinds_handled(target), template, "{target:?}");
        }
    }

    #[test]
    fn the_sixth_was_not_written_from_the_template() {
        let handled = kinds_handled(Target::Unsigned64);

        assert_eq!(handled.len(), 7);
        assert!(handled.len() < kinds_handled(Target::Integer32).len());
    }

    #[test]
    fn no_pair_of_reader_and_kind_appears_twice() {
        let mut pairs: Vec<(Target, u16)> = CONVERSIONS
            .iter()
            .map(|held| (held.target, held.code))
            .collect();
        let before = pairs.len();
        pairs.sort_unstable();
        pairs.dedup();

        assert_eq!(pairs.len(), before);
    }

    #[test]
    fn every_reader_answers_zero_for_an_empty_cell_and_says_nothing() {
        for target in EVERY_TARGET {
            assert_eq!(
                treatment(target, 0x0).map(|held| held.how),
                Some(How::Zero),
                "{target:?}"
            );
        }
    }

    #[test]
    fn and_every_one_answers_zero_for_a_null_cell_unless_a_global_says_otherwise() {
        for target in EVERY_TARGET {
            assert_eq!(
                treatment(target, 0x1).map(|held| held.how),
                Some(How::ZeroOrRaised),
                "{target:?}"
            );
        }
    }

    #[test]
    fn only_the_narrow_signed_reader_checks_what_it_answers() {
        assert_eq!(readers_that_check(), [Target::Integer32]);
    }

    #[test]
    fn the_wide_signed_reader_answers_everything_the_narrow_one_refuses() {
        for code in [0x4u16, 0x5, 0x6, 0x7, 0x13, 0x14, 0x15] {
            let narrow = treatment(Target::Integer32, code).expect("handled");
            let wide = treatment(Target::Integer64, code).expect("handled");

            assert!(narrow.range_checked, "{code:#x}");
            assert!(!wide.range_checked, "{code:#x}");
        }
    }

    #[test]
    fn which_is_the_same_split_the_arithmetic_makes_on_its_own() {
        // A decision taken twice rather than an oversight taken once.
        assert!(crate::variant_arithmetic::notices_overflow(
            crate::variant_arithmetic::Width::Integer32
        ));
        assert!(!crate::variant_arithmetic::notices_overflow(
            crate::variant_arithmetic::Width::Integer64
        ));
        assert_eq!(readers_that_check(), [Target::Integer32]);
    }

    #[test]
    fn three_readers_correct_a_wide_unsigned_value_for_its_sign() {
        assert!(corrects_a_wide_unsigned_value(Target::Floating));
        assert!(corrects_a_wide_unsigned_value(Target::Date));
        assert!(corrects_a_wide_unsigned_value(Target::Money));
    }

    #[test]
    fn the_wide_signed_one_reinterprets_the_bytes_instead() {
        // So a wide unsigned value above the signed limit comes back negative,
        // and nothing says so.
        assert!(!corrects_a_wide_unsigned_value(Target::Integer64));
        assert_eq!(
            treatment(Target::Integer64, 0x15).map(|held| held.how),
            Some(How::Reinterpreted)
        );
        assert!(
            !treatment(Target::Integer64, 0x15)
                .expect("handled")
                .range_checked
        );
    }

    #[test]
    fn the_narrow_one_refuses_it_rather_than_reinterpreting() {
        let held = treatment(Target::Integer32, 0x15).expect("handled");

        assert!(held.range_checked);
        assert_ne!(held.how, How::Reinterpreted);
    }

    #[test]
    fn a_date_and_a_floating_value_are_the_same_eight_bytes() {
        // Each reads the other as it stands, which is why date arithmetic can
        // store a floating result into a date cell.
        assert_eq!(
            treatment(Target::Floating, 0x7).map(|held| held.how),
            Some(How::AsItStands)
        );
        assert_eq!(
            treatment(Target::Date, 0x5).map(|held| held.how),
            Some(How::Asked)
        );
        assert_eq!(
            treatment(Target::Date, 0x7).map(|held| held.how),
            Some(How::AsItStands)
        );
    }

    #[test]
    fn money_is_unscaled_one_way_and_scaled_the_other() {
        assert_eq!(
            treatment(Target::Floating, 0x6).map(|held| held.how),
            Some(How::ScaledDown)
        );
        for code in [0x2u16, 0x3, 0xB, 0x10, 0x11, 0x12, 0x13] {
            assert_eq!(
                treatment(Target::Money, code).map(|held| held.how),
                Some(How::ScaledUp),
                "{code:#x}"
            );
        }
    }

    #[test]
    fn nothing_scaled_into_money_is_checked_first() {
        // The narrow kinds all fit once multiplied, which is why it is safe —
        // not because anything tested it.
        for held in CONVERSIONS.iter().filter(|held| held.how == How::ScaledUp) {
            assert!(!held.range_checked, "{:#x}", held.code);
        }
    }

    #[test]
    fn a_wide_whole_number_reaches_a_date_or_money_by_way_of_a_floating_value() {
        // So it stops being exact past fifty-three bits, while the floating
        // reader takes the same value directly.
        assert_eq!(
            treatment(Target::Date, 0x14).map(|held| held.how),
            Some(How::ThroughADouble)
        );
        assert_eq!(
            treatment(Target::Money, 0x14).map(|held| held.how),
            Some(How::ThroughADouble)
        );
        assert_eq!(
            treatment(Target::Floating, 0x14).map(|held| held.how),
            Some(How::Widened)
        );
    }

    #[test]
    fn the_narrow_reader_rounds_money_by_the_money_routine() {
        assert_eq!(
            treatment(Target::Integer32, 0x6).map(|held| held.how),
            Some(How::RoundedAsMoney)
        );
        assert_eq!(
            treatment(Target::Integer32, 0x5).map(|held| held.how),
            Some(How::Rounded)
        );
    }

    #[test]
    fn so_does_the_wide_one_and_it_is_the_defective_rounding_either_way() {
        assert_eq!(
            treatment(Target::Integer64, 0x6).map(|held| held.how),
            Some(How::RoundedAsMoney)
        );
        assert!(rounds_the_wrong_way(6_000));
    }

    #[test]
    fn the_three_kinds_of_string_are_read_by_two_routines_in_every_reader() {
        for target in [
            Target::Integer32,
            Target::Integer64,
            Target::Floating,
            Target::Date,
            Target::Money,
        ] {
            assert!(strings_share_a_route(target), "{target:?}");
        }
    }

    #[test]
    fn the_short_reader_reads_no_string_at_all() {
        for code in [0x8u16, 0x100, 0x101, 0x102] {
            assert_eq!(treatment(Target::Unsigned64, code), None, "{code:#x}");
        }
        assert!(!strings_share_a_route(Target::Unsigned64));
    }

    #[test]
    fn a_cell_holding_a_cell_is_followed_by_every_reader() {
        for target in [
            Target::Integer32,
            Target::Integer64,
            Target::Floating,
            Target::Date,
            Target::Money,
        ] {
            assert_eq!(
                treatment(target, 0xC).map(|held| held.how),
                Some(How::Followed),
                "{target:?}"
            );
        }
    }

    #[test]
    fn both_interfaces_are_handed_out_by_every_reader_that_knows_them() {
        for target in [
            Target::Integer32,
            Target::Integer64,
            Target::Floating,
            Target::Date,
            Target::Money,
        ] {
            assert_eq!(
                treatment(target, 0x9).map(|held| held.how),
                Some(How::Asked),
                "{target:?}"
            );
            assert_eq!(
                treatment(target, 0xD).map(|held| held.how),
                Some(How::Asked),
                "{target:?}"
            );
        }
    }

    #[test]
    fn the_date_and_money_readers_hand_out_the_scaled_kinds_as_well() {
        // Which the other readers do inline, so the same relationship is
        // implemented two ways in one unit.
        for code in [0x4u16, 0x5] {
            assert_eq!(
                treatment(Target::Date, code).map(|held| held.how),
                Some(How::Asked),
                "{code:#x}"
            );
        }
        assert_eq!(
            treatment(Target::Floating, 0x4).map(|held| held.how),
            Some(How::Widened)
        );
    }

    #[test]
    fn the_matrix_agrees_with_the_narrow_reader_recovered_on_its_own() {
        // The first reading of the narrow reader was written out by hand; this
        // one came out of the family. They have to say the same thing.
        for row in READ_AS_INTEGER.iter().chain(ALSO_READ.iter()) {
            let held = treatment(Target::Integer32, row.code)
                .unwrap_or_else(|| panic!("{:#x} is in the matrix", row.code));

            assert_eq!(held.range_checked, row.range_checked, "{:#x}", row.code);
        }
    }
}

mod helper_tests {
    use super::*;

    #[test]
    fn no_helper_is_listed_twice() {
        let mut routines: Vec<u32> = HELPERS.iter().map(|helper| helper.routine).collect();
        let before = routines.len();
        routines.sort_unstable();
        routines.dedup();

        assert_eq!(routines.len(), before);
    }

    #[test]
    fn five_widths_are_reached_by_one_call_to_the_platform() {
        let one_call = helpers_taking(Route::OnePlatformCall);

        assert_eq!(one_call.len(), 5);
        let mut widths: Vec<u16> = one_call
            .iter()
            .map(|helper| helper.asks_for.expect("it asks"))
            .collect();
        widths.sort_unstable();

        assert_eq!(widths, PLATFORM_WIDTHS);
    }

    #[test]
    fn they_are_the_same_routine_with_one_number_changed() {
        let one_call = helpers_taking(Route::OnePlatformCall);
        for helper in &one_call {
            assert_eq!(helper.route, Route::OnePlatformCall);
            assert!(helper.asks_for.is_some());
        }
        // And no two of them ask for the same width.
        let mut widths: Vec<u16> = one_call
            .iter()
            .filter_map(|helper| helper.asks_for)
            .collect();
        let before = widths.len();
        widths.sort_unstable();
        widths.dedup();
        assert_eq!(widths.len(), before);
    }

    #[test]
    fn the_wide_signed_width_is_the_one_the_platform_cannot_be_asked_for() {
        assert!(!PLATFORM_WIDTHS.contains(&0x14));
        assert!(!PLATFORM_WIDTHS.contains(&0x15));
        assert!(!has_a_platform_code(0x14));
        assert!(!has_a_platform_code(0x15));
    }

    #[test]
    fn so_its_helper_takes_three_tries_and_is_the_only_one_that_does() {
        let three = helpers_taking(Route::ThreeTries);

        assert_eq!(three.len(), 1);
        assert_eq!(three[0].target, Target::Integer64);
        assert_eq!(three[0].asks_for, Some(0x3));
    }

    #[test]
    fn and_the_reader_that_most_needs_the_range_is_the_one_that_cannot_ask_for_it() {
        // A value between the two limits arrives through a floating value and
        // is rounded, so it is inexact past fifty-three bits.
        let three = helpers_taking(Route::ThreeTries);

        assert_eq!(three[0].target, Target::Integer64);
        assert!(!PLATFORM_WIDTHS.contains(&0x14));
    }

    #[test]
    fn the_wide_unsigned_reader_has_no_helper_of_any_kind() {
        // Consistent with it not being written from the template.
        assert!(helpers_for(Target::Unsigned64).is_empty());
        assert!(helpers_for(Target::Single).is_empty());
        assert!(helpers_for(Target::SmallInt).is_empty());
    }

    #[test]
    fn the_boolean_width_can_be_asked_of_the_platform_after_all() {
        // Which only finishing the family showed: the first four helpers found
        // made it look as though there were four widths.
        assert!(has_a_platform_code(0xB));
        assert_eq!(helpers_for(Target::Boolean).len(), 2);
    }

    #[test]
    fn every_width_written_from_the_template_handles_the_third_kind_of_text() {
        let installed = helpers_taking(Route::ThroughAnInstalledRoutine);

        assert_eq!(installed.len(), 6);
        for target in [
            Target::Integer32,
            Target::Integer64,
            Target::Floating,
            Target::Date,
            Target::Money,
        ] {
            assert!(
                installed.iter().any(|helper| helper.target == target),
                "{target:?}"
            );
        }
    }

    #[test]
    fn none_of_those_asks_the_platform_for_anything() {
        for helper in helpers_taking(Route::ThroughAnInstalledRoutine) {
            assert_eq!(helper.asks_for, None);
        }
    }

    #[test]
    fn only_a_date_and_money_are_reached_by_way_of_a_floating_value() {
        let by_double = helpers_taking(Route::ByWayOfAFloatingValue);

        assert_eq!(by_double.len(), 2);
        for helper in by_double {
            assert!(matches!(helper.target, Target::Date | Target::Money));
        }
    }

    #[test]
    fn which_is_what_the_matrix_says_about_a_wide_whole_number() {
        for target in [Target::Date, Target::Money] {
            assert_eq!(
                treatment(target, 0x14).map(|held| held.how),
                Some(How::ThroughADouble),
                "{target:?}"
            );
        }
    }

    #[test]
    fn a_status_of_zero_is_the_only_one_that_means_it_worked() {
        assert_eq!(outcome_of(0), Outcome::Converted);
        assert_ne!(outcome_of(1), Outcome::Converted);
        assert_ne!(outcome_of(-1), Outcome::Converted);
    }

    #[test]
    fn two_statuses_are_recognised_and_named() {
        assert_eq!(outcome_of(NOT_THAT_KIND), Outcome::NotThatKind);
        assert_eq!(outcome_of(DID_NOT_FIT), Outcome::DidNotFit);
        assert!(names_what_it_was_converting(NOT_THAT_KIND));
        assert!(names_what_it_was_converting(DID_NOT_FIT));
    }

    #[test]
    fn anything_else_is_raised_without_saying_what_was_being_converted() {
        assert_eq!(outcome_of(-42), Outcome::SomethingElse);
        assert!(!names_what_it_was_converting(-42));
        assert!(!names_what_it_was_converting(1));
    }

    #[test]
    fn the_status_the_text_parse_recovers_from_is_the_one_meaning_not_a_number() {
        // The same code, reached two ways: the text parse takes it as a cue to
        // try again, and the status check takes it as a refusal to report.
        assert_eq!(NOT_THAT_KIND, TEXT_NOT_A_NUMBER);
        assert_eq!(outcome_of(TEXT_NOT_A_NUMBER), Outcome::NotThatKind);
    }

    #[test]
    fn a_status_of_zero_says_nothing_needs_reporting() {
        assert!(!names_what_it_was_converting(0));
    }
}

mod parser_tests {
    use super::*;

    #[test]
    fn there_is_one_parser_for_each_width_written_from_the_template() {
        assert_eq!(TEXT_PARSERS.len(), 5);
        for target in [
            Target::Integer32,
            Target::Integer64,
            Target::Floating,
            Target::Date,
            Target::Money,
        ] {
            assert!(text_parser(target).is_some(), "{target:?}");
        }
    }

    #[test]
    fn the_short_reader_has_none() {
        assert!(text_parser(Target::Unsigned64).is_none());
    }

    #[test]
    fn no_two_parsers_take_the_same_steps() {
        // Which is the point: the same text is read differently by each.
        let chains: Vec<&[Step]> = TEXT_PARSERS.iter().map(|parser| parser.steps).collect();
        for (at, chain) in chains.iter().enumerate() {
            for (other, against) in chains.iter().enumerate() {
                if at != other {
                    assert_ne!(chain, against, "{at} {other}");
                }
            }
        }
    }

    #[test]
    fn two_of_the_five_accept_a_boolean_spelled_out_in_words() {
        assert_eq!(
            accept_a_spelled_out_boolean(),
            [Target::Integer32, Target::Integer64]
        );
    }

    #[test]
    fn so_the_same_text_is_a_number_for_one_width_and_an_error_for_another() {
        let accepting = accept_a_spelled_out_boolean();

        assert!(accepting.contains(&Target::Integer32));
        assert!(!accepting.contains(&Target::Floating));
        assert!(!accepting.contains(&Target::Date));
        assert!(!accepting.contains(&Target::Money));
    }

    #[test]
    fn four_of_the_five_ask_the_platform_before_trying_anything_of_their_own() {
        for target in [
            Target::Integer32,
            Target::Floating,
            Target::Date,
            Target::Money,
        ] {
            assert!(asks_the_platform_first(target), "{target:?}");
        }
    }

    #[test]
    fn the_wide_signed_one_tries_its_own_parse_first() {
        // Because the platform has no entry point for that width — the same
        // cause that gives it a three-step interface helper.
        let parser = text_parser(Target::Integer64).expect("it parses");

        assert_eq!(parser.steps.first(), Some(&Step::ItsOwnNumber));
        assert!(!asks_the_platform_first(Target::Integer64));
        assert!(!has_a_platform_code(0x14));
    }

    #[test]
    fn and_it_reaches_a_wide_value_through_a_floating_one_when_it_has_to() {
        let parser = text_parser(Target::Integer64).expect("it parses");

        assert!(parser.steps.contains(&Step::ThePlatformFloatingThenRound));
    }

    #[test]
    fn the_date_parser_falls_back_to_reading_the_text_as_a_number() {
        // Consistent with a date being the same eight bytes as a floating
        // value.
        let parser = text_parser(Target::Date).expect("it parses");

        assert_eq!(
            parser.steps,
            [Step::ThePlatform, Step::ItsOwnDate, Step::ItsOwnFloating]
        );
    }

    #[test]
    fn every_chain_starts_with_one_attempt_and_adds_fallbacks() {
        for parser in TEXT_PARSERS {
            assert!(!parser.steps.is_empty(), "{:#010X}", parser.routine);
            assert!(parser.steps.len() <= 4, "{:#010X}", parser.routine);
        }
    }

    #[test]
    fn the_program_own_parses_are_given_its_own_settings_and_not_the_platform_locale() {
        // Two different notions of locale inside one routine.
        for parser in TEXT_PARSERS {
            for step in parser.steps {
                let own = uses_its_own_settings(*step);
                let platform = matches!(
                    step,
                    Step::ThePlatform
                        | Step::ThePlatformNarrower
                        | Step::ThePlatformFloatingThenRound
                );
                assert_ne!(own, platform, "{step:?}");
            }
        }
        assert_eq!(CONVERSION_LOCALE, 0x400);
    }

    #[test]
    fn a_text_that_fails_every_step_is_reported_as_not_being_that_kind() {
        // Whatever actually went wrong.
        assert_eq!(REPORTED_WHEN_ALL_ELSE_FAILS, NOT_THAT_KIND);
        assert_eq!(
            outcome_of(REPORTED_WHEN_ALL_ELSE_FAILS),
            Outcome::NotThatKind
        );
    }

    #[test]
    fn a_value_that_did_not_fit_is_refused_by_a_class_of_its_own() {
        assert!(overflow_is_its_own_class());
        assert_ne!(NOT_THAT_KIND, DID_NOT_FIT);
        assert_eq!(outcome_of(DID_NOT_FIT), Outcome::DidNotFit);
    }

    #[test]
    fn the_parsers_agree_with_what_the_matrix_says_about_strings() {
        for parser in TEXT_PARSERS {
            assert_eq!(
                treatment(parser.target, 0x102).map(|held| held.how),
                Some(How::Parsed),
                "{:?}",
                parser.target
            );
        }
    }
}

mod further_tests {
    use super::*;

    #[test]
    fn the_boolean_reader_handles_every_kind_the_template_readers_do() {
        let handled: Vec<u16> = FURTHER_CONVERSIONS
            .iter()
            .filter(|held| held.target == Target::Boolean)
            .map(|held| held.code)
            .collect();

        assert_eq!(handled, kinds_handled(Target::Integer32));
    }

    #[test]
    fn it_reads_every_number_as_whether_it_is_zero() {
        for code in [0x2u16, 0x3, 0x4, 0x5, 0x6, 0x7, 0xB, 0x13, 0x14, 0x15] {
            assert_eq!(
                further_treatment(Target::Boolean, code).map(|held| held.how),
                Some(How::NotZero),
                "{code:#x}"
            );
        }
    }

    #[test]
    fn nothing_it_does_can_fail_and_nothing_it_does_is_checked() {
        assert!(!reading_can_fail(Target::Boolean));
        for held in FURTHER_CONVERSIONS
            .iter()
            .filter(|held| held.target == Target::Boolean)
        {
            assert!(!held.range_checked, "{:#x}", held.code);
        }
    }

    #[test]
    fn which_is_why_the_text_parsers_fall_back_to_it() {
        assert!(!accept_a_spelled_out_boolean().is_empty());
        assert!(!reading_can_fail(Target::Boolean));
    }

    #[test]
    fn the_single_precision_reader_handles_a_third_of_what_the_others_do() {
        let handled = FURTHER_CONVERSIONS
            .iter()
            .filter(|held| held.target == Target::Single)
            .count();

        assert_eq!(handled, 12);
        assert!(handled < 22);
    }

    #[test]
    fn it_reads_no_string_no_interface_and_no_cell_holding_a_cell() {
        for code in [0x8u16, 0x9, 0xC, 0xD, 0x100, 0x101, 0x102] {
            assert_eq!(further_treatment(Target::Single, code), None, "{code:#x}");
        }
    }

    #[test]
    fn nor_does_it_read_a_double_a_date_or_money() {
        // So the widths it cannot narrow without losing something are exactly
        // the ones it does not offer.
        for code in [0x5u16, 0x6, 0x7] {
            assert_eq!(further_treatment(Target::Single, code), None, "{code:#x}");
        }
    }

    #[test]
    fn the_small_whole_number_reader_handles_least_of_all() {
        let handled: Vec<u16> = FURTHER_CONVERSIONS
            .iter()
            .filter(|held| held.target == Target::SmallInt)
            .map(|held| held.code)
            .collect();

        assert_eq!(handled, [0x0, 0x1, 0x2, 0xB, 0x10, 0x11]);
    }

    #[test]
    fn coverage_follows_whether_the_conversion_can_fail_and_not_the_width() {
        let boolean = KINDS_EACH_READER_HANDLES
            .iter()
            .find(|(target, _)| *target == Target::Boolean)
            .map(|(_, count)| *count)
            .expect("listed");
        let single = KINDS_EACH_READER_HANDLES
            .iter()
            .find(|(target, _)| *target == Target::Single)
            .map(|(_, count)| *count)
            .expect("listed");

        // The narrowest target covers the most.
        assert!(boolean > single);
        assert!(!reading_can_fail(Target::Boolean));
        assert!(reading_can_fail(Target::Single));
    }

    #[test]
    fn every_reader_is_counted_once() {
        let mut targets: Vec<Target> = KINDS_EACH_READER_HANDLES
            .iter()
            .map(|(target, _)| *target)
            .collect();
        let before = targets.len();
        targets.sort_unstable();
        targets.dedup();

        assert_eq!(targets.len(), before);
        assert_eq!(before, 9);
    }

    #[test]
    fn the_five_template_readers_all_count_the_same() {
        for (target, count) in KINDS_EACH_READER_HANDLES {
            if matches!(
                target,
                Target::Integer32
                    | Target::Integer64
                    | Target::Floating
                    | Target::Date
                    | Target::Money
            ) {
                assert_eq!(count, 22, "{target:?}");
            }
        }
    }

    #[test]
    fn every_further_reader_answers_zero_for_empty_and_zero_or_a_refusal_for_null() {
        for target in [Target::Boolean, Target::Single, Target::SmallInt] {
            assert_eq!(
                further_treatment(target, 0x0).map(|held| held.how),
                Some(How::Zero),
                "{target:?}"
            );
            assert_eq!(
                further_treatment(target, 0x1).map(|held| held.how),
                Some(How::ZeroOrRaised),
                "{target:?}"
            );
        }
    }

    #[test]
    fn a_cell_is_set_to_nothing_known_by_emptying_it_first() {
        assert!(null_is_set_after_emptying());
    }

    #[test]
    fn every_width_the_conversion_knows_has_a_setter_of_its_own() {
        for (code, routine) in CONVERSION_SETTERS {
            assert!(
                crate::variant_value::SETTERS
                    .iter()
                    .any(|setter| setter.routine == routine && setter.code == code),
                "{code:#x}"
            );
        }
    }

    #[test]
    fn the_conversion_uses_the_setters_that_write_the_value_first() {
        // And the style sheet uses the other half of each duplicate pair — so
        // the two orders each have a caller and are not an accident.
        assert_eq!(
            crate::variant_value::disagree_about_order(),
            [0x5, 0x6, 0x7]
        );
        assert!(picks_the_value_first_twin());
        // And it never reaches for the code-first half of a pair.
        for (_, routine) in CONVERSION_SETTERS {
            assert_ne!(routine, 0x0046_8860);
            assert_ne!(routine, 0x0046_88A0);
            assert_ne!(routine, 0x0046_88E0);
        }
    }

    #[test]
    fn refusing_to_convert_a_null_to_nothing_names_a_kind_no_cell_can_hold() {
        assert_eq!(MADE_UP_SOURCE_KIND, 0xFFFF_0001);
        assert!(u16::try_from(MADE_UP_SOURCE_KIND).is_err());
    }

    #[test]
    fn only_an_array_of_cells_is_released_element_by_element() {
        assert!(releases_each_element(0xC));
        assert!(!releases_each_element(crate::variant_value::INTEGER));
        assert!(!releases_each_element(0x102));
    }

    #[test]
    fn mapping_an_array_always_gives_an_array_of_cells() {
        assert_eq!(MAPPED_ARRAYS_HOLD_CELLS, 0x200C);
        // The array bit, plus the code for a cell.
        assert_eq!(MAPPED_ARRAYS_HOLD_CELLS & 0x2000, 0x2000);
        assert_eq!(MAPPED_ARRAYS_HOLD_CELLS & 0xFFF, 0xC);
    }

    #[test]
    fn what_the_caller_had_survives_a_failure_to_allocate_the_new_array() {
        assert!(destination_survives_a_failed_allocation());
    }

    #[test]
    fn a_cell_that_is_not_an_array_is_refused_by_both_array_routines() {
        assert_ne!(NOT_AN_ARRAY, 0);
        assert_eq!(outcome_of(NOT_AN_ARRAY), Outcome::SomethingElse);
    }
}

mod wrapper_tests {
    use super::*;

    #[test]
    fn every_wrapper_reads_a_kind_that_holds_something() {
        for wrapper in STORE_WRAPPERS {
            assert!(
                crate::variant_value::owns_something(wrapper.kind),
                "{:#x}",
                wrapper.kind
            );
        }
    }

    #[test]
    fn each_hands_its_result_to_the_setter_for_that_kind() {
        for wrapper in STORE_WRAPPERS {
            assert!(
                crate::variant_value::SETTERS.iter().any(|setter| {
                    setter.routine == wrapper.setter && setter.code == wrapper.kind
                }),
                "{:#010X}",
                wrapper.routine
            );
        }
    }

    #[test]
    fn and_every_one_of_those_setters_takes_a_reference() {
        for wrapper in STORE_WRAPPERS {
            let setter = crate::variant_value::SETTERS
                .iter()
                .find(|setter| setter.routine == wrapper.setter)
                .expect("listed");

            assert!(setter.takes_a_reference, "{:#010X}", wrapper.routine);
        }
    }

    #[test]
    fn the_two_interface_kinds_are_the_ones_that_share_a_release() {
        assert_eq!(share_a_release(), [0x9, 0xD]);
    }

    #[test]
    fn which_agrees_with_them_being_stored_identically() {
        assert_eq!(
            share_a_release(),
            crate::variant_value::INTERFACE_CODES.to_vec()
        );
    }

    #[test]
    fn no_other_pair_of_wrappers_shares_anything() {
        let mut setters: Vec<u32> = STORE_WRAPPERS.iter().map(|w| w.setter).collect();
        let before = setters.len();
        setters.sort_unstable();
        setters.dedup();

        assert_eq!(setters.len(), before);
    }

    #[test]
    fn a_custom_conversion_asks_the_source_end_first() {
        assert_eq!(asked_first(), HandlerSlot::IntoThatWidth);
    }

    #[test]
    fn the_two_ends_are_asked_through_different_slots() {
        let slots: Vec<usize> = HANDLER_SLOTS.iter().map(|(_, at)| *at).collect();

        assert_eq!(slots, [0x38, 0x30]);
        assert_ne!(slots[0], slots[1]);
    }

    #[test]
    fn a_dimension_counts_the_span_between_its_bounds_inclusively() {
        assert_eq!(extent_of(0, 9), 10);
        assert_eq!(extent_of(1, 10), 10);
        assert_eq!(extent_of(5, 5), 1);
    }

    #[test]
    fn an_empty_dimension_is_written_with_its_upper_bound_below_its_lower() {
        assert_eq!(extent_of(0, -1), 0);
        assert_eq!(extent_of(1, 0), 0);
    }

    #[test]
    fn the_unit_has_five_refusals_and_each_is_its_own_class() {
        let mut places: Vec<u32> = REFUSALS.iter().map(|(at, _)| *at).collect();
        let before = places.len();
        places.sort_unstable();
        places.dedup();

        assert_eq!(places.len(), before);
        assert_eq!(before, 5);
    }

    #[test]
    fn the_two_the_status_check_reaches_are_among_them() {
        for place in [0x0046_0110u32, 0x0046_02F0] {
            assert!(REFUSALS.iter().any(|(at, _)| *at == place), "{place:#010X}");
        }
    }

    #[test]
    fn and_so_are_the_two_the_arithmetic_and_the_flattening_reach() {
        assert!(
            REFUSALS
                .iter()
                .any(|(at, _)| *at == raised_at(Failure::OperationNotPossible))
        );
        assert!(
            REFUSALS
                .iter()
                .any(|(at, _)| *at == raised_at(Failure::NoHandlerForTheKind))
        );
    }

    #[test]
    fn no_two_refusals_say_the_same_thing() {
        let mut said: Vec<&str> = REFUSALS.iter().map(|(_, text)| *text).collect();
        let before = said.len();
        said.sort_unstable();
        said.dedup();

        assert_eq!(said.len(), before);
    }
}
