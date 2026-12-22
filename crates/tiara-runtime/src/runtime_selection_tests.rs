use super::*;

#[test]
fn new_selection_starts_clear_for_every_runtime_row() {
    let selection = RuntimeSelection::new(4);

    assert_eq!(selection.flags(), [false, false, false, false]);
    assert!(selection.selected_indices().is_empty());
}

#[test]
fn select_all_sets_every_runtime_row_and_is_idempotent() {
    let mut selection = RuntimeSelection::from_flags(vec![false, true, false]);

    assert_eq!(selection.select_all(), SelectionOutcome::Changed);
    assert_eq!(selection.flags(), [true, true, true]);
    assert_eq!(selection.select_all(), SelectionOutcome::Unchanged);
}

#[test]
fn clear_all_clears_every_runtime_row_and_is_idempotent() {
    let mut selection = RuntimeSelection::from_flags(vec![true, false, true]);

    assert_eq!(selection.clear_all(), SelectionOutcome::Changed);
    assert_eq!(selection.flags(), [false, false, false]);
    assert_eq!(selection.clear_all(), SelectionOutcome::Unchanged);
}

#[test]
fn invert_all_twice_restores_the_mixed_selection() {
    let initial = vec![true, false, false, true];
    let mut selection = RuntimeSelection::from_flags(initial.clone());

    assert_eq!(selection.invert_all(), SelectionOutcome::Changed);
    assert_eq!(selection.flags(), [false, true, true, false]);
    assert_eq!(selection.invert_all(), SelectionOutcome::Changed);
    assert_eq!(selection.flags(), initial);
}

#[test]
fn bulk_operations_are_noops_for_an_empty_runtime_list() {
    let mut selection = RuntimeSelection::new(0);

    assert_eq!(selection.select_all(), SelectionOutcome::Unchanged);
    assert_eq!(selection.clear_all(), SelectionOutcome::Unchanged);
    assert_eq!(selection.invert_all(), SelectionOutcome::Unchanged);
    assert!(selection.is_empty());
}

#[test]
fn invalid_manual_row_index_is_a_noop() {
    let mut selection = RuntimeSelection::new(2);

    assert_eq!(selection.set(5, true), SelectionOutcome::Unchanged);
    assert_eq!(selection.len(), 2);
    assert_eq!(selection.flags(), [false, false]);
}
