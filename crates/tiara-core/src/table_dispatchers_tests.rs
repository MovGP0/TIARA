use super::*;

#[test]
fn the_count_is_what_the_slots_hold() {
    assert_eq!(counted(), DISPATCHER_COUNT);
}

#[test]
fn no_routine_is_listed_twice() {
    let mut routines: Vec<u32> = SLOTS
        .iter()
        .flat_map(|slot| slot.members.iter().copied())
        .collect();
    let before = routines.len();
    routines.sort_unstable();
    routines.dedup();

    assert_eq!(routines.len(), before);
}

#[test]
fn no_slot_is_listed_twice() {
    let mut slots: Vec<i32> = SLOTS.iter().map(|slot| slot.at).collect();
    let before = slots.len();
    slots.sort_unstable();
    slots.dedup();

    assert_eq!(slots.len(), before);
}

#[test]
fn every_group_is_sorted_so_it_can_be_searched() {
    for slot in &SLOTS {
        assert!(
            slot.members.windows(2).all(|pair| pair[0] < pair[1]),
            "{}",
            slot.at
        );
    }
}

#[test]
fn every_slot_is_a_whole_number_of_addresses_into_the_table() {
    for slot in &SLOTS {
        assert_eq!(slot.at % 8, 0, "{}", slot.at);
    }
}

#[test]
fn the_slots_at_the_front_are_reached_far_more_often_than_the_rest() {
    // Which is what a hierarchy whose common operations sit at the front
    // of the table produces.
    assert!(share_at_the_front(3) > 0.5, "{:?}", busiest(3));
}

#[test]
fn the_first_slot_of_all_is_among_the_busiest() {
    let front = busiest(3);

    assert!(front.iter().any(|(at, _)| *at == 0));
}

#[test]
fn the_far_slots_are_reached_only_a_handful_of_times_each() {
    let far: Vec<usize> = SLOTS
        .iter()
        .filter(|slot| slot.at > 0x100)
        .map(|slot| slot.members.len())
        .collect();

    assert!(!far.is_empty());
    assert!(far.iter().all(|seen| *seen < 40), "{far:?}");
}

#[test]
fn a_dispatcher_can_be_found_by_its_address() {
    let known = SLOTS[0].members[0];

    assert_eq!(slot_of(known), Some(SLOTS[0].at));
    assert_eq!(slot_of(0), None);
    assert_eq!(slot_of(0xFFFF_FFFF), None);
}

#[test]
fn and_a_slot_by_its_place() {
    assert!(reaching(0).is_some());
    assert!(reaching(0x7FFF_FFFF).is_none());
}

#[test]
fn none_of_these_is_already_a_landing_pad_or_a_shim() {
    // The sweeps are of one population and must not overlap.
    for slot in SLOTS.iter().take(30) {
        for routine in slot.members.iter().take(10) {
            assert!(
                crate::frame_pads::pad_at(*routine).is_none(),
                "{routine:#010X}"
            );
            assert!(
                crate::shim_routines::target_of(*routine).is_none(),
                "{routine:#010X}"
            );
        }
    }
}

#[test]
fn the_share_at_no_slots_is_nothing_and_at_all_of_them_is_everything() {
    assert!((share_at_the_front(0) - 0.0).abs() < f64::EPSILON);
    assert!((share_at_the_front(SLOTS.len()) - 1.0).abs() < f64::EPSILON);
}
