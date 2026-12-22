use super::*;

fn window() -> Window<String> {
    Window::with_selection(
        vec![
            "Runtime A".to_owned(),
            "Runtime B".to_owned(),
            "Runtime C".to_owned(),
        ],
        vec![false, true, false],
    )
    .expect("row and selection counts must match")
}

#[test]
fn select_all_changes_only_flags_for_all_runtime_rows() {
    let mut window = window();
    let rows = window.rows().to_vec();

    assert_eq!(window.update(Message::SelectAll), SelectionOutcome::Changed);
    assert_eq!(window.selection_flags(), [true, true, true]);
    assert_eq!(window.rows(), rows);
}

#[test]
fn select_none_clears_all_runtime_rows() {
    let mut window = window();

    assert_eq!(
        window.update(Message::SelectNone),
        SelectionOutcome::Changed
    );
    assert_eq!(window.selection_flags(), [false, false, false]);
    assert!(window.selected_indices().is_empty());
}

#[test]
fn invert_twice_restores_original_runtime_row_flags() {
    let mut window = window();
    let original = window.selection_flags().to_vec();

    assert_eq!(window.update(Message::Invert), SelectionOutcome::Changed);
    assert_eq!(window.selection_flags(), [true, false, true]);
    assert_eq!(window.update(Message::Invert), SelectionOutcome::Changed);
    assert_eq!(window.selection_flags(), original);
}

#[test]
fn empty_runtime_list_bulk_messages_are_noops() {
    let mut window = Window::<String>::new(Vec::new());

    assert_eq!(
        window.update(Message::SelectAll),
        SelectionOutcome::Unchanged
    );
    assert_eq!(
        window.update(Message::SelectNone),
        SelectionOutcome::Unchanged
    );
    assert_eq!(window.update(Message::Invert), SelectionOutcome::Unchanged);
    assert!(window.rows().is_empty());
    assert!(window.selection_flags().is_empty());
}

#[test]
fn invalid_row_message_is_a_noop() {
    let mut window = window();

    assert_eq!(
        window.update(Message::SetRow {
            index: 9,
            selected: true,
        }),
        SelectionOutcome::Unchanged
    );
    assert_eq!(window.selection_flags(), [false, true, false]);
}

#[test]
fn mismatched_runtime_rows_and_flags_are_rejected() {
    assert!(Window::with_selection(vec!["A", "B"], vec![true]).is_none());
}
