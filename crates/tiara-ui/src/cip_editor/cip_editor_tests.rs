use super::*;

fn object(category: u8, type_code: u8, display_name: &str) -> CandidateObject {
    CandidateObject {
        category,
        type_code,
        display_name: display_name.to_owned(),
    }
}

fn populate(window: &mut Window, caller_selection: &mut Vec<String>) {
    let _task = window.update(
        Message::PopulateCandidates(vec![
            object(4, 0x0B, "L1"),
            object(3, 0x6E, "wrong category"),
            object(4, 0x01, "wrong type"),
            object(4, 0x6E, "L2"),
            object(4, 0xCC, ""),
            object(4, 0xD6, "L3"),
            object(4, 0xE0, "L4"),
        ]),
        caller_selection,
    );
}

#[test]
fn population_filters_candidates_and_restores_matching_rows() {
    let mut window = Window::default();
    let mut caller_selection = vec!["missing".to_owned(), "L3".to_owned(), "L1".to_owned()];

    populate(&mut window, &mut caller_selection);

    assert_eq!(window.candidate_names(), ["L1", "L2", "L3", "L4"]);
    assert_eq!(window.selected_rows(), [true, false, true, false]);
    assert!(!window.ok_enabled());
    assert_eq!(
        caller_selection,
        ["missing".to_owned(), "L3".to_owned(), "L1".to_owned()]
    );
}

#[test]
fn idle_enables_ok_only_after_more_than_one_row_is_selected() {
    let mut window = Window::default();
    let mut caller_selection = Vec::new();
    populate(&mut window, &mut caller_selection);

    let _task = window.update(
        Message::CandidateSelectionChanged {
            index: 0,
            selected: true,
        },
        &mut caller_selection,
    );
    assert!(!window.ok_enabled());
    let _task = window.update(Message::ApplicationIdle, &mut caller_selection);
    assert!(!window.ok_enabled());
    let _task = window.update(
        Message::CandidateSelectionChanged {
            index: 3,
            selected: true,
        },
        &mut caller_selection,
    );
    assert!(!window.ok_enabled());
    let _task = window.update(Message::ApplicationIdle, &mut caller_selection);

    assert!(window.ok_enabled());
}

#[test]
fn accept_replaces_the_caller_list_in_candidate_order() {
    let mut window = Window::default();
    let mut caller_selection = vec!["old".to_owned()];
    populate(&mut window, &mut caller_selection);
    let _task = window.update(
        Message::CandidateSelectionChanged {
            index: 3,
            selected: true,
        },
        &mut caller_selection,
    );
    let _task = window.update(
        Message::CandidateSelectionChanged {
            index: 1,
            selected: true,
        },
        &mut caller_selection,
    );

    let _task = window.update(Message::Accept, &mut caller_selection);

    assert_eq!(caller_selection, ["L2".to_owned(), "L4".to_owned()]);
    assert!(window.accepted());
    assert!(!window.cancelled());
}

#[test]
fn direct_accept_does_not_repeat_the_idle_selection_gate() {
    let mut window = Window::default();
    let mut caller_selection = vec!["old".to_owned()];
    populate(&mut window, &mut caller_selection);
    let _task = window.update(
        Message::CandidateSelectionChanged {
            index: 2,
            selected: true,
        },
        &mut caller_selection,
    );
    assert!(!window.ok_enabled());

    let _task = window.update(Message::Accept, &mut caller_selection);

    assert_eq!(caller_selection, ["L3".to_owned()]);
    assert!(window.accepted());
}

#[test]
fn cancel_keeps_the_caller_owned_list_unchanged() {
    let mut window = Window::default();
    let mut caller_selection = vec!["L2".to_owned(), "legacy".to_owned()];
    populate(&mut window, &mut caller_selection);
    let original = caller_selection.clone();
    let _task = window.update(
        Message::CandidateSelectionChanged {
            index: 0,
            selected: true,
        },
        &mut caller_selection,
    );

    let _task = window.update(Message::Cancel, &mut caller_selection);

    assert_eq!(caller_selection, original);
    assert!(window.cancelled());
    assert!(!window.accepted());
}
