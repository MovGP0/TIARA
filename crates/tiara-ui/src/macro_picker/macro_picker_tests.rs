use super::{
    ColumnAlignment, CustomDrawStage, DrawBounds, HeaderSection, HelpEventResult, Message,
    ShapeSelectorAdapter, Window, WindowConstraints,
};
use tiara_core::macro_picker::{CatalogFilter, MacroDevice, MacroShape, PickerMode, PickerView};

#[derive(Default)]
struct Selector {
    result: Option<MacroShape>,
    calls: Vec<(String, String)>,
}

impl ShapeSelectorAdapter for Selector {
    fn select_shape(&mut self, device: &MacroDevice, current_shape: &str) -> Option<MacroShape> {
        self.calls
            .push((device.name.clone(), current_shape.to_owned()));
        self.result.clone()
    }
}

fn devices() -> Vec<MacroDevice> {
    vec![
        MacroDevice {
            name: "NAND".to_owned(),
            manufacturer: "Acme".to_owned(),
            subgroup: "Logic".to_owned(),
            category: "Digital".to_owned(),
            internal: false,
            shapes: vec![MacroShape::new("DIP14", "Through-hole")],
        },
        MacroDevice {
            name: "OPAMP".to_owned(),
            manufacturer: "Acme".to_owned(),
            subgroup: "Amplifiers".to_owned(),
            category: "Analog".to_owned(),
            internal: false,
            shapes: Vec::new(),
        },
        MacroDevice {
            name: "NOR".to_owned(),
            manufacturer: "Other".to_owned(),
            subgroup: "Logic".to_owned(),
            category: "Digital".to_owned(),
            internal: false,
            shapes: Vec::new(),
        },
    ]
}

fn window(view: PickerView, mode: PickerMode) -> Window {
    Window::new(
        devices(),
        CatalogFilter::Named("Digital".to_owned()),
        mode,
        view,
    )
}

#[test]
fn update_routes_filters_and_both_views_build() {
    let mut list = window(PickerView::List, PickerMode(0));
    drop(list.update(Message::ManufacturerChanged("Acme".to_owned())));
    drop(list.update(Message::SubgroupChanged("Logic".to_owned())));
    drop(list.update(Message::ShowAllComponents(true)));
    let _ = list.view();

    let tree = window(PickerView::Tree, PickerMode(0));
    let _ = tree.view();
}

#[test]
fn create_fixes_width_sets_minimum_height_and_initializes_helpers() {
    let mut window = window(PickerView::List, PickerMode(0));
    window.help_topic = "stale help topic".to_owned();
    window.working_items = vec!["stale row".to_owned()];

    window.on_create(340, 345);

    assert_eq!(
        window.constraints(),
        WindowConstraints {
            min_width: 340,
            min_height: 345,
            max_width: Some(340),
            max_height: None,
        }
    );
    assert_eq!(window.help_context(), 1);
    assert!(window.catalog_ready());
    assert!(window.help_topic.is_empty());
    assert!(window.working_items.is_empty());
}

#[test]
fn create_message_routes_the_current_form_dimensions() {
    let mut window = window(PickerView::Tree, PickerMode(0));

    drop(window.update(Message::Created {
        width: 332,
        height: 317,
    }));

    assert_eq!(window.constraints().min_width, 332);
    assert_eq!(window.constraints().max_width, Some(332));
    assert_eq!(window.constraints().min_height, 317);
}

#[test]
fn destroy_releases_owned_working_items_and_is_repeatable() {
    let mut window = window(PickerView::List, PickerMode(0));
    window.working_items = vec!["first".to_owned(), "second".to_owned()];

    drop(window.update(Message::Destroyed));
    assert!(window.working_items.is_empty());

    window.on_destroy();
    assert!(window.working_items.is_empty());
}

#[test]
fn show_restores_exact_remembered_manufacturer_and_refreshes_position() {
    let mut window = window(PickerView::List, PickerMode(0));

    window.on_show("Other");

    assert_eq!(window.manufacturer_items, ["All", "Acme", "Other"]);
    assert_eq!(window.selected_manufacturer(), "Other");
    assert_eq!(window.filtered_device_names(), ["NOR"]);
    assert_eq!(window.position_text(), "1/1");
    assert!(window.manufacturer_enabled());
}

#[test]
fn show_uses_all_fallback_when_remembered_manufacturer_is_missing() {
    let mut window = window(PickerView::Tree, PickerMode(0));

    drop(window.update(Message::Shown {
        remembered_manufacturer: "Missing".to_owned(),
    }));

    assert_eq!(window.selected_manufacturer(), "All");
    assert_eq!(window.filtered_device_names(), ["NAND", "NOR"]);
    assert_eq!(window.position_text(), "1/2");
}

