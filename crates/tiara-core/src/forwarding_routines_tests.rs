use super::*;

#[test]
fn the_count_is_what_the_table_holds() {
    assert_eq!(FORWARDERS.len(), FORWARDER_COUNT);
}

#[test]
fn the_table_is_sorted_so_it_can_be_searched() {
    assert!(
        FORWARDERS
            .windows(2)
            .all(|pair| pair[0].routine < pair[1].routine)
    );
}

#[test]
fn a_forwarder_can_be_found_by_its_address() {
    let known = FORWARDERS[0].routine;

    assert!(forwarder_at(known).is_some());
    assert!(forwarder_at(0).is_none());
}

#[test]
fn most_of_them_reach_into_a_field_of_what_they_were_given() {
    let through_a_field = reaching(Reached::ThroughAFieldsTable).len();

    assert!(through_a_field * 2 > FORWARDERS.len());
}

#[test]
fn and_only_those_name_a_field() {
    for held in &FORWARDERS {
        assert_eq!(
            held.field.is_some(),
            held.reached == Reached::ThroughAFieldsTable,
            "{:#010X}",
            held.routine
        );
    }
}

#[test]
fn one_slot_is_handed_on_to_far_more_than_any_other() {
    // One method of one interface, answered on behalf of a held thing by
    // many different holders.
    let busiest = busiest_slots(3);

    assert!(busiest[0].1 > busiest[1].1 * 2, "{busiest:?}");
}

#[test]
fn the_fields_are_spread_much_more_widely_than_the_slots() {
    // So it is not one held thing answered in many ways — it is many held
    // things answered the same way.
    let slots = busiest_slots(usize::MAX).len();
    let fields = fields_reached(usize::MAX).len();

    assert!(fields > slots, "{fields} fields, {slots} slots");
}

#[test]
fn every_offset_is_a_whole_number_of_addresses() {
    for held in &FORWARDERS {
        assert_eq!(held.slot % 8, 0, "{:#010X}", held.routine);
        if let Some(field) = held.field {
            assert_eq!(field % 8, 0, "{:#010X}", held.routine);
        }
    }
}

#[test]
fn a_few_reach_their_table_without_a_field_at_all() {
    let others: usize = [
        Reached::ThroughItsOwnTable,
        Reached::ThroughATableNamedOutright,
        Reached::AStoredRoutine,
    ]
    .into_iter()
    .map(|reached| reaching(reached).len())
    .sum();

    assert!(others > 0);
    assert!(others < FORWARDERS.len() / 10);
}

#[test]
fn none_of_these_is_already_spoken_for_by_another_sweep() {
    for held in FORWARDERS.iter().take(200) {
        assert!(crate::frame_pads::pad_at(held.routine).is_none());
        assert!(crate::shim_routines::target_of(held.routine).is_none());
        assert!(crate::table_dispatchers::slot_of(held.routine).is_none());
        assert!(crate::stub_routines::pair_at(held.routine).is_none());
    }
}

#[test]
fn every_routine_is_listed_once() {
    let mut routines: Vec<u32> = FORWARDERS.iter().map(|held| held.routine).collect();
    let before = routines.len();
    routines.sort_unstable();
    routines.dedup();

    assert_eq!(routines.len(), before);
}
