use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering as AtomicOrdering};

use super::*;

#[test]
fn fun_004de250_leaves_no_room_at_all() {
    let mut collection = RuntimeCollection::from_iterable([4, 8, 15]);
    collection.remove(&15).expect("the last element is there");
    collection.trim_to_count();

    assert_eq!(collection.values(), [4, 8]);
    assert_eq!(collection.len(), 2);
}

#[test]
fn fun_004de630_asking_for_less_room_than_there_are_elements_loses_them() {
    let mut collection = RuntimeCollection::from_iterable([4, 8, 15]);
    collection.set_capacity(1);

    assert_eq!(collection.values(), [4]);
}

#[test]
fn fun_004de630_asking_for_more_room_changes_nothing_that_can_be_seen() {
    let mut collection = RuntimeCollection::from_iterable([4, 8]);
    collection.set_capacity(64);

    assert_eq!(collection.values(), [4, 8]);
}

#[test]
fn fun_004df220_hands_back_the_element_that_was_found() {
    let mut collection = RuntimeCollection::from_iterable([4, 8, 15]);

    assert_eq!(collection.extract_value(&8), Some(8));
    assert_eq!(collection.values(), [4, 15]);
}

#[test]
fn fun_004df220_answers_nothing_for_a_value_that_is_not_there() {
    let mut collection = RuntimeCollection::from_iterable([4]);

    assert_eq!(collection.extract_value(&9), None);
    assert_eq!(collection.values(), [4]);
}

#[test]
fn fun_004df220_hands_back_what_was_found_not_what_was_asked_for() {
    let mut collection = RuntimeCollection::from_iterable([2, 3]);
    // Every even number is the same thing to this comparer.
    collection.set_comparer(Some(RuntimeComparer::new(|left: &i32, right: &i32| {
        (left % 2).cmp(&(right % 2))
    })));

    assert_eq!(collection.extract_value(&8), Some(2));
}

#[test]
fn fun_004df1d0_takes_the_first_or_the_last_as_asked() {
    let mut from_far = RuntimeCollection::from_iterable([4, 8, 4]);

    assert_eq!(from_far.extract_value_from(&4, SearchEnd::Far), Some(4));
    assert_eq!(from_far.values(), [4, 8]);
}

#[test]
fn the_three_change_codes_are_the_recovered_ones() {
    assert_eq!(RuntimeCollectionChange::Added.code(), 1);
    assert_eq!(RuntimeCollectionChange::Extracted.code(), 3);
    assert_eq!(RuntimeCollectionChange::Removed.code(), 5);
}

#[test]
fn fun_004dec10_puts_an_element_on_the_end_and_says_where() {
    let mut collection = RuntimeCollection::from_iterable([4, 8]);

    assert_eq!(collection.add(15), 2);
    assert_eq!(collection.values(), [4, 8, 15]);
}

#[test]
fn fun_004dec10_says_nothing_of_where_it_was_going_only_where_it_is() {
    let mut collection: RuntimeCollection<i32> = RuntimeCollection::new();

    assert_eq!(collection.add(4), 0);
    assert_eq!(collection.add(8), 1);
}

#[test]
fn fun_004df120_takes_an_element_out_by_value() {
    let mut collection = RuntimeCollection::from_iterable([4, 8, 15]);

    assert_eq!(collection.remove(&8), Some(1));
    assert_eq!(collection.values(), [4, 15]);
}

#[test]
fn fun_004df120_removing_what_is_not_there_changes_nothing() {
    let mut collection = RuntimeCollection::from_iterable([4, 8]);

    assert_eq!(collection.remove(&9), None);
    assert_eq!(collection.values(), [4, 8]);
}

#[test]
fn fun_004df150_takes_the_first_or_the_last_as_asked() {
    let mut from_start = RuntimeCollection::from_iterable([4, 8, 4]);
    assert_eq!(from_start.remove_from(&4, SearchEnd::Start), Some(0));
    assert_eq!(from_start.values(), [8, 4]);

    let mut from_far = RuntimeCollection::from_iterable([4, 8, 4]);
    assert_eq!(from_far.remove_from(&4, SearchEnd::Far), Some(2));
    assert_eq!(from_far.values(), [4, 8]);
}

