use super::*;

#[test]
fn form_create_mirrors_children_for_right_to_left_layout() {
    let mut dialog = InheritErrorDialog::default();

    dialog.form_create(true);

    assert!(dialog.children_mirrored);
    assert_eq!(dialog.resolution, DuplicateResolution::Delete);
}

#[test]
fn form_create_keeps_default_layout_for_left_to_right() {
    let mut dialog = InheritErrorDialog {
        children_mirrored: true,
        ..InheritErrorDialog::default()
    };

    dialog.form_create(false);

    assert!(!dialog.children_mirrored);
}

#[test]
fn warning_image_fills_background_and_centers_external_icon() {
    assert_eq!(
        InheritErrorDialog::warning_image([44, 36], [32, 32]),
        WarningImagePresentation {
            fill_background: true,
            icon_index: 0,
            icon_enabled: true,
            icon_position: [6, 2],
        }
    );
}

#[test]
fn update_routes_every_inherit_error_message_and_builds_the_view() {
    let mut dialog = InheritErrorDialog::default();

    drop(dialog.update(Message::ResolutionChanged(DuplicateResolution::Rename)));
    drop(dialog.update(Message::Submit));
    drop(dialog.update(Message::Cancel));
    drop(dialog.view());

    assert_eq!(dialog.resolution, DuplicateResolution::Rename);
    assert!(dialog.submitted);
    assert!(dialog.cancelled);
}
