use super::*;

#[test]
fn every_routine_is_listed_once() {
    let mut routines: Vec<u32> = SWEPT_LIFECYCLE.iter().map(|held| held.routine).collect();
    let before = routines.len();
    routines.sort_unstable();
    routines.dedup();

    assert_eq!(routines.len(), before);
}

#[test]
fn only_the_shapes_that_touch_a_field_record_one() {
    for held in SWEPT_LIFECYCLE {
        let touches = matches!(
            held.lifecycle,
            Lifecycle::MakesAndKeeps | Lifecycle::ReleasesAndPassesUp
        );
        assert_eq!(held.offset.is_some(), touches, "{:#X}", held.routine);
    }
}

#[test]
fn only_the_shape_that_makes_something_records_what_it_makes() {
    for held in SWEPT_LIFECYCLE {
        assert_eq!(
            held.makes.is_some(),
            held.lifecycle == Lifecycle::MakesAndKeeps,
            "{:#X}",
            held.routine
        );
    }
}

#[test]
fn every_routine_has_more_than_one_copy() {
    for held in SWEPT_LIFECYCLE {
        assert!(held.copies > 1, "{:#X}", held.routine);
    }
}

#[test]
fn the_shapes_together_are_all_of_them() {
    let counted: usize = [
        Lifecycle::MakesAndKeeps,
        Lifecycle::AddsNothing,
        Lifecycle::ReleasesAndPassesUp,
        Lifecycle::PassesUpOnly,
        Lifecycle::EndsTheChain,
    ]
    .into_iter()
    .map(|shape| of_shape(shape).len())
    .sum();

    assert_eq!(counted, SWEPT_LIFECYCLE.len());
}

#[test]
fn a_routine_can_be_looked_up_by_where_it_lives() {
    let first = SWEPT_LIFECYCLE[0];

    assert_eq!(lifecycle_of(first.routine), Some(&first));
    assert!(lifecycle_of(0).is_none());
}