#[test]
fn removing_and_extracting_are_told_apart_to_whoever_is_listening() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let recorded = Arc::clone(&seen);
    let mut collection = RuntimeCollection::from_iterable([4, 8]);
    collection.set_notifier(Some(RuntimeNotifier::new(move |_: &i32, change| {
        recorded
            .lock()
            .expect("the recorder is not poisoned")
            .push(change);
    })));
    collection.extract(0).expect("the first element is there");
    collection.remove(&8).expect("the other element is there");

    assert_eq!(
        *seen.lock().expect("the recorder is not poisoned"),
        [
            RuntimeCollectionChange::Extracted,
            RuntimeCollectionChange::Removed
        ]
    );
}

#[test]
fn fun_004df430_searches_from_the_far_end() {
    let collection = RuntimeCollection::from_iterable([4, 8, 4]);

    assert_eq!(collection.index_of(&4), Some(0));
    assert_eq!(collection.last_index_of(&4), Some(2));
}

#[test]
fn fun_004df430_agrees_when_there_is_only_one_of_something() {
    let collection = RuntimeCollection::from_iterable([4, 8, 15]);

    assert_eq!(collection.index_of(&8), collection.last_index_of(&8));
}

#[test]
fn fun_004df430_finds_nothing_that_is_not_there_either() {
    let collection = RuntimeCollection::from_iterable([4, 8]);

    assert_eq!(collection.last_index_of(&9), None);
}

#[test]
fn fun_004df3f0_serves_both_directions_from_one_routine() {
    let collection = RuntimeCollection::from_iterable([4, 8, 4]);

    assert_eq!(collection.index_from(&4, SearchEnd::Start), Some(0));
    assert_eq!(collection.index_from(&4, SearchEnd::Far), Some(2));
}

#[test]
fn fun_004df390_answers_whether_a_value_is_there() {
    let collection = RuntimeCollection::from_iterable([4, 8, 15]);

    assert!(collection.contains(&8));
    assert!(!collection.contains(&9));
}

#[test]
fn fun_004df390_cannot_disagree_with_where_it_says_the_value_is() {
    let collection = RuntimeCollection::from_iterable([4, 8, 15]);

    assert_eq!(collection.contains(&15), collection.index_of(&15).is_some());
    assert_eq!(collection.index_of(&15), Some(2));
    assert_eq!(collection.index_of(&9), None);
}

#[test]
fn fun_004df390_uses_the_comparer_rather_than_the_types_own_equality() {
    let mut collection = RuntimeCollection::from_iterable([4, 8, 15]);
    // A comparer that calls every even number the same thing.
    collection.set_comparer(Some(RuntimeComparer::new(|left: &i32, right: &i32| {
        (left % 2).cmp(&(right % 2))
    })));

    assert!(collection.contains(&2));
    assert_eq!(collection.index_of(&2), Some(0));
}

#[test]
fn fun_004df390_finds_nothing_in_an_empty_collection() {
    let collection: RuntimeCollection<i32> = RuntimeCollection::new();

    assert!(!collection.contains(&4));
}

#[test]
fn fun_004de680_reads_one_element_by_position() {
    let collection = RuntimeCollection::from_iterable([4, 8, 15]);

    assert_eq!(collection.get(0), Ok(&4));
    assert_eq!(collection.get(2), Ok(&15));
}

#[test]
fn fun_004de680_refuses_a_position_the_collection_does_not_have() {
    let collection = RuntimeCollection::from_iterable([4, 8, 15]);
    let refused = collection.get(3).expect_err("three is past the end");

    assert_eq!(refused.index(), 3);
}

#[test]
fn fun_004de680_catches_a_negative_index_by_the_same_test() {
    // A negative index read as unsigned is an enormous one, which is what
    // makes one comparison enough.
    let collection = RuntimeCollection::from_iterable([4, 8, 15]);
    let huge = usize::MAX;

    assert!(collection.get(huge).is_err());
}

#[test]
fn fun_004df2e0_and_fun_004df300_read_the_ends() {
    let collection = RuntimeCollection::from_iterable([4, 8, 15]);

    assert_eq!(collection.first(), Ok(&4));
    assert_eq!(collection.last(), Ok(&15));
}

