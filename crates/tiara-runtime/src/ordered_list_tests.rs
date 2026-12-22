use super::*;

fn list() -> OrderedList<&'static str> {
    OrderedList::new(vec!["A", "B", "C"])
}

#[test]
fn move_up_exchanges_one_row_and_keeps_moved_value_selected() {
    let mut list = list();
    list.select(Some(2));

    assert_eq!(list.move_selected_up(), MoveOutcome::Moved);
    assert_eq!(list.values(), ["A", "C", "B"]);
    assert_eq!(list.selected(), Some(1));
}

#[test]
fn move_down_exchanges_one_row_and_keeps_moved_value_selected() {
    let mut list = list();
    list.select(Some(0));

    assert_eq!(list.move_selected_down(), MoveOutcome::Moved);
    assert_eq!(list.values(), ["B", "A", "C"]);
    assert_eq!(list.selected(), Some(1));
}

#[test]
fn no_selection_is_a_noop_in_both_directions() {
    let mut list = list();

    assert_eq!(list.move_selected_up(), MoveOutcome::Unchanged);
    assert_eq!(list.move_selected_down(), MoveOutcome::Unchanged);
    assert_eq!(list.values(), ["A", "B", "C"]);
    assert_eq!(list.selected(), None);
}

#[test]
fn first_and_last_boundaries_are_noops() {
    let mut list = list();
    list.select(Some(0));
    assert_eq!(list.move_selected_up(), MoveOutcome::Unchanged);
    assert_eq!(list.selected(), Some(0));

    list.select(Some(2));
    assert_eq!(list.move_selected_down(), MoveOutcome::Unchanged);
    assert_eq!(list.values(), ["A", "B", "C"]);
    assert_eq!(list.selected(), Some(2));
}

#[test]
fn invalid_selection_becomes_no_selection() {
    let mut list = list();

    list.select(Some(10));

    assert_eq!(list.selected(), None);
    assert!(!list.can_move_up());
    assert!(!list.can_move_down());
}
