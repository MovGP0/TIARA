use super::*;

#[test]
fn form_create_mirrors_children_for_right_to_left_layout() {
    let mut dialog = PasswordDialog::default();

    dialog.form_create(true);

    assert!(dialog.children_mirrored);
}

#[test]
fn form_create_keeps_default_layout_for_left_to_right() {
    let mut dialog = PasswordDialog {
        children_mirrored: true,
        ..PasswordDialog::default()
    };

    dialog.form_create(false);

    assert!(!dialog.children_mirrored);
}

#[test]
fn update_routes_every_password_message_and_builds_the_view() {
    let mut dialog = PasswordDialog::default();

    drop(dialog.update(Message::PasswordChanged("secret".to_owned())));
    drop(dialog.update(Message::Submit));
    drop(dialog.update(Message::Cancel));
    drop(dialog.view());

    assert_eq!(dialog.password, "secret");
    assert!(dialog.submitted);
    assert!(dialog.cancelled);
}
