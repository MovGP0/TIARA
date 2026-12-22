use super::*;

#[test]
fn the_count_is_what_the_table_holds() {
    assert_eq!(LOOPING.len(), LOOPING_COUNT);
}

#[test]
fn the_table_is_sorted_so_it_can_be_searched() {
    assert!(
        LOOPING
            .windows(2)
            .all(|pair| pair[0].routine < pair[1].routine)
    );
}

#[test]
fn a_routine_can_be_found_by_its_address() {
    let known = LOOPING[0].routine;

    assert!(routine_at(known).is_some());
    assert!(routine_at(0).is_none());
}

#[test]
fn every_single_one_of_them_has_a_loop() {
    // Not a filter that was applied: it is what the shape turned out to be.
    for held in &LOOPING {
        assert!(loops_in(held) >= 1, "{:#010X}", held.routine);
    }
}

#[test]
fn none_of_these_is_in_either_of_the_other_two_tables() {
    for held in LOOPING.iter().take(400) {
        assert!(crate::nested_routines::routine_at(held.routine).is_none());
        assert!(crate::deeper_routines::routine_at(held.routine).is_none());
    }
}

#[test]
fn every_recorded_call_is_a_function_that_was_recovered() {
    for held in &LOOPING {
        for call in held.steps.iter().flat_map(|step| step.calls.iter()) {
            assert!(
                (FIRST_RECOVERED..=LAST_RECOVERED).contains(call),
                "{call:#010X} in {:#010X}",
                held.routine
            );
        }
    }
}

#[test]
fn the_depths_of_a_routine_only_ever_step_down_by_one() {
    for held in &LOOPING {
        let mut last = 0_u8;
        for step in held.steps {
            assert!(step.depth <= last + 1, "{:#010X}", held.routine);
            last = step.depth;
        }
    }
}

#[test]
fn most_of_the_loops_are_entered_only_on_a_condition() {
    // A loop here is something the routine decides to enter, not something
    // it always does.
    let guarded = guarded_loops().len();

    assert!(
        guarded * 2 > LOOPING.len(),
        "{guarded} of {}",
        LOOPING.len()
    );
}

#[test]
fn a_routine_with_a_loop_at_the_top_is_not_counted_as_guarded() {
    let open = LOOPING
        .iter()
        .find(|held| {
            held.steps
                .iter()
                .any(|step| step.depth == 0 && is_a_loop(step))
        })
        .expect("some routine loops at the top level");

    assert!(!loop_is_guarded(open));
}

#[test]
fn the_repeated_part_makes_the_smaller_share_of_the_calls() {
    // Most of what a routine here does is setting up and finishing.
    let share = share_of_calls_inside_a_loop();

    assert!(share > 0.0, "{share}");
    assert!(share < 0.5, "{share}");
}

#[test]
fn a_step_inside_a_loop_is_recognised_at_any_depth() {
    let held = LOOPING
        .iter()
        .find(|held| {
            held.steps
                .iter()
                .enumerate()
                .any(|(at, step)| step.depth >= 2 && sits_inside_a_loop(held, at))
        })
        .expect("some step sits two or more levels inside a loop");

    assert!(loops_in(held) >= 1);
}

#[test]
fn a_step_at_the_top_is_inside_nothing() {
    for held in LOOPING.iter().take(300) {
        assert!(!sits_inside_a_loop(held, 0));
    }
}

#[test]
fn the_do_form_is_the_commoner_of_the_two() {
    // Which says how the loop was rendered, not how it was written.
    let at_least_once = LOOPING
        .iter()
        .filter(|held| runs_at_least_once(held))
        .count();

    assert!(at_least_once * 2 > LOOPING.len(), "{at_least_once}");
}

#[test]
fn many_of_them_have_more_than_one_loop() {
    let several = LOOPING.iter().filter(|held| loops_in(held) > 1).count();

    assert!(several > 0);
    assert!(several < LOOPING.len() / 2);
}

#[test]
fn some_of_them_are_constructors() {
    assert!(!constructors().is_empty());
}

#[test]
fn and_in_every_one_the_two_halves_sit_in_different_steps() {
    // The fourth separate population in which this has held without a
    // single exception.
    for held in constructors() {
        assert!(halves_are_apart(held), "{:#010X}", held.routine);
    }
}

#[test]
fn every_routine_calls_something_somewhere() {
    for held in &LOOPING {
        assert!(
            held.steps.iter().any(|step| !step.calls.is_empty()),
            "{:#010X}",
            held.routine
        );
    }
}

#[test]
fn every_routine_is_listed_once() {
    let mut routines: Vec<u32> = LOOPING.iter().map(|held| held.routine).collect();
    let before = routines.len();
    routines.sort_unstable();
    routines.dedup();

    assert_eq!(routines.len(), before);
}
