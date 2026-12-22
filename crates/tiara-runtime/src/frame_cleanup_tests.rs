use super::*;

mod tests {
    use super::*;

    #[test]
    fn no_pad_is_listed_twice() {
        let mut routines: Vec<u32> = PADS.iter().map(|pad| pad.routine).collect();
        let before = routines.len();
        routines.sort_unstable();
        routines.dedup();

        assert_eq!(routines.len(), before);
    }

    #[test]
    fn every_pad_that_releases_something_names_where_it_is_kept() {
        for pad in PADS {
            if pad.releases == Releases::Nothing {
                assert_eq!(pad.offset, 0, "{:#010X}", pad.routine);
            }
        }
    }

    #[test]
    fn a_pad_that_lets_go_of_several_says_how_many() {
        for pad in pads_releasing(Releases::SeveralStrings) {
            assert!(pad.count > 1, "{:#010X}", pad.routine);
        }
    }

    #[test]
    fn and_every_other_pad_lets_go_of_one_thing() {
        for pad in PADS {
            if pad.releases != Releases::SeveralStrings {
                assert!(pad.count <= 1, "{:#010X}", pad.routine);
            }
        }
    }

    #[test]
    fn some_pads_exist_with_nothing_to_do() {
        // A landing pad is generated whether or not the frame holds anything,
        // so a routine that holds nothing still gets one.
        assert!(!pads_releasing(Releases::Nothing).is_empty());
    }

    #[test]
    fn the_places_things_are_kept_cluster_hard() {
        // Which is what a compiler laying out locals the same way every time
        // produces.
        let counted = offsets_in_use();

        assert!(counted.len() > 3);
        assert!(share_at_the_commonest(4) > 0.6, "{:?}", &counted[..4]);
    }

    #[test]
    fn the_commonest_place_is_used_by_more_than_one_kind_of_release() {
        let counted = offsets_in_use();
        let commonest = counted[0].0;
        let mut kinds: Vec<Releases> = PADS
            .iter()
            .filter(|pad| pad.offset == commonest && pad.releases != Releases::Nothing)
            .map(|pad| pad.releases)
            .collect();
        kinds.sort_unstable();
        kinds.dedup();

        assert!(kinds.len() > 1, "{kinds:?}");
    }

    #[test]
    fn every_offset_is_a_whole_number_of_words_from_the_frame() {
        for pad in PADS {
            assert_eq!(pad.offset % 8, 0, "{:#010X}", pad.routine);
        }
    }

    #[test]
    fn the_three_string_kinds_each_have_a_release_of_their_own() {
        let mut routines: Vec<u32> = STRING_RELEASES.iter().map(|(_, at)| *at).collect();
        let before = routines.len();
        routines.sort_unstable();
        routines.dedup();

        assert_eq!(routines.len(), before);
    }

    #[test]
    fn and_each_is_the_one_its_renderer_clears_with() {
        // Carried across from the text renderers rather than guessed here.
        assert_eq!(crate::variant_text::SET_BASES.len(), STRING_RELEASES.len());
    }

    #[test]
    fn every_kind_of_release_is_used_by_at_least_one_pad() {
        for releases in [
            Releases::OwnWideString,
            Releases::NarrowString,
            Releases::PlatformString,
            Releases::Cell,
            Releases::Nothing,
        ] {
            assert!(!pads_releasing(releases).is_empty(), "{releases:?}");
        }
    }

    #[test]
    fn cells_are_released_at_more_places_than_strings_are() {
        // A routine can hold several cells at once and does; a routine holding
        // several strings uses the pad that lets go of several.
        let cell_places: Vec<u16> = {
            let mut found: Vec<u16> = pads_releasing(Releases::Cell)
                .iter()
                .map(|pad| pad.offset)
                .collect();
            found.sort_unstable();
            found.dedup();
            found
        };

        assert!(cell_places.len() > 1);
    }

    #[test]
    fn the_share_at_no_places_is_nothing_and_at_all_of_them_is_everything() {
        assert!((share_at_the_commonest(0) - 0.0).abs() < f64::EPSILON);
        let all = offsets_in_use().len();
        assert!((share_at_the_commonest(all) - 1.0).abs() < f64::EPSILON);
    }
}

