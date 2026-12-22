use super::*;

#[test]
fn no_routine_lists_the_copy_that_was_ported_among_its_others() {
    for routine in DUPLICATED_ROUTINES {
        assert!(
            !routine.copies.contains(&routine.ported),
            "{:#X}",
            routine.ported
        );
    }
}

#[test]
fn no_address_appears_twice_anywhere() {
    let mut seen: Vec<u32> = Vec::new();
    for routine in DUPLICATED_ROUTINES {
        seen.push(routine.ported);
        seen.extend_from_slice(routine.copies);
    }
    let before = seen.len();
    seen.sort_unstable();
    seen.dedup();

    assert_eq!(seen.len(), before);
}

#[test]
fn every_routine_has_at_least_two_copies_and_names_where_it_went() {
    for routine in DUPLICATED_ROUTINES {
        assert!(routine.total_copies() >= 2, "{:#X}", routine.ported);
        assert!(routine.rust_path.contains("/src/"), "{:#X}", routine.ported);
    }
}

#[test]
fn a_routine_knows_which_addresses_are_its_own() {
    let routine = DUPLICATED_ROUTINES[0];

    assert!(routine.holds(routine.ported));
    assert!(routine.holds(routine.copies[0]));
    assert!(!routine.holds(0));
}

#[test]
fn the_largest_groups_are_templates_rather_than_repetition() {
    let largest = DUPLICATED_ROUTINES
        .into_iter()
        .map(DuplicatedRoutine::total_copies)
        .max()
        .unwrap_or(0);

    assert!(largest > 50);
}
