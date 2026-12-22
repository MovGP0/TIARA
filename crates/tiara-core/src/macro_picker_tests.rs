use super::{
    CatalogFilter, LiveMacroGraphic, MacroDefinitionShapeState, MacroDevice,
    MacroPickerFilterState, MacroShape, PickerMode, PositionCounter, ShapeLibraryEntry,
};

fn device(
    name: &str,
    manufacturer: &str,
    subgroup: &str,
    category: &str,
    internal: bool,
) -> MacroDevice {
    MacroDevice {
        name: name.to_owned(),
        manufacturer: manufacturer.to_owned(),
        subgroup: subgroup.to_owned(),
        category: category.to_owned(),
        internal,
        shapes: Vec::new(),
    }
}

#[test]
fn filters_exclude_internal_devices_and_rebuild_subgroups() {
    let devices = vec![
        device("A", "Acme", "Logic", "Digital", false),
        device("B", "Acme", "Power", "Analog", false),
        device("C", "Other", "Logic", "Digital", false),
        device("Hidden", "Acme", "Logic", "Digital", true),
    ];
    let mut state = MacroPickerFilterState::new(
        devices,
        CatalogFilter::Named("Digital".to_owned()),
        PickerMode(0),
    );
    state.apply_manufacturer(CatalogFilter::Named("Acme".to_owned()));
    assert_eq!(state.subgroup_items(), &["Logic"]);
    assert_eq!(
        state
            .filtered_devices()
            .map(|device| device.name.as_str())
            .collect::<Vec<_>>(),
        ["A"]
    );
    assert_eq!(state.remembered_manufacturer(), "Acme");
}

#[test]
fn show_all_preserves_and_restores_category_then_resets_subgroup() {
    let devices = vec![
        device("A", "Acme", "Logic", "Digital", false),
        device("B", "Acme", "Power", "Analog", false),
    ];
    let mut state = MacroPickerFilterState::new(
        devices,
        CatalogFilter::Named("Digital".to_owned()),
        PickerMode(0),
    );
    state.apply_manufacturer(CatalogFilter::Named("Acme".to_owned()));
    state.apply_subgroup(CatalogFilter::Named("Logic".to_owned()));
    state.toggle_show_all_components(true);
    assert_eq!(state.active_category(), &CatalogFilter::All);
    assert_eq!(state.subgroup(), &CatalogFilter::All);
    assert_eq!(state.filtered_devices().len(), 2);
    state.toggle_show_all_components(false);
    assert_eq!(
        state.active_category(),
        &CatalogFilter::Named("Digital".to_owned())
    );
    assert_eq!(state.filtered_devices().len(), 1);
}

#[test]
fn counters_are_one_based_with_zero_for_no_tree_selection() {
    assert_eq!(
        PositionCounter::from_selection(Some(0), 5).to_string(),
        "1/5"
    );
    assert_eq!(PositionCounter::from_selection(None, 5).to_string(), "0/5");
}

#[test]
fn named_shape_assignment_keeps_old_shape_when_lookup_fails() {
    let old_shape = MacroShape::new("OLD", "Local");
    let new_shape = MacroShape::new("DIP14", "Standard");
    let library = vec![ShapeLibraryEntry::new("Standard.DIP14", new_shape.clone())];
    let mut state = MacroDefinitionShapeState::new(Some(old_shape.clone()));
    state.attach_live_graphic();

    assert!(!state.assign_named_shape("Missing.Shape", &library));
    assert_eq!(state.stored_shape_name(), "Missing.Shape");
    assert_eq!(state.active_shape(), Some(&old_shape));
    assert_eq!(
        state.live_graphic().and_then(LiveMacroGraphic::shape),
        Some(&old_shape)
    );

    assert!(state.assign_named_shape("Standard.DIP14", &library));
    assert_eq!(state.active_shape(), Some(&new_shape));
    assert_eq!(
        state
            .live_graphic()
            .map(LiveMacroGraphic::geometry_update_count),
        Some(1)
    );
}

#[test]
fn prepared_shape_assignment_owns_clone_and_none_clears_shape_data() {
    let mut prepared = MacroShape::new("AUTO", "Generated");
    let mut state = MacroDefinitionShapeState::new(None);
    state.attach_live_graphic();
    state.assign_prepared_shape(Some(&prepared));
    prepared.name = "CHANGED BY CALLER".to_owned();

    assert_eq!(state.stored_shape_name(), "AUTO");
    assert_eq!(
        state.active_shape().map(|shape| shape.name.as_str()),
        Some("AUTO")
    );
    assert_eq!(
        state
            .live_graphic()
            .map(LiveMacroGraphic::geometry_update_count),
        Some(1)
    );

    state.assign_prepared_shape(None);
    assert_eq!(state.stored_shape_name(), "");
    assert_eq!(state.active_shape(), None);
    assert_eq!(state.live_graphic().and_then(LiveMacroGraphic::shape), None);
}

#[test]
fn reference_cleanup_only_occurs_on_changed_transition_to_false() {
    let mut unchanged_false = MacroDefinitionShapeState::default();
    unchanged_false.initialize_reference_storage(false, "kept-on-equal-false");
    unchanged_false.set_reference_storage(false);
    assert_eq!(unchanged_false.reference(), "kept-on-equal-false");

    let mut transition = MacroDefinitionShapeState::default();
    transition.initialize_reference_storage(true, "library.macro");
    transition.set_reference_storage(true);
    assert_eq!(transition.reference(), "library.macro");
    transition.set_reference_storage(false);
    assert!(!transition.reference_storage());
    assert_eq!(transition.reference(), "");

    transition.initialize_reference_storage(false, "new-reference");
    transition.set_reference_storage(true);
    assert_eq!(transition.reference(), "new-reference");
}
