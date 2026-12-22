use super::OptionsDialog;

#[test]
fn fun_017ec230_copies_the_input_to_staging_and_checkbox() {
    let mut dialog = OptionsDialog::default();

    dialog.initialize_keep_cursor_position(true);

    assert!(dialog.staged_keep_cursor_position());
    assert!(dialog.keep_cursor_position_checked());

    dialog.initialize_keep_cursor_position(false);

    assert!(!dialog.staged_keep_cursor_position());
    assert!(!dialog.keep_cursor_position_checked());
}

#[test]
fn fun_017ec280_is_a_noop_for_existing_dialog_state() {
    let mut dialog = OptionsDialog::default();
    dialog.initialize_keep_cursor_position(true);

    dialog.on_create();

    assert!(dialog.staged_keep_cursor_position());
    assert!(dialog.keep_cursor_position_checked());
}

#[test]
fn fun_017ec290_stages_the_current_checkbox_value_only_on_accept() {
    let mut dialog = OptionsDialog::default();
    dialog.initialize_keep_cursor_position(false);

    dialog.update(super::Message::KeepCursorChanged(true));

    assert!(!dialog.staged_keep_cursor_position());
    assert!(dialog.keep_cursor_position_checked());

    dialog.update(super::Message::Accept);

    assert!(dialog.staged_keep_cursor_position());
    assert!(dialog.keep_cursor_position_checked());
}
