use super::{
    CatalogDevice, HdlCatalog, PickerLists, PickerTarget, copy_accepted_entry, position_display,
};

fn catalog() -> HdlCatalog {
    HdlCatalog::new(
        vec!["Logic".to_owned(), "Memory".to_owned()],
        vec![
            CatalogDevice {
                name: "and2".to_owned(),
                category_index: 0,
            },
            CatalogDevice {
                name: "ram".to_owned(),
                category_index: 1,
            },
        ],
        [
            ("and2".to_owned(), "Two-input AND".to_owned()),
            ("ram".to_owned(), "Memory".to_owned()),
        ],
    )
}

#[test]
fn all_category_preserves_master_names_and_builds_descriptions() {
    let mut lists = PickerLists::new(vec!["AND2".to_owned(), "RAM".to_owned()]);
    lists.rebuild(0, &catalog());
    assert_eq!(lists.active_entries, ["AND2", "RAM"]);
    assert_eq!(lists.display_entries[0], "AND2  Two-input AND");
    assert_eq!(lists.display_entries[1], "RAM   Memory");
}

#[test]
fn category_rebuild_uses_uppercase_catalog_device_names() {
    let mut lists = PickerLists::new(vec!["AND2".to_owned(), "RAM".to_owned()]);
    lists.rebuild(2, &catalog());
    assert_eq!(lists.active_entries, ["RAM"]);
    assert_eq!(lists.display_entries, ["RAM   Memory"]);
}

#[test]
fn position_display_uses_one_based_selection_and_zero_for_none() {
    assert_eq!(position_display(Some(0), 12), "1/12");
    assert_eq!(position_display(None, 0), "0/0");
}

#[test]
fn copy_back_changes_target_only_for_valid_acceptance() {
    let entries = ["AND2".to_owned()];
    let original = PickerTarget {
        selected_entry: "OLD".to_owned(),
        secondary_text: "keep".to_owned(),
        reset_value: 9,
    };
    let mut target = original.clone();
    assert_eq!(copy_accepted_entry(&mut target, &entries, true, None), -1);
    assert_eq!(target, original);
    assert_eq!(
        copy_accepted_entry(&mut target, &entries, true, Some(0)),
        57
    );
    assert_eq!(target.selected_entry, "AND2");
    assert!(target.secondary_text.is_empty());
    assert_eq!(target.reset_value, 0);
}
