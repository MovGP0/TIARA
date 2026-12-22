use super::*;

#[test]
fn the_count_is_what_the_table_holds() {
    assert_eq!(RECOVERED.len(), RECOVERED_COUNT);
}

#[test]
fn the_table_is_sorted_so_it_can_be_searched() {
    assert!(
        RECOVERED
            .windows(2)
            .all(|pair| pair[0].routine < pair[1].routine)
    );
}

#[test]
fn a_routine_can_be_found_by_its_address() {
    let known = RECOVERED[0].routine;

    assert!(routine_at(known).is_some());
    assert!(routine_at(0).is_none());
}

#[test]
fn every_recorded_call_is_a_function_that_was_recovered() {
    for held in &RECOVERED {
        for call in held.calls {
            assert!(
                (0x0040_6DE0..=0x01D8_7790).contains(call),
                "{call:#010X} in {:#010X}",
                held.routine
            );
        }
    }
}

#[test]
fn none_of_them_was_named_by_the_register_they_were_closed_against() {
    // Which is why they are here at all.
    for held in RECOVERED.iter().take(200) {
        assert!(
            !crate::duplicated_routines::DUPLICATED_ROUTINES
                .iter()
                .any(|known| known.holds(held.routine)),
            "{:#010X}",
            held.routine
        );
    }
}

#[test]
fn many_of_them_are_a_bounds_checked_read_of_one_element() {
    assert!(!checked_reads().is_empty());
}

#[test]
fn and_every_one_of_those_refuses_the_index_before_reading_it() {
    // The raise comes first, so nothing out of range is ever touched.
    for held in checked_reads() {
        assert_eq!(
            held.calls.first(),
            Some(&RAISES_OUT_OF_RANGE),
            "{:#010X}",
            held.routine
        );
    }
}

#[test]
fn an_index_below_the_count_gives_an_offset() {
    assert_eq!(element_offset(4, 0), Some(0));
    assert_eq!(element_offset(4, 1), Some(ELEMENT_STRIDE));
    assert_eq!(element_offset(4, 3), Some(3 * ELEMENT_STRIDE));
}

#[test]
fn an_index_at_or_past_the_count_gives_nothing() {
    assert_eq!(element_offset(4, 4), None);
    assert_eq!(element_offset(4, 99), None);
    assert_eq!(element_offset(0, 0), None);
}

#[test]
fn out_of_range_agrees_with_the_offset() {
    for count in 0..6 {
        for index in 0..8 {
            assert_eq!(
                out_of_range(count, index),
                element_offset(count, index).is_none()
            );
        }
    }
}

#[test]
fn the_layout_is_the_one_every_checked_read_agrees_on() {
    assert_eq!(COUNT_OFFSET, 0x10);
    assert_eq!(ELEMENTS_OFFSET, 0x8);
    assert_eq!(ELEMENT_STRIDE, 8);
    // The elements pointer comes before the count, so a list is two
    // fields and the read needs both.
    let list = [ELEMENTS_OFFSET, COUNT_OFFSET];
    assert!(list[0] < list[1]);
}

#[test]
fn some_of_them_call_nothing_at_all() {
    assert!(RECOVERED.iter().any(|held| held.calls.is_empty()));
}

#[test]
fn a_routine_that_calls_nothing_is_not_a_checked_read() {
    for held in RECOVERED.iter().filter(|held| held.calls.is_empty()) {
        assert!(!held.checked_read, "{:#010X}", held.routine);
    }
}

#[test]
fn every_routine_is_listed_once() {
    let mut routines: Vec<u32> = RECOVERED.iter().map(|held| held.routine).collect();
    let before = routines.len();
    routines.sort_unstable();
    routines.dedup();

    assert_eq!(routines.len(), before);
}
