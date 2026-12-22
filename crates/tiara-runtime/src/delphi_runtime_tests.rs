use super::*;

/// A small hierarchy: 3 descends from 2, which descends from 1.
fn parent_of(class: u32) -> Option<u32> {
    match class {
        3 => Some(2),
        2 => Some(1),
        _ => None,
    }
}

#[test]
fn a_class_is_itself() {
    assert!(inherits_from(1, 1, parent_of));
    assert!(inherits_from(3, 3, parent_of));
}

#[test]
fn a_class_is_everything_it_descends_from() {
    assert!(inherits_from(3, 2, parent_of));
    assert!(inherits_from(3, 1, parent_of));
    assert!(inherits_from(2, 1, parent_of));
}

#[test]
fn but_not_the_other_way_round() {
    assert!(!inherits_from(1, 3, parent_of));
    assert!(!inherits_from(2, 3, parent_of));
}

#[test]
fn a_class_outside_the_chain_is_nothing_to_it() {
    assert!(!inherits_from(3, 99, parent_of));
}

#[test]
fn the_walk_stops_at_a_class_with_no_parent() {
    // No depth limit is needed because the chain ends; a class that records
    // no parent is the top of it.
    assert!(!inherits_from(1, 0, parent_of));
}

#[test]
fn nothing_is_of_no_class() {
    // Which is what lets the operator be used on a reference that may not
    // have been set.
    assert!(!is_of_class(None, 1, |at| at, parent_of));
}

#[test]
fn an_object_is_of_its_own_class_and_of_its_ancestors() {
    let class_of = |at: u32| at + 1;

    assert!(is_of_class(Some(2), 3, class_of, parent_of));
    assert!(is_of_class(Some(2), 1, class_of, parent_of));
    assert!(!is_of_class(Some(2), 99, class_of, parent_of));
}

#[test]
fn the_parent_slot_sits_before_the_table_rather_than_in_it() {
    // Which is why reaching a parent is a read behind the class pointer
    // rather than an index into anything it points at.
    let table = 0x1000_isize;
    let slot = table + CLASS_PARENT_OFFSET;

    assert!(slot < table);
    assert_eq!(table - slot, 0x78);
}

#[test]
fn the_bottom_two_bits_are_kept_from_the_parent() {
    assert_eq!(inherited_destructor_flag(0b1111), 0b1100);
    assert_eq!(inherited_destructor_flag(1), 0);
    assert_eq!(inherited_destructor_flag(2), 0);
    assert_eq!(inherited_destructor_flag(3), 0);
}

#[test]
fn everything_above_them_reaches_the_parent_unchanged() {
    assert_eq!(inherited_destructor_flag(0x1234_5678), 0x1234_5678);
    assert_eq!(inherited_destructor_flag(0x1234_5679), 0x1234_5678);
}

#[test]
fn a_flag_of_nothing_stays_nothing() {
    assert_eq!(inherited_destructor_flag(0), 0);
}

#[test]
fn a_small_positive_flag_frees_the_instance() {
    assert!(frees_instance(1));
    assert!(frees_instance(2));
    assert!(!frees_instance(0));
}

#[test]
fn the_test_is_signed_so_a_high_byte_turns_it_off() {
    // 0x80 read as a signed byte is negative, and so is not positive.
    assert!(!frees_instance(0x80));
    assert!(!frees_instance(0xFF));
}

#[test]
fn only_the_low_byte_of_the_flag_is_looked_at() {
    assert_eq!(frees_instance(0x0100), frees_instance(0));
    assert_eq!(frees_instance(0x0101), frees_instance(1));
}

#[test]
fn an_array_that_exists_is_as_long_as_it_is() {
    assert_eq!(dynamic_array_length(Some(&[1, 2, 3][..])), 3);
}

#[test]
fn an_array_that_was_never_made_is_the_same_as_an_empty_one() {
    let never: Option<&[u8]> = None;
    let empty: Option<&[u8]> = Some(&[]);

    assert_eq!(dynamic_array_length(never), dynamic_array_length(empty));
    assert_eq!(dynamic_array_length(never), 0);
}

