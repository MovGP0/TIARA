use super::*;

#[test]
fn the_count_is_what_the_table_holds() {
    assert_eq!(GUARDED.len(), GUARDED_COUNT);
}

#[test]
fn the_table_is_sorted_so_it_can_be_searched() {
    assert!(
        GUARDED
            .windows(2)
            .all(|pair| pair[0].routine < pair[1].routine)
    );
}

#[test]
fn every_routine_calls_something_when_its_guard_lets_it_through() {
    // Unless everything it called went through a thunk with no recovered
    // function behind it, in which case nothing could be written down.
    for held in &GUARDED {
        if held.calls.is_empty() {
            assert!(held.through_a_thunk, "{:#010X}", held.routine);
        }
        assert!(held.calls.len() <= 6, "{:#010X}", held.routine);
    }
}

#[test]
fn every_recorded_call_is_a_function_that_was_recovered() {
    for held in &GUARDED {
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
    let thunked = GUARDED.iter().filter(|held| held.through_a_thunk).count();

    assert!(thunked > 0);
    assert!(thunked < GUARDED.len() / 4);
}

#[test]
fn a_routine_can_be_found_by_its_address() {
    let known = GUARDED[0].routine;

    assert!(guarded_at(known).is_some());
    assert!(guarded_at(0).is_none());
}

#[test]
fn most_of_them_call_exactly_one_thing() {
    let one = GUARDED.iter().filter(|held| held.calls.len() == 1).count();

    assert!(one * 2 > GUARDED.len(), "{one} of {}", GUARDED.len());
}

#[test]
fn every_kind_of_question_is_asked_by_at_least_one_routine() {
    for (_, seen) in questions() {
        assert!(seen > 0);
    }
}

#[test]
fn more_guards_ask_whether_something_is_there_than_compare_a_value() {
    // A program guarding this way is defending against absence rather than
    // against a wrong answer.
    let absence = guard_against_absence();
    let values = asking(Asks::IsThatValue).len() + asking(Asks::IsNotThatValue).len();

    assert!(absence > values, "{absence} against {values}");
}

#[test]
fn very_few_guards_join_two_tests_together() {
    let joined = asking(Asks::TwoTestsJoined).len();

    assert!(joined * 8 < GUARDED.len(), "{joined} of {}", GUARDED.len());
}

#[test]
fn and_fewer_still_compare_one_thing_with_another() {
    assert!(asking(Asks::AComparison).len() < asking(Asks::TwoTestsJoined).len());
}

#[test]
fn no_guard_here_tests_a_single_bit() {
    // Worth stating because the run time does test bits elsewhere — see
    // the value-cell mask. It is not how these routines ask their
    // question.
    assert_eq!(questions().len(), 6);
}

#[test]
fn a_handful_of_routines_are_called_by_many_of_these() {
    let busiest = callees(5);

    assert!(busiest[0].1 > 5, "{busiest:?}");
    assert!(busiest[0].1 >= busiest[4].1);
}

#[test]
fn none_of_these_is_already_spoken_for_by_another_sweep() {
    for held in GUARDED.iter().take(200) {
        assert!(crate::frame_pads::pad_at(held.routine).is_none());
        assert!(crate::shim_routines::target_of(held.routine).is_none());
        assert!(crate::straight_line_routines::sequence_of(held.routine).is_none());
        assert!(crate::stub_routines::pair_at(held.routine).is_none());
    }
}

#[test]
fn every_routine_is_listed_once() {
    let mut routines: Vec<u32> = GUARDED.iter().map(|held| held.routine).collect();
    let before = routines.len();
    routines.sort_unstable();
    routines.dedup();

    assert_eq!(routines.len(), before);
}
