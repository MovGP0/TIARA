use super::*;

#[test]
fn save_dialog_creation_uses_self_until_the_generator_is_attached() {
    let mut dialog = SaveDialogState::on_create();

    assert_eq!(dialog.caller, DialogCaller::DialogSelf);

    dialog.attach_generator_window();

    assert_eq!(dialog.caller, DialogCaller::GeneratorWindow);
}

#[test]
fn load_dialog_creation_uses_self_until_the_generator_is_attached() {
    let mut dialog = LoadDialogState::on_create();

    assert_eq!(dialog.caller, DialogCaller::DialogSelf);

    dialog.attach_generator_window();

    assert_eq!(dialog.caller, DialogCaller::GeneratorWindow);
}

#[test]
fn save_dispatches_two_picker_targets_and_all_other_indices_to_tina() {
    let mut dialog = SaveDialogState::default();
    assert_eq!(
        dialog.accept(),
        DialogAction::RequestPicker(PickerKind::SaveDefinition)
    );
    dialog.selected_index = 1;
    assert_eq!(
        dialog.accept(),
        DialogAction::RequestPicker(PickerKind::SaveSamples)
    );
    dialog.selected_index = -1;
    assert_eq!(dialog.accept(), DialogAction::TransferToTina);
}

#[test]
fn accepted_path_is_lowercased_bounded_and_stored_before_save_action() {
    let mut dialog = SaveDialogState::default();
    let _ = dialog.accept();
    let path = PathBuf::from(format!("C:/UPPER/{}.DSG", "A".repeat(100)));

    let action = dialog.picker_completed(Some(path));

    let DialogAction::SaveDefinition(path) = action else {
        panic!("expected definition save action");
    };
    assert!(path.0.len() <= LEGACY_PATH_BYTES);
    assert_eq!(path.0, path.0.to_ascii_lowercase());
    assert_eq!(dialog.remembered_path.as_ref(), Some(&path));
}

#[test]
fn nested_picker_cancel_closes_without_a_file_action() {
    let mut dialog = SaveDialogState::default();
    let _ = dialog.accept();

    assert_eq!(dialog.picker_completed(None), DialogAction::CloseSave);
    assert_eq!(dialog.remembered_path, None);
}

#[test]
fn load_uses_only_exact_zero_for_file_and_cancel_still_requests_refresh() {
    let mut dialog = LoadDialogState::default();
    assert_eq!(
        dialog.accept(),
        DialogAction::RequestPicker(PickerKind::LoadDefinition)
    );
    assert_eq!(LoadDialogState::cancel(), DialogAction::CloseLoadAndRefresh);
    dialog.selected_index = -1;
    assert_eq!(dialog.accept(), DialogAction::ReloadFromTina);
}
