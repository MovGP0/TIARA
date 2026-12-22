use super::{CloseDisposition, CurveCategory, CurveDescriptor, CurveListManager, Message, Window};

fn curves() -> Vec<CurveDescriptor> {
    vec![
        CurveDescriptor::new("i", "I_R1"),
        CurveDescriptor::new("vp", "VP1"),
        CurveDescriptor::new("v", "V_OUT"),
        CurveDescriptor::new("user", "Formula").with_category(CurveCategory::UserDefined),
        CurveDescriptor::new("measurement", "Power").with_category(CurveCategory::Measurement),
    ]
}

#[test]
fn every_curve_category_has_the_recovered_label() {
    let cases = [
        (CurveCategory::Current, "Currents"),
        (CurveCategory::NodalVoltage, "Nodal Voltages"),
        (CurveCategory::OtherVoltage, "Other Voltages"),
        (CurveCategory::UserDefined, "User defined"),
        (CurveCategory::Output, "Outputs"),
        (CurveCategory::Measurement, "Measurement"),
    ];

    for (category, expected) in cases {
        assert_eq!(category.label(), expected);
    }
}

#[test]
fn inventory_copy_preserves_order_and_object_identity() {
    let mut window = Window::default();
    window.copy_available_curve_inventory(curves());
    window.rebuild_filtered_checklist();

    assert_eq!(
        window.visible_curve_names(),
        vec!["I_R1", "VP1", "V_OUT", "Formula"]
    );
}

#[test]
fn create_initializes_owned_helpers_guard_and_help_context() {
    let window = Window::default();

    assert!(window.initialization_guard.is_on());
    assert_eq!(window.helpers_allocated, 4);
    assert!(window.editor_cleanup_enabled.is_on());
    assert_eq!(window.help_context, 0x21e);
}

#[test]
fn show_applies_save_all_state_and_releases_initialization_guard() {
    let mut window = Window::default();
    window.copy_available_curve_inventory(curves());

    window.show_form(false);

    assert!(!window.initialization_guard.is_on());
    assert!(
        !window
            .available_categories
            .contains(&CurveCategory::Current)
    );
    assert!(
        window
            .available_categories
            .contains(&CurveCategory::UserDefined)
    );
    assert_eq!(window.visible_curve_names(), vec!["Formula"]);
    assert_eq!(window.editor_refresh_generation, 1);
}

#[test]
fn category_and_text_filters_form_a_union_and_use_case_insensitive_substrings() {
    let mut window = Window::new(curves(), Vec::<String>::new());
    for category in [
        CurveCategory::Current,
        CurveCategory::NodalVoltage,
        CurveCategory::OtherVoltage,
        CurveCategory::UserDefined,
        CurveCategory::Output,
    ] {
        window.set_category_enabled(category, false);
    }
    window.update(Message::CategoryChanged(CurveCategory::Measurement, true));
    window.update(Message::FilterTextChanged("owe".to_owned()));

    assert_eq!(window.visible_curve_names(), vec!["Power"]);
}

#[test]
fn filtered_out_curves_are_not_explicit_removals() {
    let mut window = Window::new(curves(), ["i".to_owned(), "vp".to_owned()]);

    window.update(Message::CategoryChanged(CurveCategory::Current, false));

    assert!(window.diagram_curve_ids().contains("i"));
    assert!(window.diagram_curve_ids().contains("vp"));
    let synchronization = window.last_synchronization().expect("synchronization");
    assert!(
        !synchronization
            .unchecked_visible_curve_ids
            .contains(&"i".to_owned())
    );
}

#[test]
fn checklist_click_applies_all_visible_checks_and_persists() {
    let mut window = Window::new(curves(), ["i".to_owned()]);

    window.update(Message::CurveChecked(1, true));
    window.update(Message::CurveChecked(0, false));

    assert!(!window.diagram_curve_ids().contains("i"));
    assert!(window.diagram_curve_ids().contains("vp"));
    assert_eq!(window.redraw_generation(), 2);
    assert_eq!(window.persistence_generation(), 2);
}

#[test]
fn synchronization_guards_keep_the_diagram_unchanged() {
    let mut window = Window::new(curves(), ["i".to_owned()]);
    window.set_current_diagram_available(false);

    window.update(Message::CurveChecked(0, false));

    assert!(window.diagram_curve_ids().contains("i"));
    assert_eq!(window.redraw_generation(), 0);
    assert_eq!(window.persistence_generation(), 0);
}

#[test]
fn check_all_and_check_first_apply_only_the_visible_subset() {
    let mut window = Window::new(curves(), ["measurement".to_owned()]);

    window.update(Message::CheckAll);
    assert!(window.diagram_curve_ids().contains("i"));
    assert!(window.diagram_curve_ids().contains("measurement"));

    window.update(Message::CheckFirst);
    assert!(window.diagram_curve_ids().contains("i"));
    assert!(!window.diagram_curve_ids().contains("vp"));
    assert!(window.diagram_curve_ids().contains("measurement"));
}

#[test]
fn empty_check_commands_are_noops() {
    let mut window = Window::new(Vec::new(), Vec::<String>::new());

    window.check_all_filtered_curves();
    window.check_first_filtered_curve();

    assert_eq!(window.redraw_generation(), 0);
    assert_eq!(window.persistence_generation(), 0);
}

#[test]
fn ok_and_cancel_request_the_same_non_transactional_close() {
    let mut ok_window = Window::default();
    ok_window.update(Message::Ok);
    assert!(ok_window.close_requested());

    let mut cancel_window = Window::default();
    cancel_window.update(Message::Cancel);
    assert!(cancel_window.close_requested());
}

#[test]
fn close_cleanup_releases_helpers_and_respects_the_editor_cleanup_guard() {
    let mut window = Window::new(curves(), Vec::<String>::new());
    window.set_editor_cleanup_enabled(false);

    assert_eq!(window.close(true), CloseDisposition::Release);

    assert_eq!(window.helpers_allocated, 0);
    assert!(window.master_curves.is_empty());
    assert!(window.visible_rows.is_empty());
    assert!(!window.editor_interaction_ended.is_on());
    assert_eq!(window.editor_refresh_generation, 2);
}

#[test]
fn manager_enforces_one_modeless_window_and_active_plot_guard() {
    let mut manager = CurveListManager::default();

    assert!(!manager.open_for_plot(false, curves(), Vec::<String>::new()));
    assert!(manager.open_for_plot(true, curves(), Vec::<String>::new()));
    assert!(!manager.open_for_plot(true, curves(), Vec::<String>::new()));
    assert_eq!(manager.close(true), CloseDisposition::Release);
    assert_eq!(manager.close(true), CloseDisposition::KeepOpen);
}
