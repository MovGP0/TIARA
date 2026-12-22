use super::*;

fn state() -> Result<FaultEditorState, FaultEditorError> {
    FaultEditorState::new(
        FaultMetadata {
            group_one_names: vec!["G1 A".to_owned(), "G1 B".to_owned()],
            group_two_names: vec!["G2 A".to_owned()],
        },
        &FaultChoices {
            group_one: vec![0, 1],
            group_two: vec![2],
        },
    )
}

#[test]
fn row_names_are_rebuilt_in_group_order_without_changing_choices() -> Result<(), FaultEditorError> {
    let mut state = state()?;
    let choices = state.staged_choices().clone();

    state.rebuild_row_names();

    assert_eq!(state.row_names(), ["G1 A", "G1 B", "G2 A"]);
    assert_eq!(state.staged_choices(), &choices);
    Ok(())
}

#[test]
fn reset_replaces_only_staged_values_with_code_four() -> Result<(), FaultEditorError> {
    let caller_choices = FaultChoices {
        group_one: vec![0, 1],
        group_two: vec![2],
    };
    let mut state = FaultEditorState::new(
        FaultMetadata {
            group_one_names: vec!["G1 A".to_owned(), "G1 B".to_owned()],
            group_two_names: vec!["G2 A".to_owned()],
        },
        &caller_choices,
    )?;

    state.reset_staged_choices();

    assert_eq!(
        state.staged_choices(),
        &FaultChoices {
            group_one: vec![RESET_SELECTOR_CODE, RESET_SELECTOR_CODE],
            group_two: vec![RESET_SELECTOR_CODE],
        }
    );
    assert_eq!(caller_choices.group_one, [0, 1]);
    assert_eq!(caller_choices.group_two, [2]);
    Ok(())
}

#[test]
fn staged_row_index_crosses_the_group_boundary() -> Result<(), FaultEditorError> {
    let mut state = state()?;

    state.set_staged_choice(2, 3)?;

    assert_eq!(state.staged_choice(2), Some(3));
    assert_eq!(state.staged_choices().group_one, [0, 1]);
    Ok(())
}

#[test]
fn commit_replaces_both_caller_groups() -> Result<(), FaultEditorError> {
    let mut state = state()?;
    state.set_staged_choice(0, 4)?;
    let mut caller_choices = FaultChoices {
        group_one: vec![9, 9, 9],
        group_two: vec![8, 8],
    };

    state.commit_to(&mut caller_choices);

    assert_eq!(caller_choices.group_one, [4, 1]);
    assert_eq!(caller_choices.group_two, [2]);
    Ok(())
}

#[test]
fn mismatched_metadata_and_values_are_rejected() {
    let result = FaultEditorState::new(
        FaultMetadata {
            group_one_names: vec!["G1 A".to_owned()],
            group_two_names: Vec::new(),
        },
        &FaultChoices::default(),
    );

    assert_eq!(result, Err(FaultEditorError::ChoiceCountMismatch));
}
