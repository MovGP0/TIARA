use super::*;

const OCCUPIED: i32 = 7;

#[test]
fn a_bucket_is_empty_only_when_its_hash_is_minus_one() {
    assert!(!bucket_is_occupied(EMPTY_BUCKET));
    assert!(bucket_is_occupied(0));
    assert!(bucket_is_occupied(OCCUPIED));
}

#[test]
fn a_stored_hash_can_never_be_the_empty_marker() {
    for raw in [0, 1, -1, i32::MIN, i32::MAX, 0x7FFF_FFFE] {
        let stored = stored_hash(raw);

        assert!(stored >= 0, "{raw}");
        assert_ne!(stored, EMPTY_BUCKET, "{raw}");
        assert!(bucket_is_occupied(stored), "{raw}");
    }
}

#[test]
fn a_hash_of_nothing_is_moved_off_nothing() {
    assert_eq!(stored_hash(0), 1);
}

#[test]
fn adding_one_is_not_protection_and_zero_comes_out_anyway() {
    // A hash whose lower bits are all set wraps back to nothing.
    assert_eq!(stored_hash(i32::MAX), 0);
    assert_eq!(stored_hash(-1), 0);
}

#[test]
fn zero_is_a_hash_a_real_key_might_have() {
    // Which is why the empty marker cannot be zero.
    assert_ne!(EMPTY_BUCKET, 0);
    assert!(bucket_is_occupied(0));
}

#[test]
fn the_first_step_finds_the_first_entry_there_is() {
    let hashes = [EMPTY_BUCKET, EMPTY_BUCKET, OCCUPIED];

    assert_eq!(step_to_next_entry(&hashes, -1), Some(2));
}

#[test]
fn one_step_crosses_as_many_empty_buckets_as_it_must() {
    let mut hashes = [EMPTY_BUCKET; 64];
    hashes[0] = OCCUPIED;
    hashes[63] = OCCUPIED;

    assert_eq!(step_to_next_entry(&hashes, -1), Some(0));
    assert_eq!(step_to_next_entry(&hashes, 0), Some(63));
}

#[test]
fn the_last_bucket_is_reached() {
    let hashes = [EMPTY_BUCKET, OCCUPIED];

    assert_eq!(step_to_next_entry(&hashes, 0), Some(1));
}

#[test]
fn a_step_past_the_last_entry_finds_nothing() {
    let hashes = [OCCUPIED, EMPTY_BUCKET];

    assert_eq!(step_to_next_entry(&hashes, 0), None);
}

#[test]
fn a_dictionary_with_no_buckets_at_all_finds_nothing() {
    assert_eq!(step_to_next_entry(&[], -1), None);
}

#[test]
fn a_dictionary_of_nothing_but_empty_buckets_finds_nothing() {
    assert_eq!(step_to_next_entry(&[EMPTY_BUCKET; 8], -1), None);
}

#[test]
fn entries_come_out_in_bucket_order_rather_than_any_other() {
    let hashes = [OCCUPIED, EMPTY_BUCKET, OCCUPIED, OCCUPIED];
    let mut found = Vec::new();
    let mut at = -1;
    while let Some(position) = step_to_next_entry(&hashes, at) {
        found.push(position);
        at = isize::try_from(position).expect("a small test dictionary");
    }

    assert_eq!(found, [0, 2, 3]);
}

#[test]
fn a_bucket_is_three_words_wide_and_all_three_are_accounted_for() {
    assert_eq!(BUCKET_STRIDE, 24);
    assert_eq!(BUCKET_KEY_OFFSET, 8);
    assert_eq!(BUCKET_VALUE_OFFSET, 16);
    assert_eq!(BUCKET_VALUE_OFFSET + 8, BUCKET_STRIDE);
}

#[test]
fn the_value_is_read_without_a_test_of_any_kind() {
    // Safe only while the step before it found something.
    let values = [10, 20, 30];

    assert_eq!(value_at(&values, 1), Some(20));
    assert_eq!(value_at(&values, 3), None);
}
