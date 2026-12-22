use super::*;

#[test]
fn the_count_is_what_the_table_holds() {
    assert_eq!(ITERATES.len(), ITERATES_COUNT);
}

#[test]
fn the_table_is_sorted_so_it_can_be_searched() {
    assert!(
        ITERATES
            .windows(2)
            .all(|pair| pair[0].routine < pair[1].routine)
    );
}

#[test]
fn a_routine_can_be_found_by_its_address() {
    let known = ITERATES[0].routine;

    assert!(iterates_at(known).is_some());
    assert!(iterates_at(0).is_none());
}

#[test]
fn every_routine_calls_something_somewhere() {
    for held in &ITERATES {
        assert!(
            !held.inside.is_empty() || !held.outside.is_empty(),
            "{:#010X}",
            held.routine
        );
    }
}

#[test]
fn the_commonest_loop_runs_its_body_before_asking_anything() {
    // So a reader cannot assume any of these bodies is skipped.
    assert_eq!(shapes()[0].0, Loop::UntilSomethingHolds);
}

#[test]
fn and_it_is_commoner_than_either_of_the_others() {
    let counted = shapes();

    assert!(counted[0].1 > counted[1].1);
    assert!(counted[0].1 > counted[2].1);
}

#[test]
fn all_three_shapes_are_used() {
    assert_eq!(shapes().len(), 3);
    for (shape, _) in shapes() {
        assert!(!shaped(shape).is_empty(), "{shape:?}");
    }
}

#[test]
fn some_loops_call_nothing_at_all_in_the_round() {
    // The work is arithmetic rather than calling out.
    assert!(!loops_that_call_nothing().is_empty());
}

#[test]
fn and_many_do_nothing_outside_the_round() {
    // No setting up and no finishing off, which is what a plain walk over
    // something looks like.
    let plain = all_the_work_is_in_the_round().len();

    assert!(plain > ITERATES.len() / 4, "{plain} of {}", ITERATES.len());
}

#[test]
fn but_no_routine_is_empty_on_both_counts() {
    for held in &ITERATES {
        assert!(!held.inside.is_empty() || !held.outside.is_empty());
    }
}

#[test]
fn a_minority_test_anything_inside_the_round() {
    let testing = ITERATES.iter().filter(|held| held.tests_inside).count();

    assert!(testing > 0);
    assert!(
        testing * 2 < ITERATES.len(),
        "{testing} of {}",
        ITERATES.len()
    );
}

#[test]
fn fewer_still_reach_for_what_they_call_each_round() {
    let reaching = ITERATES.iter().filter(|held| held.reaches_inside).count();
    let testing = ITERATES.iter().filter(|held| held.tests_inside).count();

    assert!(reaching < testing);
}

#[test]
fn a_few_routines_are_called_by_many_of_these_loops() {
    let busiest = called_each_round(5);

    assert!(busiest[0].1 > 5, "{busiest:?}");
}

#[test]
fn no_loop_body_is_long() {
    for held in &ITERATES {
        assert!(held.inside.len() <= 5, "{:#010X}", held.routine);
        assert!(held.outside.len() <= 5, "{:#010X}", held.routine);
    }
}

#[test]
fn none_of_these_is_already_spoken_for_by_another_sweep() {
    for held in ITERATES.iter().take(200) {
        assert!(crate::straight_line_routines::sequence_of(held.routine).is_none());
        assert!(crate::two_way_routines::choice_at(held.routine).is_none());
        assert!(crate::guarded_routines::guarded_at(held.routine).is_none());
    }
}

#[test]
fn every_routine_is_listed_once() {
    let mut routines: Vec<u32> = ITERATES.iter().map(|held| held.routine).collect();
    let before = routines.len();
    routines.sort_unstable();
    routines.dedup();

    assert_eq!(routines.len(), before);
}
