use super::*;

#[test]
fn the_count_is_what_the_table_holds() {
    assert_eq!(SEQUENCES.len(), SEQUENCE_COUNT);
}

#[test]
fn the_table_is_sorted_so_it_can_be_searched() {
    assert!(
        SEQUENCES
            .windows(2)
            .all(|pair| pair[0].routine < pair[1].routine)
    );
}

#[test]
fn a_routine_can_be_found_by_its_address() {
    let known = SEQUENCES[0].routine;

    assert!(sequence_at(known).is_some());
    assert!(sequence_at(0).is_none());
}

#[test]
fn these_are_longer_than_the_ones_in_the_other_table() {
    let longest = SEQUENCES
        .iter()
        .map(|held| held.calls.len())
        .max()
        .expect("some");

    assert!(longest > 6);
}

#[test]
fn none_of_them_is_in_the_other_table() {
    for held in SEQUENCES.iter().take(300) {
        assert!(
            crate::straight_line_routines::sequence_of(held.routine).is_none(),
            "{:#010X}",
            held.routine
        );
    }
}

#[test]
fn many_of_them_do_nothing_but_let_things_go() {
    let apart = take_things_apart().len();

    assert!(
        apart > SEQUENCES.len() / 8,
        "{apart} of {}",
        SEQUENCES.len()
    );
}

#[test]
fn and_that_grows_with_how_many_calls_they_make() {
    // A routine making one call could be doing anything; one making many in
    // a row with no condition between them is almost always emptying
    // something.
    let few = share_taking_apart(2);
    let many = share_taking_apart(10);

    assert!(many > few, "{many} against {few}");
}

#[test]
fn the_releases_are_the_ones_recovered_earlier() {
    for call in RELEASES {
        assert!(is_a_release(call), "{call:#010X}");
    }
    assert!(!is_a_release(0));
}

#[test]
fn the_busiest_thing_they_call_lets_something_go() {
    let busiest = callees(1);

    assert!(is_a_release(busiest[0].0), "{:#010X}", busiest[0].0);
}

#[test]
fn a_routine_that_takes_things_apart_releases_everything_it_calls() {
    for held in take_things_apart().iter().take(50) {
        assert_eq!(releases_in(held), held.calls.len());
    }
}

#[test]
fn a_routine_with_no_recorded_call_calls_through_a_thunk() {
    // The only way a straight-line routine here records nothing is that
    // everything it called went through a thunk with no recovered function
    // behind it.
    for held in &SEQUENCES {
        if held.calls.is_empty() {
            assert!(held.through_a_thunk, "{:#010X}", held.routine);
        }
        assert!(held.calls.len() <= 12, "{:#010X}", held.routine);
    }
}

#[test]
fn every_recorded_call_is_a_function_that_was_recovered() {
    for held in &SEQUENCES {
        for call in held.calls {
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
    let thunked = SEQUENCES.iter().filter(|held| held.through_a_thunk).count();

    assert!(thunked > 0);
    assert!(thunked < SEQUENCES.len() / 4);
}

#[test]
fn the_share_of_a_length_nothing_has_is_nothing() {
    assert!((share_taking_apart(0) - 0.0).abs() < f64::EPSILON);
    assert!((share_taking_apart(99) - 0.0).abs() < f64::EPSILON);
}

#[test]
fn every_routine_is_listed_once() {
    let mut routines: Vec<u32> = SEQUENCES.iter().map(|held| held.routine).collect();
    let before = routines.len();
    routines.sort_unstable();
    routines.dedup();

    assert_eq!(routines.len(), before);
}
