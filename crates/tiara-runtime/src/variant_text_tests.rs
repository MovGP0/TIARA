use super::*;

const EVERY_KIND: [TextKind; 3] = [TextKind::Narrow, TextKind::Wide, TextKind::Other];

#[test]
fn there_are_three_sets_of_eleven() {
    assert_eq!(FORMATTERS.len(), 33);
    for builds in EVERY_KIND {
        assert_eq!(
            FORMATTERS
                .iter()
                .filter(|held| held.builds == builds)
                .count(),
            11,
            "{builds:?}"
        );
    }
}

#[test]
fn the_three_sets_are_laid_out_identically() {
    // Every role sits the same distance from its set's first routine in
    // all three sets — which is what one piece of source compiled three
    // times looks like.
    for role in roles_in_order() {
        let offsets: Vec<u32> = EVERY_KIND
            .iter()
            .map(|builds| formatter(*builds, role).expect("every set has it").offset)
            .collect();

        assert_eq!(offsets[0], offsets[1], "{role:?}");
        assert_eq!(offsets[1], offsets[2], "{role:?}");
    }
}

#[test]
fn and_every_routine_is_its_base_plus_that_offset() {
    for held in FORMATTERS {
        let base = SET_BASES
            .iter()
            .find(|(builds, _)| *builds == held.builds)
            .map(|(_, base)| *base)
            .expect("the set has a base");

        assert_eq!(held.routine, base + held.offset, "{:#010X}", held.routine);
    }
}

#[test]
fn no_routine_is_listed_twice() {
    let mut routines: Vec<u32> = FORMATTERS.iter().map(|held| held.routine).collect();
    let before = routines.len();
    routines.sort_unstable();
    routines.dedup();

    assert_eq!(routines.len(), before);
}

#[test]
fn every_set_covers_every_role_exactly_once() {
    for builds in EVERY_KIND {
        let mut roles: Vec<Role> = FORMATTERS
            .iter()
            .filter(|held| held.builds == builds)
            .map(|held| held.role)
            .collect();
        let before = roles.len();
        roles.sort_unstable();
        roles.dedup();

        assert_eq!(roles.len(), before, "{builds:?}");
        assert_eq!(roles, roles_in_order_sorted());
    }
}

fn roles_in_order_sorted() -> Vec<Role> {
    let mut roles = roles_in_order();
    roles.sort_unstable();
    roles
}

#[test]
fn a_whole_number_has_a_signed_and_an_unsigned_routine_in_every_set() {
    for builds in EVERY_KIND {
        assert!(
            formatter(builds, Role::SignedNumber).is_some(),
            "{builds:?}"
        );
        assert!(
            formatter(builds, Role::UnsignedNumber).is_some(),
            "{builds:?}"
        );
        assert_ne!(
            formatter(builds, Role::SignedNumber),
            formatter(builds, Role::UnsignedNumber)
        );
    }
}

#[test]
fn there_are_two_fall_throughs_and_they_differ_by_where_the_value_is() {
    for builds in EVERY_KIND {
        let held = formatter(builds, Role::HeldOutrightFallThrough).expect("listed");
        let pointing = formatter(builds, Role::PointingFallThrough).expect("listed");

        assert_ne!(held.routine, pointing.routine);
        // The pointing one is last in every set.
        assert!(pointing.offset > held.offset);
    }
}

#[test]
fn the_pointing_fall_through_is_the_last_routine_of_its_set() {
    for builds in EVERY_KIND {
        let last = FORMATTERS
            .iter()
            .filter(|held| held.builds == builds)
            .max_by_key(|held| held.offset)
            .expect("a set");

        assert_eq!(last.role, Role::PointingFallThrough, "{builds:?}");
    }
}

#[test]
fn a_small_number_is_looked_up_rather_than_written() {
    assert!(is_ready_made(0));
    assert!(is_ready_made(1));
    assert!(is_ready_made(255));
    assert!(is_ready_made(-128));
}