#[test]
fn fun_004df300_catches_an_empty_collection_without_a_test_of_its_own() {
    let collection: RuntimeCollection<u8> = RuntimeCollection::new();

    assert!(collection.last().is_err());
    assert!(collection.first().is_err());
}

#[test]
fn fun_004df300_reports_the_position_it_worked_out() {
    let collection: RuntimeCollection<u8> = RuntimeCollection::new();
    let refused = collection.last().expect_err("nothing is there");

    // One off a count of nothing, which is what the unsigned check saw.
    assert_eq!(refused.index(), usize::MAX);
}

#[test]
fn fun_004df260_hands_back_the_element_that_was_there() {
    let mut collection = RuntimeCollection::from_iterable([4, 8, 15]);

    assert_eq!(collection.extract(1), Ok(8));
    assert_eq!(collection.values(), [4, 15]);
}

#[test]
fn fun_004df260_refuses_a_position_that_is_not_there() {
    let mut collection = RuntimeCollection::from_iterable([4]);

    assert!(collection.extract(1).is_err());
    assert_eq!(collection.values(), [4]);
}

#[test]
fn fun_004df260_tells_whoever_is_listening() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let recorded = Arc::clone(&seen);
    let mut collection = RuntimeCollection::from_iterable([4, 8]);
    collection.set_notifier(Some(RuntimeNotifier::new(move |value: &i32, change| {
        recorded
            .lock()
            .expect("the recorder is not poisoned")
            .push((*value, change));
    })));
    collection.extract(0).expect("the first element is there");

    assert_eq!(
        *seen.lock().expect("the recorder is not poisoned"),
        [(4, RuntimeCollectionChange::Extracted)]
    );
}

#[test]
fn fun_004de6b0_puts_an_element_at_a_position() {
    let mut collection = RuntimeCollection::from_iterable([4, 15]);
    collection.insert(1, 8).expect("one is within the list");

    assert_eq!(collection.values(), [4, 8, 15]);
}

#[test]
fn fun_004de6b0_allows_the_position_just_past_the_end() {
    // Which is what inserting at the end means, and why this check
    // cannot be the one a read makes.
    let mut collection = RuntimeCollection::from_iterable([4]);
    collection.insert(1, 8).expect("the end is a position");

    assert_eq!(collection.values(), [4, 8]);
    assert!(collection.insert(3, 15).is_err());
}

#[test]
fn fun_004de6b0_tells_whoever_is_listening() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let recorded = Arc::clone(&seen);
    let mut collection: RuntimeCollection<i32> = RuntimeCollection::new();
    collection.set_notifier(Some(RuntimeNotifier::new(move |value: &i32, change| {
        recorded
            .lock()
            .expect("the recorder is not poisoned")
            .push((*value, change));
    })));
    collection.insert(0, 4).expect("nothing is in the way");

    assert_eq!(
        *seen.lock().expect("the recorder is not poisoned"),
        [(4, RuntimeCollectionChange::Added)]
    );
}

#[test]
fn fun_004ff510_enumerates_in_order_and_finishes_safely() {
    let collection = RuntimeCollection::from_iterable([4, 8, 15]);
    let mut enumerator = RuntimeEnumerator::new(&collection);

    assert_eq!(enumerator.len(), 3);
    assert_eq!(enumerator.next(), Some(&4));
    assert_eq!(enumerator.next(), Some(&8));
    assert_eq!(enumerator.next(), Some(&15));
    assert_eq!(enumerator.next(), None);
    assert_eq!(enumerator.next(), None);
}

#[test]
fn fun_004ff8a0_and_fun_004ff940_select_default_or_custom_comparer() {
    let default = RuntimeCollection::<i32>::new();
    assert_eq!(default.compare(&1, &2), Ordering::Less);

    let descending = RuntimeComparer::new(|left: &i32, right: &i32| right.cmp(left));
    let mut custom = RuntimeCollection::with_comparer(Some(descending));
    custom.insert_range(0, [1, 3, 2]).unwrap();
    custom.sort();

    assert_eq!(custom.values(), [3, 2, 1]);
}