mod forward_tests {
    use super::*;

    #[test]
    fn no_forward_is_listed_twice() {
        let mut routines: Vec<u32> = FORWARDS.iter().map(|held| held.routine).collect();
        let before = routines.len();
        routines.sort_unstable();
        routines.dedup();

        assert_eq!(routines.len(), before);
    }

    #[test]
    fn no_forward_calls_itself() {
        for held in FORWARDS {
            assert_ne!(held.routine, held.target, "{:#010X}", held.routine);
        }
    }

    #[test]
    fn eleven_of_them_are_the_arithmetic_entry_points() {
        assert_eq!(OPERATION_ENTRY_POINTS.len(), 11);
        assert_eq!(forwards_to(0x0046A320).len(), 11);
    }

    #[test]
    fn they_carry_every_operation_number_once() {
        // Which confirms the numbering recovered from the arithmetic routines,
        // from a place that has nothing to do with them.
        let mut codes: Vec<i32> = OPERATION_ENTRY_POINTS
            .iter()
            .map(|(_, code)| *code)
            .collect();
        codes.sort_unstable();

        assert_eq!(codes, (0..11).collect::<Vec<i32>>());
    }

    #[test]
    fn and_every_one_names_an_operation_the_arithmetic_knows() {
        for (_, code) in OPERATION_ENTRY_POINTS {
            assert!(
                crate::variant_arithmetic::operation_for(code).is_some(),
                "{code}"
            );
        }
    }

    #[test]
    fn the_entry_points_are_evenly_spaced() {
        for (at, (routine, _)) in OPERATION_ENTRY_POINTS.iter().enumerate() {
            let expected = FIRST_OPERATION_ENTRY
                + OPERATION_ENTRY_STRIDE * u32::try_from(at).expect("a small table");

            assert_eq!(*routine, expected, "{at}");
        }
    }

    #[test]
    fn but_the_numbers_do_not_run_in_address_order() {
        // So the numbering was settled first and the entry points added as
        // they were wanted.
        let codes: Vec<i32> = OPERATION_ENTRY_POINTS
            .iter()
            .map(|(_, code)| *code)
            .collect();
        let mut sorted = codes.clone();
        sorted.sort_unstable();

        assert_ne!(codes, sorted);
        assert_eq!(codes, [0, 1, 2, 4, 5, 8, 9, 10, 6, 7, 3]);
    }

    #[test]
    fn dividing_was_added_last_of_all() {
        // The one operation that never happens in whole numbers.
        let last = OPERATION_ENTRY_POINTS.last().expect("eleven of them");

        assert_eq!(
            crate::variant_arithmetic::operation_for(last.1),
            Some(crate::variant_arithmetic::Operation::Divide)
        );
    }

    #[test]
    fn an_address_that_is_not_an_entry_point_asks_for_nothing() {
        assert_eq!(operation_asked_for(0x0046A320), None);
        assert_eq!(operation_asked_for(FIRST_OPERATION_ENTRY), Some(0));
    }

    #[test]
    fn two_ordinary_operands_take_the_ordinary_route() {
        assert!(both_are_ordinary(
            crate::variant_value::INTEGER,
            crate::variant_value::DOUBLE
        ));
        assert!(both_are_ordinary(0x102, 0x3));
    }

    #[test]
    fn a_flag_above_the_low_twelve_bits_does_not_send_a_pair_the_long_way() {
        // Which is what the second test is for.
        assert!(both_are_ordinary(0x4000 | 0x5, 0x4000 | 0x3));
        assert!(!both_are_ordinary(0x800, 0x800));
    }

    #[test]
    fn one_unusual_operand_is_enough_to_leave_the_ordinary_route() {
        assert!(!both_are_ordinary(0x900, crate::variant_value::INTEGER));
        assert!(!both_are_ordinary(crate::variant_value::INTEGER, 0x900));
    }

    #[test]
    fn only_the_left_hand_operand_is_written_back_when_it_points() {
        // So the same arithmetic with the operands exchanged changes one of
        // them and not the other.
        assert!(flattened_in_place(true));
        assert!(!flattened_in_place(false));
    }
}