#[test]
fn show_disables_manufacturer_selector_for_empty_catalog_result() {
    let mut window = Window::new(
        Vec::new(),
        CatalogFilter::Named("Digital".to_owned()),
        PickerMode(0),
        PickerView::List,
    );

    window.on_show("");

    assert!(!window.manufacturer_enabled());
    assert_eq!(window.selected_manufacturer(), "All");
    assert_eq!(window.position_text(), "0/0");
}

#[test]
fn list_and_tree_position_updates_obey_visibility_and_empty_selection() {
    let mut list = window(PickerView::List, PickerMode(0));
    drop(list.update(Message::ListSelected(Some(1))));
    assert_eq!(list.position_text(), "2/2");
    drop(list.update(Message::TreeSelected(None)));
    assert_eq!(list.position_text(), "2/2");

    let mut tree = window(PickerView::Tree, PickerMode(0));
    drop(tree.update(Message::TreeSelected(None)));
    assert_eq!(tree.position_text(), "0/2");
    drop(tree.update(Message::ListSelected(Some(1))));
    assert_eq!(tree.position_text(), "0/2");
}

#[test]
fn manufacturer_and_subgroup_filters_refresh_devices_and_remember_selection() {
    let mut window = window(PickerView::List, PickerMode(0));
    window.apply_manufacturer_filter("Acme".to_owned());
    assert_eq!(window.filtered_device_names(), ["NAND"]);
    assert_eq!(window.subgroup_items(), ["All", "Logic"]);
    assert_eq!(window.remembered_manufacturer(), "Acme");
    window.apply_subgroup_filter("Logic".to_owned());
    assert_eq!(window.filtered_device_names(), ["NAND"]);
    window.apply_manufacturer_filter("All".to_owned());
    assert_eq!(window.filtered_device_names(), ["NAND", "NOR"]);
}

#[test]
fn shared_ok_and_help_fallback_return_modal_accept() {
    let mut ok = window(PickerView::List, PickerMode(0));
    drop(ok.update(Message::Accept));
    assert_eq!(ok.modal_result(), Some(1));
    assert!(!ok.is_visible());

    let mut help = window(PickerView::List, PickerMode(0));
    drop(help.update(Message::HelpFallback));
    assert_eq!(help.modal_result(), Some(1));
}

#[test]
fn list_double_click_uses_shared_modal_accept_transition() {
    let mut window = window(PickerView::List, PickerMode(0));

    drop(window.update(Message::ListDoubleClicked));

    assert_eq!(window.modal_result(), Some(1));
    assert!(!window.is_visible());
}

#[test]
fn tree_double_click_uses_shared_modal_accept_transition() {
    let mut window = window(PickerView::Tree, PickerMode(0));

    drop(window.update(Message::TreeDoubleClicked));

    assert_eq!(window.modal_result(), Some(1));
    assert!(!window.is_visible());
}

#[test]
fn list_key_prefix_selects_and_requests_matching_row_visibility() {
    let mut window = window(PickerView::List, PickerMode(0));

    assert!(window.list_key_pressed('n', 100));
    assert!(window.list_key_pressed('o', 2_100));

    assert_eq!(window.type_search_prefix(), "no");
    assert_eq!(window.ensure_visible_index(), Some(1));
    assert_eq!(window.position_text(), "2/2");
}

#[test]
fn list_key_prefix_resets_only_after_more_than_two_seconds() {
    let mut window = window(PickerView::List, PickerMode(0));
    window.list_key_pressed('n', 100);
    window.list_key_pressed('a', 2_100);
    assert_eq!(window.type_search_prefix(), "na");

    window.list_key_pressed('n', 4_101);

    assert_eq!(window.type_search_prefix(), "n");
    assert_eq!(window.ensure_visible_index(), Some(0));
}

#[test]
fn clear_and_unsupported_keys_are_not_consumed() {
    let mut window = window(PickerView::List, PickerMode(0));
    window.list_key_pressed('n', 100);

    drop(window.update(Message::ListKeyPressed {
        character: '\u{8}',
        timestamp_ms: 200,
    }));
    assert_eq!(window.type_search_prefix(), "");
    assert!(!window.last_key_consumed());

    drop(window.update(Message::ListKeyPressed {
        character: '\u{100}',
        timestamp_ms: 300,
    }));
    assert!(!window.last_key_consumed());
}

#[test]
fn list_key_prefix_is_capped_at_fifty_characters() {
    let mut window = window(PickerView::List, PickerMode(0));

    for timestamp_ms in 1..=55 {
        assert!(window.list_key_pressed('a', timestamp_ms));
    }

    assert_eq!(window.type_search_prefix().chars().count(), 50);
}

