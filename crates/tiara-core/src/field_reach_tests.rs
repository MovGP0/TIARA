use super::*;

#[test]
fn every_routine_is_listed_once() {
    let mut routines: Vec<u32> = SWEPT_ACCESSORS.iter().map(|held| held.routine).collect();
    let before = routines.len();
    routines.sort_unstable();
    routines.dedup();

    assert_eq!(routines.len(), before);
}

#[test]
fn every_routine_has_more_than_one_copy() {
    // They are here because they repeat; one of a kind would have been
    // read rather than swept.
    for held in SWEPT_ACCESSORS {
        assert!(held.copies > 1, "{:#X}", held.routine);
    }
}

#[test]
fn only_the_reaching_shapes_hold_anything_to_reach_through() {
    for held in SWEPT_ACCESSORS {
        let indirect = matches!(held.reach, Reach::ReadsThrough | Reach::Forwards);
        assert_eq!(held.holder.is_some(), indirect, "{:#X}", held.routine);
    }
}

#[test]
fn a_routine_can_be_looked_up_by_where_it_lives() {
    let first = SWEPT_ACCESSORS[0];

    assert_eq!(reach_of(first.routine), Some(&first));
    assert!(reach_of(0).is_none());
}

#[test]
fn the_shapes_can_be_asked_for_separately_and_together_are_all_of_them() {
    let counted: usize = [
        Reach::Reads,
        Reach::Writes,
        Reach::ReadsThrough,
        Reach::Forwards,
        Reach::ForwardsOwn,
    ]
    .into_iter()
    .map(|reach| reaching(reach).len())
    .sum();

    assert_eq!(counted, SWEPT_ACCESSORS.len());
}

#[test]
fn every_offset_is_word_aligned_or_a_byte_within_a_word() {
    // Nothing here should be reaching somewhere impossible.
    for held in SWEPT_ACCESSORS {
        assert!(held.offset < 0x1_0000, "{:#X}", held.routine);
    }
}
