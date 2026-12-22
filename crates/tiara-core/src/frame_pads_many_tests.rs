use super::*;

#[test]
fn the_count_is_what_the_table_holds() {
    assert_eq!(MULTI_PADS.len(), MULTI_PAD_COUNT);
}

#[test]
fn every_pad_lets_go_of_at_least_two_things() {
    for pad in &MULTI_PADS {
        assert!(pad.lets.len() >= 2, "{:#010X}", pad.routine);
    }
}

#[test]
fn and_none_lets_go_of_more_than_six() {
    assert!(widest() <= 6);
    assert!(widest() >= 2);
}

#[test]
fn the_table_is_sorted_so_it_can_be_searched() {
    assert!(
        MULTI_PADS
            .windows(2)
            .all(|pair| pair[0].routine < pair[1].routine)
    );
}

#[test]
fn a_pad_can_be_found_by_its_address() {
    let known = MULTI_PADS[0].routine;

    assert!(pad_at(known).is_some());
    assert!(pad_at(0).is_none());
    assert!(pad_at(0xFFFF_FFFF).is_none());
}

#[test]
fn none_of_these_is_also_a_single_release_pad() {
    // The two tables are of one population and must not overlap.
    for pad in MULTI_PADS.iter().take(300) {
        assert!(
            crate::frame_pads::pad_at(pad.routine).is_none(),
            "{:#010X}",
            pad.routine
        );
    }
}

#[test]
fn every_offset_is_a_whole_number_of_words_into_the_frame() {
    for pad in &MULTI_PADS {
        for held in pad.lets {
            assert_eq!(held.offset % 8, 0, "{:#010X}", pad.routine);
        }
    }
}

#[test]
fn no_pad_lets_go_of_one_place_twice() {
    for pad in &MULTI_PADS {
        let mut offsets: Vec<u32> = pad.lets.iter().map(|held| held.offset).collect();
        let before = offsets.len();
        offsets.sort_unstable();
        offsets.dedup();

        assert_eq!(offsets.len(), before, "{:#010X}", pad.routine);
    }
}

#[test]
fn nearly_every_pad_walks_up_through_the_frame() {
    // The release order follows the layout order rather than reversing it,
    // which is not what scoped destruction would give: these are emitted
    // from a list of the frame's contents, not from the order they were
    // acquired in.
    let rising = counted_walking(Walks::Rising);

    assert!(
        rising * 10 > MULTI_PADS.len() * 9,
        "{rising} of {}",
        MULTI_PADS.len()
    );
}

#[test]
fn a_few_walk_down_instead() {
    assert!(counted_walking(Walks::Falling) > 0);
    assert!(counted_walking(Walks::Falling) < counted_walking(Walks::Rising));
}

#[test]
fn and_a_handful_do_neither() {
    // Those are the frames where something really was acquired out of step
    // with the layout.
    let neither = counted_walking(Walks::Neither);

    assert!(neither > 0);
    assert!(neither < 20, "{neither}");
}

#[test]
fn every_pad_walks_one_of_the_three_ways() {
    let counted = counted_walking(Walks::Rising)
        + counted_walking(Walks::Falling)
        + counted_walking(Walks::Neither);

    assert_eq!(counted, MULTI_PADS.len());
}

#[test]
fn several_kinds_of_thing_share_a_frame() {
    let together = kinds_seen_together();

    assert!(together.len() > 3, "{together:?}");
}

#[test]
fn a_frame_holding_several_strings_of_one_kind_uses_the_release_for_several() {
    let many = MULTI_PADS
        .iter()
        .flat_map(|pad| pad.lets.iter())
        .filter(|held| held.several > 1)
        .count();

    assert!(many > 0);
}

#[test]
fn every_kind_that_appears_appears_in_the_single_release_table_too() {
    // The two sweeps found the same kinds, which is what says the
    // classification is of the population and not of the sweep.
    for pad in MULTI_PADS.iter().take(500) {
        for held in pad.lets {
            assert!(
                !crate::frame_pads::groups_releasing(held.releases).is_empty(),
                "{:?}",
                held.releases
            );
        }
    }
}
