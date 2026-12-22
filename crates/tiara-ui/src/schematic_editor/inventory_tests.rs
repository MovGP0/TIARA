use super::COMPONENT_CATEGORIES;

#[test]
fn component_category_inventory_matches_the_original_tab_control() {
    assert_eq!(COMPONENT_CATEGORIES.len(), 15);
    assert_eq!(COMPONENT_CATEGORIES.first(), Some(&"Basic"));
    assert_eq!(COMPONENT_CATEGORIES.last(), Some(&"Special"));
}

#[test]
fn built_in_palette_has_packaged_vector_artwork() {
    for symbol in super::COMPONENT_SYMBOLS {
        if let Some(id) = super::component_icon_id(symbol) {
            assert!(
                crate::shared::component_glyphs::ComponentGlyphs::shared()
                    .get(id)
                    .is_some(),
                "{symbol}"
            );
        } else {
            assert!(
                crate::shared::glyphs::Glyphs::shared()
                    .named("component")
                    .is_some()
            );
        }
    }
}
