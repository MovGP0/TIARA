use super::{Align, TOOLBAR, ToolItem, ToolKind, find, panel};

fn every_item() -> Vec<&'static ToolItem> {
    TOOLBAR
        .iter()
        .flat_map(|panel| panel.items.iter())
        .collect()
}

#[test]
fn the_bar_has_the_three_panels_the_resource_gives_it() {
    let names: Vec<&str> = TOOLBAR.iter().map(|panel| panel.name).collect();

    assert_eq!(names, vec!["GeneralTools", "EditorTools", "CompDropDownP"]);
}

#[test]
fn they_are_aligned_the_way_the_resource_aligns_them() {
    assert_eq!(panel("GeneralTools").expect("left").align, Align::Left);
    assert_eq!(panel("EditorTools").expect("middle").align, Align::Fill);
    assert_eq!(panel("CompDropDownP").expect("right").align, Align::Right);
}

#[test]
fn the_general_panel_runs_in_the_order_the_original_draws_it() {
    // Declaration order in the resource is Paste, Copy, Save, Open, and the
    // original draws Open first. Ordering by declaration reverses the bar.
    let drawn: Vec<&str> = panel("GeneralTools")
        .expect("the general panel")
        .items
        .iter()
        .filter(|item| !item.is_divider())
        .map(|item| item.hint)
        .collect();

    assert_eq!(
        drawn,
        vec![
            "Open",
            "Open files from the web",
            "Save",
            "Close (Ctrl+F4)",
            "Copy",
            "Paste",
        ]
    );
}

#[test]
fn the_editing_panel_starts_with_the_editing_tool() {
    let first = panel("EditorTools").expect("the editing panel").items[0];

    assert_eq!(first.hint, "Editing tool");
}

#[test]
fn the_zoom_factor_is_a_drop_down_on_the_editing_panel() {
    let zoom = find("ZoomFactor").expect("the zoom factor");

    assert_eq!(zoom.picker_width(), Some(60.0));
    assert!(matches!(zoom.kind, ToolKind::Picker { .. }));
}

#[test]
fn the_zoom_factor_offers_what_the_resource_lists() {
    let zoom = find("ZoomFactor").expect("the zoom factor");

    assert_eq!(zoom.default, "100%");
    assert_eq!(zoom.choices.first(), Some(&"500%"));
    assert_eq!(zoom.choices.last(), Some(&"Whole P."));
    assert!(zoom.choices.contains(&"All"));
    assert_eq!(zoom.choices.len(), 16);
}

#[test]
fn the_component_list_is_filled_from_the_library_not_the_resource() {
    let list = find("CompDropDown").expect("the component list");

    assert!(list.choices.is_empty());
}

#[test]
fn only_a_drop_down_carries_choices() {
    for item in every_item() {
        if item.picker_width().is_none() {
            assert!(item.choices.is_empty(), "{}", item.name);
        }
    }
}

#[test]
fn the_component_list_is_a_drop_down_on_the_right_panel() {
    let list = find("CompDropDown").expect("the component list");

    assert_eq!(list.picker_width(), Some(150.0));
    assert_eq!(list.hint, "Component list");
}

#[test]
fn the_find_component_button_sits_before_the_component_list() {
    let right = panel("CompDropDownP").expect("the right panel");
    let names: Vec<&str> = right.items.iter().map(|item| item.name).collect();

    assert_eq!(names, vec!["Bevel1", "ToolSearchComp", "CompDropDown"]);
}

#[test]
fn every_button_runs_something() {
    for item in every_item() {
        if item.kind == ToolKind::Button {
            assert!(item.handler.is_some(), "{} runs nothing", item.name);
        }
    }
}

#[test]
fn a_divider_runs_nothing_and_says_nothing() {
    for item in every_item() {
        if item.is_divider() {
            assert!(item.handler.is_none());
            assert!(item.hint.is_empty());
            assert!(item.picker_width().is_none());
        }
    }
    assert!(every_item().iter().any(|item| item.is_divider()));
}

#[test]
fn every_item_is_named_once() {
    let mut names: Vec<&str> = every_item().into_iter().map(|item| item.name).collect();
    let before = names.len();
    names.sort_unstable();
    names.dedup();

    assert_eq!(names.len(), before);
}

#[test]
fn a_name_nothing_uses_finds_nothing() {
    assert!(find("ToolThereIsNoSuchButton").is_none());
    assert!(panel("NoSuchPanel").is_none());
}
