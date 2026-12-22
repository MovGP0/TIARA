use super::*;

#[test]
fn destroy_refreshes_current_list_clears_selection_and_schedules_release() {
    let mut controller = Controller::new(7, 42);
    let mut owner = SchematicEditorOwner {
        current_drawing_list_id: Some(42),
        active_controller_id: Some(7),
    };
    let mut list = DrawingList {
        id: 42,
        refresh_generation: 3,
        selected_object: Some(99),
    };

    let (summary, _release_task) = controller.destroy(&mut owner, &mut list);

    assert_eq!(
        summary,
        DestructionSummary {
            drawing_list_refreshed: CleanupEffect::Applied,
            selection_cleared: CleanupEffect::Applied,
            release_scheduled: CleanupEffect::Applied,
            owner_registration_removed: CleanupEffect::Applied,
        }
    );
    assert_eq!(list.refresh_generation, 4);
    assert!(list.selected_object.is_none());
    assert!(owner.active_controller_id.is_none());
    assert_eq!(
        controller.dialog_lifecycle(),
        DialogLifecycle::ReleasePending
    );
}

#[test]
fn destroy_does_not_touch_a_stale_or_replaced_drawing_list() {
    let mut controller = Controller::new(7, 42);
    let mut owner = SchematicEditorOwner {
        current_drawing_list_id: Some(43),
        active_controller_id: Some(7),
    };
    let mut list = DrawingList {
        id: 42,
        refresh_generation: 3,
        selected_object: Some(99),
    };

    let (summary, _release_task) = controller.destroy(&mut owner, &mut list);

    assert_eq!(summary.drawing_list_refreshed, CleanupEffect::Skipped);
    assert_eq!(summary.selection_cleared, CleanupEffect::Skipped);
    assert_eq!(list.refresh_generation, 3);
    assert_eq!(list.selected_object, Some(99));
    assert_eq!(summary.release_scheduled, CleanupEffect::Applied);
    assert_eq!(summary.owner_registration_removed, CleanupEffect::Applied);
}

#[test]
fn base_cleanup_does_not_remove_a_newer_controller() {
    let mut controller = Controller::new(7, 42);
    let mut owner = SchematicEditorOwner {
        current_drawing_list_id: Some(42),
        active_controller_id: Some(8),
    };
    let mut list = DrawingList {
        id: 42,
        selected_object: None,
        ..DrawingList::default()
    };

    let (summary, _release_task) = controller.destroy(&mut owner, &mut list);

    assert_eq!(summary.owner_registration_removed, CleanupEffect::Skipped);
    assert_eq!(owner.active_controller_id, Some(8));
}

#[test]
fn deferred_message_finishes_release_and_repeated_destroy_is_a_noop() {
    let mut controller = Controller::new(7, 42);
    let mut owner = SchematicEditorOwner::default();
    let mut list = DrawingList::default();
    let (_summary, _release_task) = controller.destroy(&mut owner, &mut list);

    controller.update(Message::CompleteDeferredRelease);
    assert_eq!(controller.dialog_lifecycle(), DialogLifecycle::Released);
    let (summary, _task) = controller.destroy(&mut owner, &mut list);
    assert_eq!(summary, DestructionSummary::default());
    assert_eq!(controller.dialog_lifecycle(), DialogLifecycle::Released);
}
