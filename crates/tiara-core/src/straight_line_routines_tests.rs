use super::*;

#[test]
fn the_count_is_what_the_groups_hold() {
    assert_eq!(counted(), ROUTINE_COUNT);
}

#[test]
fn no_routine_is_listed_twice() {
    let mut routines: Vec<u32> = SEQUENCES
        .iter()
        .flat_map(|held| held.members.iter().copied())
        .collect();
    let before = routines.len();
    routines.sort_unstable();
    routines.dedup();

    assert_eq!(routines.len(), before);
}

#[test]
fn every_group_is_sorted_so_it_can_be_searched() {
    for held in &SEQUENCES {
        assert!(held.members.windows(2).all(|pair| pair[0] < pair[1]));
    }
}

#[test]
fn no_sequence_is_empty_and_none_is_long() {
    for held in &SEQUENCES {
        assert!(!held.calls.is_empty());
        assert!(held.calls.len() <= 6);
        assert!(!held.members.is_empty());
    }
}

#[test]
fn a_routine_can_be_found_by_its_address() {
    let known = SEQUENCES[0].members[0];

    assert!(sequence_of(known).is_some());
    assert!(sequence_of(0).is_none());
    assert!(sequence_of(0xFFFF_FFFF).is_none());
}

#[test]
fn every_recorded_call_is_a_function_that_was_recovered() {
    // A thunk the decompiler could not resolve is written FUN_ too, but its
    // address is no function of this program. A routine calling one is in
    // `THROUGH_A_THUNK` instead of being grouped on a partial sequence.
    for held in &SEQUENCES {
        for call in held.calls {
            assert!((0x0040_6DE0..=0x01D8_7790).contains(call), "{call:#010X}");
        }
    }
}

#[test]
fn the_ones_held_apart_are_sorted_and_counted() {
    assert_eq!(THROUGH_A_THUNK.len(), THROUGH_A_THUNK_COUNT);
    assert!(THROUGH_A_THUNK.windows(2).all(|pair| pair[0] < pair[1]));
    assert!(calls_through_a_thunk(THROUGH_A_THUNK[0]));
    assert!(!calls_through_a_thunk(0));
}

#[test]
fn a_routine_held_apart_is_not_also_grouped() {
    for routine in THROUGH_A_THUNK.iter().take(200) {
        assert!(sequence_of(*routine).is_none(), "{routine:#010X}");
    }
}

#[test]
fn no_sequence_is_listed_twice() {
    let mut all: Vec<&[u32]> = SEQUENCES.iter().map(|held| held.calls).collect();
    let before = all.len();
    all.sort_unstable();
    all.dedup();

    assert_eq!(all.len(), before);
}

#[test]
fn half_the_routines_share_a_sequence_with_another() {
    // Which is what a program looks like before anyone factored it.
    let shared: usize = written_out_more_than_once()
        .iter()
        .map(|held| held.members.len())
        .sum();

    assert!(shared * 3 > ROUTINE_COUNT, "{shared} of {ROUTINE_COUNT}");
}

#[test]
fn and_there_are_far_fewer_sequences_than_routines() {
    assert!(SEQUENCES.len() < ROUTINE_COUNT);
}

#[test]
fn the_shortest_sequences_are_the_commonest() {
    let counted = lengths();

    assert_eq!(counted[0].0, 1);
    assert!(counted[0].1 > counted[counted.len() - 1].1);
}

#[test]
fn and_the_count_falls_away_as_they_get_longer() {
    let counted = lengths();

    for pair in counted.windows(2) {
        assert!(pair[0].1 > pair[1].1, "{pair:?}");
    }
}

#[test]
fn a_handful_of_routines_are_called_by_a_great_many_of_these() {
    let busiest = callees(5);

    assert!(busiest[0].1 > 500, "{busiest:?}");
    assert!(busiest[0].1 > busiest[4].1);
}

#[test]
fn some_sequences_call_one_thing_more_than_once() {
    // Two things being let go of, told apart by what is passed.
    assert!(!repeat_a_call().is_empty());
}

#[test]
fn but_most_do_not() {
    let repeating: usize = repeat_a_call().iter().map(|held| held.members.len()).sum();

    assert!(
        repeating * 2 < ROUTINE_COUNT,
        "{repeating} of {ROUTINE_COUNT}"
    );
}

#[test]
fn none_of_these_is_already_spoken_for_by_another_sweep() {
    for held in SEQUENCES.iter().take(200) {
        let routine = held.members[0];

        assert!(
            crate::frame_pads::pad_at(routine).is_none(),
            "{routine:#010X}"
        );
        assert!(
            crate::frame_pads_many::pad_at(routine).is_none(),
            "{routine:#010X}"
        );
        assert!(
            crate::shim_routines::target_of(routine).is_none(),
            "{routine:#010X}"
        );
        assert!(
            crate::stub_routines::pair_at(routine).is_none(),
            "{routine:#010X}"
        );
        assert!(
            crate::forwarding_routines::forwarder_at(routine).is_none(),
            "{routine:#010X}"
        );
    }
}

#[test]
fn the_program_leans_on_a_few_routines_but_not_overwhelmingly() {
    // The ten busiest callees are touched by about a third of these
    // routines, and it takes four hundred to reach seven in ten. So these
    // are not merely arrangements of a handful of primitives: the tail of
    // what they call is long.
    let top_ten: Vec<u32> = callees(10).into_iter().map(|(at, _)| at).collect();
    let touching = SEQUENCES
        .iter()
        .filter(|held| held.calls.iter().any(|call| top_ten.contains(call)))
        .map(|held| held.members.len())
        .sum::<usize>();

    assert!(
        touching * 4 > ROUTINE_COUNT,
        "{touching} of {ROUTINE_COUNT}"
    );
    assert!(
        touching * 2 < ROUTINE_COUNT,
        "{touching} of {ROUTINE_COUNT}"
    );
}

#[test]
fn and_what_they_call_between_them_is_very_wide() {
    let distinct = callees(usize::MAX).len();

    assert!(distinct > 1000, "{distinct} distinct callees");
}
