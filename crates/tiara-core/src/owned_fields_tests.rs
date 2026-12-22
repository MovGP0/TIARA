use super::*;

#[test]
fn the_two_recovered_releases_sit_at_different_offsets() {
    assert_eq!(FREED_AT_0X38.offset, 0x38);
    assert_eq!(DESTROYED_AT_0X48.offset, 0x48);
}

#[test]
fn they_take_different_routes_to_the_same_place() {
    assert_eq!(FREED_AT_0X38.release, Release::Freed);
    assert_eq!(DESTROYED_AT_0X48.release, Release::Destroyed);
    assert_ne!(FREED_AT_0X38.release, DESTROYED_AT_0X48.release);
}

#[test]
fn neither_puts_anything_back_in_the_field() {
    for field in OWNED_FIELDS {
        assert!(!clears_the_field(field), "{:#X}", field.routine);
    }
}

#[test]
fn each_release_names_the_routine_it_came_from() {
    assert_eq!(FREED_AT_0X38.routine, 0x004A_E210);
    assert_eq!(DESTROYED_AT_0X48.routine, 0x0049_F0F0);
}

fn destroyed_count() -> usize {
    OWNED_FIELDS
        .iter()
        .filter(|field| field.release == Release::Destroyed)
        .count()
}

#[test]
fn one_offset_is_released_all_three_ways_in_different_classes() {
    let ways: Vec<Release> = OWNED_FIELDS
        .iter()
        .filter(|field| field.offset == 0x38)
        .map(|field| field.release)
        .collect();

    assert!(ways.contains(&Release::Freed));
    assert!(ways.contains(&Release::Destroyed));
    assert!(ways.contains(&Release::DestroyedUnguarded));
}

#[test]
fn every_offset_released_directly_is_also_released_through_the_run_time() {
    // So the route is a choice, not a consequence of where it sits.
    let freed: Vec<usize> = OWNED_FIELDS
        .iter()
        .filter(|field| field.release == Release::Freed)
        .map(|field| field.offset)
        .collect();
    let both: Vec<usize> = OWNED_FIELDS
        .iter()
        .filter(|field| field.release == Release::Destroyed && freed.contains(&field.offset))
        .map(|field| field.offset)
        .collect();

    assert_eq!(both.len(), 4);
    assert_eq!(both.len(), destroyed_count());
}

#[test]
fn no_two_recovered_releases_are_the_same() {
    let mut routines: Vec<u32> = OWNED_FIELDS.iter().map(|field| field.routine).collect();
    let before = routines.len();
    routines.sort_unstable();
    routines.dedup();

    assert_eq!(routines.len(), before);
}