#[test]
fn non_post_paint_keeps_default_flags_without_custom_text() {
    let sections = [HeaderSection {
        width: 120,
        alignment: ColumnAlignment::Left,
    }];

    let plan =
        Window::tree_item_draw_plan(CustomDrawStage::PrePaint, 10, 30, &sections, "secondary");

    assert!(plan.paint_images);
    assert!(plan.default_draw);
    assert!(!plan.white_text_background);
    assert!(plan.text_operations.is_empty());
}

#[test]
fn post_paint_skips_first_section_and_applies_alignment_insets() {
    let sections = [
        HeaderSection {
            width: 100,
            alignment: ColumnAlignment::Left,
        },
        HeaderSection {
            width: 80,
            alignment: ColumnAlignment::Left,
        },
        HeaderSection {
            width: 70,
            alignment: ColumnAlignment::Right,
        },
        HeaderSection {
            width: 60,
            alignment: ColumnAlignment::Center,
        },
    ];

    let plan =
        Window::tree_item_draw_plan(CustomDrawStage::PostPaint, 12, 32, &sections, "secondary");

    assert!(plan.white_text_background);
    assert_eq!(plan.text_operations.len(), 3);
    assert_eq!(
        plan.text_operations[0].bounds,
        DrawBounds {
            left: 102,
            top: 12,
            right: 180,
            bottom: 32,
        }
    );
    assert_eq!(plan.text_operations[1].bounds.left, 180);
    assert_eq!(plan.text_operations[1].bounds.right, 248);
    assert_eq!(plan.text_operations[2].bounds.left, 252);
    assert_eq!(plan.text_operations[2].bounds.right, 308);
    assert!(
        plan.text_operations
            .iter()
            .all(|operation| operation.text == "secondary")
    );
}

#[test]
fn help_suppresses_default_and_queues_exact_nonempty_topic() {
    let mut window = window(PickerView::List, PickerMode(0));
    window.set_help_topic("$https://example.invalid/help");

    let result = window.on_help();

    assert_eq!(
        result,
        HelpEventResult {
            handled: true,
            call_default_help: false,
        }
    );
    assert_eq!(window.help_requests(), ["$https://example.invalid/help"]);
    assert_eq!(
        window.take_help_requests(),
        ["$https://example.invalid/help"]
    );
    assert!(window.help_requests().is_empty());
}

#[test]
fn empty_help_topic_is_handled_without_host_request() {
    let mut window = window(PickerView::Tree, PickerMode(0));

    drop(window.update(Message::HelpRequested));

    assert!(window.help_requests().is_empty());
}

#[test]
fn shape_selector_is_transactional_for_cancel_and_accept() {
    let mut window = window(PickerView::List, PickerMode(0));
    window.synchronize_automatic_shape(false);
    let mut selector = Selector::default();
    window.browse_shape(&mut selector);
    assert_eq!(window.shape_name(), "");
    assert_eq!(selector.calls, [("NAND".to_owned(), String::new())]);

    selector.result = Some(MacroShape::new("DIP14", "Through-hole"));
    window.browse_shape(&mut selector);
    assert_eq!(window.shape_name(), "DIP14");
    assert_eq!(window.shape_library(), "Through-hole");
    assert!(window.ok_enabled());
}

#[test]
fn automatic_shape_updates_controls_and_respects_locked_modes() {
    let mut normal = window(PickerView::List, PickerMode(0));
    assert_eq!(normal.shape_name(), "<Auto>");
    assert!(!normal.shape_controls_enabled());
    assert!(normal.ok_enabled());
    normal.synchronize_automatic_shape(false);
    assert_eq!(normal.shape_name(), "");
    assert!(normal.shape_controls_enabled());
    assert!(!normal.ok_enabled());

    let locked = window(PickerView::List, PickerMode(3));
    assert!(!locked.automatic_toggle_enabled());
    assert!(!locked.automatic_shape());
    assert!(locked.shape_controls_enabled());
}

#[test]
fn show_all_restores_category_and_resets_subgroup() {
    let mut window = window(PickerView::List, PickerMode(0));
    window.apply_manufacturer_filter("Acme".to_owned());
    window.apply_subgroup_filter("Logic".to_owned());
    window.toggle_show_all_components(true);
    assert_eq!(window.filtered_device_names(), ["NAND", "OPAMP"]);
    assert_eq!(window.subgroup_items(), ["All", "Logic", "Amplifiers"]);
    window.toggle_show_all_components(false);
    assert_eq!(window.filtered_device_names(), ["NAND"]);
    assert_eq!(window.subgroup_items(), ["All", "Logic"]);
}
