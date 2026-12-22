use super::*;

#[test]
fn the_counts_are_what_the_tables_hold() {
    assert_eq!(EMPTY.len(), EMPTY_COUNT);
    assert_eq!(PAIRS.len(), PAIR_COUNT);
}

#[test]
fn both_tables_are_sorted_so_they_can_be_searched() {
    assert!(EMPTY.windows(2).all(|pair| pair[0] < pair[1]));
    assert!(
        PAIRS
            .windows(2)
            .all(|pair| pair[0].routine < pair[1].routine)
    );
}

#[test]
fn the_two_families_do_not_overlap() {
    for held in PAIRS.iter().take(300) {
        assert!(!does_nothing(held.routine), "{:#010X}", held.routine);
    }
}

#[test]
fn a_routine_that_does_nothing_can_be_recognised() {
    assert!(does_nothing(EMPTY[0]));
    assert!(!does_nothing(0));
    assert!(!does_nothing(0xFFFF_FFFF));
}

#[test]
fn a_pair_can_be_found_by_its_address() {
    let known = PAIRS[0].routine;

    assert!(pair_at(known).is_some());
    assert!(pair_at(0).is_none());
}

#[test]
fn there_are_many_routines_that_do_nothing_at_all() {
    // Which is a measure of how much of the program's shape is declared
    // rather than used.
    assert!(EMPTY.len() > PAIRS.len());
}

#[test]
fn no_pair_calls_itself() {
    for held in &PAIRS {
        assert_ne!(held.routine, held.first, "{:#010X}", held.routine);
        assert_ne!(held.routine, held.second, "{:#010X}", held.routine);
    }
}

#[test]
fn the_same_two_things_are_called_together_again_and_again() {
    let counted = combinations();

    assert!(counted[0].1 > 10, "{:?}", &counted[..3.min(counted.len())]);
    assert!(counted.len() < PAIRS.len());
}

#[test]
fn the_calls_are_concentrated_without_being_few() {
    // Four hundred and more distinct routines are called, but a handful
    // of them account for most of the calls.
    let called = everything_called();
    let busiest = combinations();

    assert!(called.len() > 100, "{} called", called.len());
    assert!(busiest[0].1 > 20, "{:?}", busiest[0]);
}

#[test]
fn most_of_what_is_called_is_called_only_once_or_twice() {
    let called = everything_called().len();
    let often = called_often(5).len();

    assert!(often * 10 < called, "{often} of {called}");
}

#[test]
fn but_what_is_called_often_turns_up_on_both_sides() {
    // So position in a pair follows where the thing sits in the frame, not
    // what is being released.
    let often = called_often(10);
    let either = called_on_either_side();
    let both = often.iter().filter(|held| either.contains(held)).count();

    assert!(both * 4 > often.len() * 3, "{both} of {}", often.len());
}

#[test]
fn and_the_ones_that_never_do_are_the_rarely_called_ones() {
    let either = called_on_either_side();
    let rare = everything_called()
        .into_iter()
        .filter(|held| !either.contains(held))
        .count();

    assert!(rare > either.len());
}

#[test]
fn some_pairs_call_one_thing_twice() {
    // Letting go of two things of one kind, at two places in the frame.
    assert!(!calls_one_thing_twice().is_empty());
}

#[test]
fn and_a_few_of_those_are_given_the_same_thing_both_times() {
    let twice = releases_one_thing_twice();

    assert!(twice.len() <= calls_one_thing_twice().len());
    for held in twice {
        assert_eq!(held.first, held.second);
        assert!(held.same_argument);
    }
}

#[test]
fn most_pairs_are_given_two_different_things() {
    let same = PAIRS.iter().filter(|held| held.same_argument).count();

    assert!(same * 2 < PAIRS.len(), "{same} of {}", PAIRS.len());
}

#[test]
fn none_of_these_is_already_spoken_for_by_another_sweep() {
    for held in PAIRS.iter().take(200) {
        assert!(crate::frame_pads::pad_at(held.routine).is_none());
        assert!(crate::frame_pads_many::pad_at(held.routine).is_none());
        assert!(crate::shim_routines::target_of(held.routine).is_none());
    }
}

#[test]
fn nor_is_any_of_the_empty_ones() {
    for routine in EMPTY.iter().take(200) {
        assert!(crate::frame_pads::pad_at(*routine).is_none());
        assert!(crate::trivial_routines::trivial_at(*routine).is_none());
    }
}
