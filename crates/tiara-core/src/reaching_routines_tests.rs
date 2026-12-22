use super::*;

#[test]
fn the_count_is_what_the_table_holds() {
    assert_eq!(REACHING.len(), REACHING_COUNT);
}

#[test]
fn the_table_is_sorted_so_it_can_be_searched() {
    assert!(
        REACHING
            .windows(2)
            .all(|pair| pair[0].routine < pair[1].routine)
    );
}

#[test]
fn a_routine_can_be_found_by_its_address() {
    let known = REACHING[0].routine;

    assert!(reaching_at(known).is_some());
    assert!(reaching_at(0).is_none());
}

#[test]
fn every_routine_takes_at_least_one_step_and_not_many() {
    for held in &REACHING {
        assert!(!held.steps.is_empty(), "{:#010X}", held.routine);
        assert!(held.steps.len() <= 6, "{:#010X}", held.routine);
    }
}

#[test]
fn most_of_them_are_a_single_step() {
    let one = REACHING.iter().filter(|held| held.steps.len() == 1).count();

    assert!(one * 2 > REACHING.len(), "{one} of {}", REACHING.len());
}

#[test]
fn most_steps_go_through_the_table_of_what_the_routine_was_handed() {
    // A routine answering for itself in a way its own name cannot express.
    assert_eq!(ways()[0].0, Through::ItsOwnTable);
}

#[test]
fn and_the_next_most_go_through_something_it_holds() {
    assert_eq!(ways()[1].0, Through::AFieldsTable);
}

#[test]
fn reaching_for_a_table_named_outright_is_the_rarest_of_the_three() {
    let counted = ways();

    assert_eq!(counted[counted.len() - 1].0, Through::ATableNamedOutright);
}

#[test]
fn every_way_of_reaching_is_used_by_some_routine() {
    for (through, _) in ways() {
        assert!(!going_through(through).is_empty(), "{through:?}");
    }
}

#[test]
fn every_slot_is_a_whole_number_of_addresses() {
    for held in REACHING.iter().flat_map(|held| held.steps.iter()) {
        assert_eq!(held.at % 8, 0, "{}", held.at);
    }
}

#[test]
fn a_few_slots_account_for_a_good_share_of_the_steps() {
    let busiest = busiest_slots(5);

    assert!(busiest[0].1 > 20, "{busiest:?}");
    assert!(busiest[0].1 >= busiest[4].1);
}

#[test]
fn none_of_these_is_already_spoken_for_by_another_sweep() {
    for held in REACHING.iter().take(200) {
        assert!(crate::straight_line_routines::sequence_of(held.routine).is_none());
        assert!(crate::forwarding_routines::forwarder_at(held.routine).is_none());
        assert!(crate::table_dispatchers::slot_of(held.routine).is_none());
        assert!(crate::small_computations::computation_at(held.routine).is_none());
    }
}

#[test]
fn every_routine_is_listed_once() {
    let mut routines: Vec<u32> = REACHING.iter().map(|held| held.routine).collect();
    let before = routines.len();
    routines.sort_unstable();
    routines.dedup();

    assert_eq!(routines.len(), before);
}