#[test]
fn and_anything_outside_that_range_reaches_a_routine() {
    assert!(!is_ready_made(256));
    assert!(!is_ready_made(-129));
    assert!(!is_ready_made(100_000));
}

#[test]
fn the_range_is_the_union_of_what_the_two_byte_kinds_hold() {
    // Which is why it is lopsided.
    assert_eq!(SMALLEST_CACHED, i32::from(i8::MIN));
    assert_eq!(LARGEST_CACHED, i32::from(u8::MAX));
    assert_eq!(
        usize::try_from(LARGEST_CACHED - SMALLEST_CACHED + 1).expect("a small table"),
        384
    );
}

#[test]
fn six_kinds_share_the_one_table() {
    assert_eq!(USE_READY_MADE.len(), 6);
    for code in USE_READY_MADE {
        assert!(tested_before_the_table(code).is_some(), "{code:#x}");
    }
}

#[test]
fn the_byte_kinds_are_not_tested_because_they_cannot_be_out_of_range() {
    assert_eq!(tested_before_the_table(0x10), Some((false, false)));
    assert_eq!(tested_before_the_table(0x11), Some((false, false)));
}

#[test]
fn the_unsigned_kinds_are_tested_only_at_the_top() {
    assert_eq!(tested_before_the_table(0x12), Some((false, true)));
    assert_eq!(tested_before_the_table(0x13), Some((false, true)));
}

#[test]
fn and_the_signed_ones_at_both_ends() {
    assert_eq!(tested_before_the_table(0x2), Some((true, true)));
    assert_eq!(tested_before_the_table(0x3), Some((true, true)));
}

#[test]
fn a_kind_that_does_not_use_the_table_is_not_listed() {
    assert_eq!(tested_before_the_table(0x5), None);
    assert_eq!(tested_before_the_table(0x102), None);
}

#[test]
fn which_words_a_boolean_is_written_with_is_chosen_by_a_global() {
    // So the program can be made to write a boolean more than one way, and
    // the choice is not the caller's.
    assert_ne!(boolean_word_at(0, true), boolean_word_at(1, true));
    assert_ne!(boolean_word_at(0, true), boolean_word_at(0, false));
}

#[test]
fn the_lookup_is_a_vocabulary_and_a_truth() {
    assert_eq!(boolean_word_at(0, false), BOOLEAN_WORDS);
    assert_eq!(boolean_word_at(0, true), BOOLEAN_WORDS + 8);
    assert_eq!(boolean_word_at(1, false), BOOLEAN_WORDS + 8);
}

#[test]
fn an_empty_cell_and_an_empty_string_print_the_same() {
    assert!(empty_prints_as_nothing());
}

#[test]
fn what_a_null_prints_as_is_settled_at_run_time() {
    assert!(null_prints_from_a_global());
}

#[test]
fn a_narrow_floating_value_is_written_at_the_wider_precision() {
    // So the text can carry digits the value never had.
    assert!(single_is_written_as_a_double());
    // And there is no routine of its own for it: it shares the floating
    // one.
    for builds in EVERY_KIND {
        assert!(formatter(builds, Role::Floating).is_some(), "{builds:?}");
    }
}

#[test]
fn the_set_bases_are_in_the_order_the_sets_sit_in_memory() {
    let bases: Vec<u32> = SET_BASES.iter().map(|(_, base)| *base).collect();
    let mut sorted = bases.clone();
    sorted.sort_unstable();

    assert_eq!(bases, sorted);
}

#[test]
fn the_sets_do_not_overlap() {
    let mut spans: Vec<(u32, u32)> = SET_BASES
        .iter()
        .map(|(builds, base)| {
            let last = FORMATTERS
                .iter()
                .filter(|held| held.builds == *builds)
                .map(|held| held.offset)
                .max()
                .expect("a set");
            (*base, base + last)
        })
        .collect();
    spans.sort_unstable();

    for pair in spans.windows(2) {
        assert!(pair[0].1 < pair[1].0, "{pair:?}");
    }
}