#[test]
fn fun_004ff7a0_replaces_comparer_and_restores_default_for_none() {
    let descending = RuntimeComparer::new(|left: &i32, right: &i32| right.cmp(left));
    let mut collection = RuntimeCollection::from_iterable([1, 3, 2]);

    collection.set_comparer(Some(descending));
    collection.sort();
    assert_eq!(collection.values(), [3, 2, 1]);

    collection.set_comparer(None);
    collection.sort();
    assert_eq!(collection.values(), [1, 2, 3]);
}

#[test]
fn fun_004ffa10_preserves_iterable_order() {
    let collection = RuntimeCollection::from_iterable((1..=4).map(|value| value * 10));

    assert_eq!(collection.values(), [10, 20, 30, 40]);
}

#[test]
fn fun_004ffe40_inserts_at_start_middle_and_end() {
    let mut collection = RuntimeCollection::from_iterable([3, 4]);

    collection.insert_range(0, [1, 2]).unwrap();
    collection.insert_range(2, [8, 9]).unwrap();
    collection.insert_range(collection.len(), [5, 6]).unwrap();

    assert_eq!(collection.values(), [1, 2, 8, 9, 3, 4, 5, 6]);
}

#[test]
fn constructors_and_drop_bridge_add_and_remove_notifications() {
    let events = Arc::new(Mutex::new(Vec::new()));
    {
        let captured_events = Arc::clone(&events);
        let mut collection = RuntimeCollection::<i32>::new();
        collection.set_notifier(Some(RuntimeNotifier::new(move |value, change| {
            captured_events
                .lock()
                .expect("notification log lock must remain available")
                .push((*value, change));
        })));

        collection.insert_range(0, [4, 8]).unwrap();
    }

    assert_eq!(
        *events
            .lock()
            .expect("notification log lock must remain available"),
        [
            (4, RuntimeCollectionChange::Added),
            (8, RuntimeCollectionChange::Added),
            (4, RuntimeCollectionChange::Removed),
            (8, RuntimeCollectionChange::Removed),
        ]
    );
}

#[test]
fn fun_004ffb70_reports_invalid_index_before_consuming_input() {
    let reads = AtomicUsize::new(0);
    let values = (0..3).inspect(|_| {
        reads.fetch_add(1, AtomicOrdering::Relaxed);
    });
    let mut collection = RuntimeCollection::from_iterable([1, 2]);

    let error = collection
        .insert_range(3, values)
        .expect_err("index beyond the collection must fail");

    assert_eq!(error.index(), 3);
    assert_eq!(error.length(), 2);
    assert_eq!(error.to_string(), "collection index 3 exceeds length 2");
    assert_eq!(reads.load(AtomicOrdering::Relaxed), 0);
    assert_eq!(collection.values(), [1, 2]);
}

#[test]
fn fun_004ffac0_uses_raii_to_drop_every_owned_value() {
    #[derive(Debug)]
    struct DropProbe {
        order: usize,
        drops: Arc<AtomicUsize>,
    }

    impl PartialEq for DropProbe {
        fn eq(&self, other: &Self) -> bool {
            self.order == other.order
        }
    }

    impl Eq for DropProbe {}

    impl PartialOrd for DropProbe {
        fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
            Some(self.cmp(other))
        }
    }

    impl Ord for DropProbe {
        fn cmp(&self, other: &Self) -> Ordering {
            self.order.cmp(&other.order)
        }
    }

    impl Drop for DropProbe {
        fn drop(&mut self) {
            self.drops.fetch_add(1, AtomicOrdering::Relaxed);
        }
    }

    let drops = Arc::new(AtomicUsize::new(0));
    {
        let collection = RuntimeCollection::from_iterable([
            DropProbe {
                order: 1,
                drops: Arc::clone(&drops),
            },
            DropProbe {
                order: 2,
                drops: Arc::clone(&drops),
            },
            DropProbe {
                order: 3,
                drops: Arc::clone(&drops),
            },
        ]);
        assert_eq!(collection.len(), 3);
        assert_eq!(drops.load(AtomicOrdering::Relaxed), 0);
    }

    assert_eq!(drops.load(AtomicOrdering::Relaxed), 3);
}
