use super::*;

#[test]
fn the_count_is_what_the_table_holds() {
    assert_eq!(ASKING.len(), ASKING_COUNT);
}

#[test]
fn the_table_is_sorted_so_it_can_be_searched() {
    assert!(
        ASKING
            .windows(2)
            .all(|pair| pair[0].routine < pair[1].routine)
    );
}

#[test]
fn a_routine_can_be_found_by_its_address() {
    let known = ASKING[0].routine;

    assert!(asking_at(known).is_some());
    assert!(asking_at(0).is_none());
}

#[test]
fn every_routine_asks_at_least_two_questions() {
    for held in &ASKING {
        assert!(held.branches.len() >= 2, "{:#010X}", held.routine);
        assert!(held.branches.len() <= 5, "{:#010X}", held.routine);
    }
}

#[test]
fn over_half_of_them_are_constructors() {
    let built = constructors().len();

    assert!(built * 2 > ASKING.len(), "{built} of {}", ASKING.len());
}

#[test]
fn and_in_every_one_the_two_halves_sit_in_different_branches() {
    // Without a single exception: the flag that decides whether an
    // instance is made decides whether the finishing step is owed.
    for held in constructors() {
        assert!(halves_are_apart(held), "{:#010X}", held.routine);
    }
}

#[test]
fn a_routine_that_only_makes_an_instance_is_not_one() {
    assert!(
        !ASKING
            .iter()
            .filter(|held| !is_a_constructor(held))
            .any(|held| held
                .branches
                .iter()
                .any(|branch| branch.calls.contains(&MAKES_AN_INSTANCE))
                && held
                    .branches
                    .iter()
                    .any(|branch| branch.calls.contains(&AFTER_IT_IS_MADE)))
    );
}

#[test]
fn some_take_an_instance_apart_instead() {
    let taken = take_an_instance_apart();

    assert!(!taken.is_empty());
    assert!(taken.len() < constructors().len());
}

#[test]
fn the_three_run_time_routines_are_distinct() {
    assert_ne!(MAKES_AN_INSTANCE, AFTER_IT_IS_MADE);
    assert_ne!(MAKES_AN_INSTANCE, TAKES_IT_APART);
    assert_ne!(AFTER_IT_IS_MADE, TAKES_IT_APART);
}

#[test]
fn what_they_ask_is_overwhelmingly_whether_something_is_there() {
    assert_eq!(questions()[0].0, Asks::IsSomething);
    let counted = questions();
    let rest: usize = counted.iter().skip(1).map(|(_, seen)| *seen).sum();

    assert!(counted[0].1 * 2 > rest, "{} against {rest}", counted[0].1);
}

#[test]
fn a_branch_reached_because_everything_else_failed_asks_nothing() {
    let otherwise = ASKING
        .iter()
        .flat_map(|held| held.branches.iter())
        .filter(|branch| branch.asks == Asks::Otherwise)
        .count();

    assert!(otherwise > 0);
}

#[test]
fn some_branches_call_nothing_at_all() {
    let silent = ASKING
        .iter()
        .flat_map(|held| held.branches.iter())
        .filter(|branch| branch.calls.is_empty())
        .count();

    assert!(silent > 0);
}

#[test]
fn but_every_routine_calls_something_somewhere() {
    // Unless everything it called went through a thunk with no recovered
    // function behind it, in which case nothing could be written down.
    for held in &ASKING {
        assert!(
            held.branches.iter().any(|branch| !branch.calls.is_empty()) || held.through_a_thunk,
            "{:#010X}",
            held.routine
        );
    }
}

#[test]
fn every_recorded_call_is_a_function_that_was_recovered() {
    for held in &ASKING {
        for call in held.branches.iter().flat_map(|branch| branch.calls.iter()) {
            assert!(
                (0x0040_6DE0..=0x01D8_7790).contains(call),
                "{call:#010X} in {:#010X}",
                held.routine
            );
        }
    }
}

#[test]
fn some_of_them_call_through_a_thunk() {
    let thunked = ASKING.iter().filter(|held| held.through_a_thunk).count();

    assert!(thunked > 0);
    assert!(thunked < ASKING.len() / 4);
}

#[test]
fn none_of_these_is_already_spoken_for_by_another_sweep() {
    for held in ASKING.iter().take(200) {
        assert!(crate::two_way_routines::choice_at(held.routine).is_none());
        assert!(crate::guarded_routines::guarded_at(held.routine).is_none());
        assert!(crate::loop_routines::iterates_at(held.routine).is_none());
    }
}

#[test]
fn every_routine_is_listed_once() {
    let mut routines: Vec<u32> = ASKING.iter().map(|held| held.routine).collect();
    let before = routines.len();
    routines.sort_unstable();
    routines.dedup();

    assert_eq!(routines.len(), before);
}
