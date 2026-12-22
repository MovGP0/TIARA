use super::*;

#[test]
fn the_count_is_what_the_table_holds() {
    assert_eq!(TRIVIAL.len(), TRIVIAL_COUNT);
}

#[test]
fn the_table_is_sorted_so_it_can_be_searched() {
    assert!(
        TRIVIAL
            .windows(2)
            .all(|pair| pair[0].routine < pair[1].routine)
    );
}

#[test]
fn a_routine_can_be_found_by_its_address() {
    let known = TRIVIAL[0].routine;

    assert!(trivial_at(known).is_some());
    assert!(trivial_at(0).is_none());
    assert!(trivial_at(0xFFFF_FFFF).is_none());
}

#[test]
fn every_shape_has_at_least_one_routine() {
    for (_, seen) in shapes_in_use() {
        assert!(seen > 0);
    }
}

#[test]
fn the_commonest_shape_is_writing_a_global() {
    assert_eq!(shapes_in_use()[0].0, Shape::SetsAGlobal);
}

#[test]
fn and_it_is_the_commonest_by_a_wide_margin() {
    let counted = shapes_in_use();

    assert!(counted[0].1 > counted[1].1);
    assert!(counted[0].1 * 2 > counted.iter().map(|(_, seen)| *seen).sum::<usize>() / 2);
}

#[test]
fn only_the_routines_that_write_a_global_name_one() {
    for held in &TRIVIAL {
        if held.writes.is_some() {
            assert_eq!(held.shape, Shape::SetsAGlobal, "{:#010X}", held.routine);
        }
    }
}

#[test]
fn most_of_the_globals_are_written_by_exactly_two_routines() {
    let all = globals_written().len();
    let several = globals_with_several_writers().len();

    assert!(several * 2 > all, "{several} of {all}");
}

#[test]
fn and_none_is_written_by_three() {
    for (at, seen) in globals_written() {
        assert!(seen <= 2, "{at:#010X} has {seen}");
    }
}

#[test]
fn all_but_one_of_those_pairs_is_a_count() {
    let several = globals_with_several_writers().len();

    assert_eq!(COUNTERS.len(), several - 1);
}

#[test]
fn a_count_goes_in_before_it_comes_out() {
    for held in &COUNTERS {
        assert!(held.goes_in < held.comes_out, "{:#010X}", held.global);
    }
}

#[test]
fn and_the_two_halves_always_sit_sixteen_bytes_apart() {
    // A stride that fixed is what generated code looks like: the two were
    // emitted together with nothing in between.
    assert!(all_pairs_are_adjacent());
    assert_eq!(PAIR_STRIDE, 16);
}

#[test]
fn the_one_pair_that_is_not_a_count_is_a_random_number_generator() {
    let (global, seeds, steps) = NOT_A_COUNTER;

    assert!(counter_for(global).is_none());
    assert!(steps - seeds > PAIR_STRIDE);
}

#[test]
fn every_count_is_listed_once() {
    let mut globals: Vec<u32> = COUNTERS.iter().map(|held| held.global).collect();
    let before = globals.len();
    globals.sort_unstable();
    globals.dedup();

    assert_eq!(globals.len(), before);
}

#[test]
fn a_count_can_be_found_by_the_global_it_is_kept_in() {
    let known = COUNTERS[0].global;

    assert!(counter_for(known).is_some());
    assert!(counter_for(0).is_none());
}

#[test]
fn every_global_written_sits_in_the_data_segment() {
    for (at, _) in globals_written() {
        assert!(at > 0x0100_0000, "{at:#010X}");
    }
}

#[test]
fn none_of_these_is_already_spoken_for_by_another_sweep() {
    for held in TRIVIAL.iter().take(300) {
        assert!(
            crate::frame_pads::pad_at(held.routine).is_none(),
            "{:#010X}",
            held.routine
        );
        assert!(
            crate::shim_routines::target_of(held.routine).is_none(),
            "{:#010X}",
            held.routine
        );
    }
}

#[test]
fn a_routine_that_only_hands_something_back_writes_nothing() {
    for held in of_shape(Shape::ReturnsAName) {
        assert!(held.writes.is_none(), "{:#010X}", held.routine);
    }
}

#[test]
fn there_are_several_distinct_shapes() {
    assert!(shapes_in_use().len() >= 5);
}

#[test]
fn every_routine_is_listed_once() {
    let mut routines: Vec<u32> = TRIVIAL.iter().map(|held| held.routine).collect();
    let before = routines.len();
    routines.sort_unstable();
    routines.dedup();

    assert_eq!(routines.len(), before);
}