#[test]
fn a_holder_keeps_its_one_interface_early_in_the_object() {
    assert_eq!(HELD_INTERFACE_OFFSET, 0x20);
    assert!(constructor_adds_a_reference());
}

#[test]
fn the_raiser_formats_exactly_one_value_and_blames_its_caller() {
    assert_eq!(FORMATTED_EXCEPTION_ARGUMENTS, 1);
    assert_eq!(FORMATTED_EXCEPTION_CLASS, 0x0043_47C0);
    assert!(raises_at_the_callers_address());
}

#[test]
fn a_plain_reference_is_kept_at_the_very_front_and_not_counted() {
    assert_eq!(HELD_REFERENCE_OFFSET, 0x8);
    assert_eq!(HELD_INTERFACE_OFFSET - HELD_REFERENCE_OFFSET, 0x18);
}

#[test]
fn a_full_array_is_grown_by_exactly_one() {
    assert_eq!(grow_for_append(4, 4), Some(5));
    assert_eq!(grow_for_append(0, 0), Some(1));
}

#[test]
fn an_array_with_room_left_is_not_grown() {
    assert_eq!(grow_for_append(8, 4), None);
}

#[test]
fn a_count_already_past_the_end_is_not_grown_either() {
    // The test is for equality, so the one case worth guarding against
    // is the one it lets through.
    assert_eq!(grow_for_append(4, 9), None);
}

#[test]
fn filling_a_list_reallocates_it_once_per_element() {
    let mut length = 0;
    let mut grows = 0;
    for count in 0..1000 {
        if let Some(grown) = grow_for_append(length, count) {
            length = grown;
            grows += 1;
        }
    }

    assert_eq!(grows, 1000);
}

#[test]
fn the_second_holder_keeps_what_it_forwards_to_further_in() {
    assert_eq!(SECOND_HOLDER_OFFSET, 0x38);
    assert_eq!(SECOND_HOLDER_OFFSET, GENERIC_PAIR_HOLDER_OFFSET);
}

#[test]
fn the_two_value_bridge_forwards_to_something_it_holds() {
    assert_eq!(GENERIC_PAIR_HOLDER_OFFSET, 0x38);
    assert_eq!(GENERIC_PAIR_SLOT, 0x18);
}

#[test]
fn a_generic_wrapper_hands_the_value_on_at_its_own_first_slot() {
    assert_eq!(GENERIC_FORWARDED_SLOT, 0x10);
    assert_ne!(GENERIC_FORWARDED_SLOT, HOLDER_FORWARDED_SLOT);
}

#[test]
fn a_holder_forwards_the_first_method_past_the_three_every_interface_has() {
    assert_eq!(HOLDER_FORWARDED_SLOT, 0x18);
}

#[test]
fn turning_a_word_round_brings_the_top_back_to_the_bottom() {
    assert_eq!(rotate_left(0x8000_0001, 1), 0x0000_0003);
    assert_eq!(rotate_left(0x1234_5678, 8), 0x3456_7812);
}

#[test]
fn asking_for_no_places_leaves_the_word_alone() {
    assert_eq!(rotate_left(0x1234_5678, 0), 0x1234_5678);
}

#[test]
fn a_count_of_thirty_two_or_more_wraps_rather_than_being_refused() {
    assert_eq!(rotate_left(0x1234_5678, 32), rotate_left(0x1234_5678, 0));
    assert_eq!(rotate_left(0x1234_5678, 33), rotate_left(0x1234_5678, 1));
}

#[test]
fn turning_all_the_way_round_returns_what_it_started_with() {
    let mut value = 0xDEAD_BEEF;
    for _ in 0..32 {
        value = rotate_left(value, 1);
    }

    assert_eq!(value, 0xDEAD_BEEF);
}

#[test]
fn the_length_sits_one_word_before_the_first_element() {
    assert_eq!(DYNAMIC_ARRAY_LENGTH_OFFSET, -8);
}
