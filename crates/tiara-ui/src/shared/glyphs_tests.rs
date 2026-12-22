use super::{Glyphs, Manifest};

// SE-VISUAL-SVG-ONLY-001: cover the actual data-driven UI controls.
#[test]
fn every_toolbar_button_and_menu_entry_has_a_vector() {
    let icons = Glyphs::shared();
    for panel in crate::schematic_editor::toolbars::TOOLBAR {
        for item in panel.items {
            if !item.is_divider() && item.picker_width().is_none() {
                assert!(
                    icons.get(item.name).is_some(),
                    "missing toolbar icon: {}",
                    item.name
                );
            }
        }
    }
    check(crate::schematic_editor::menu_tree::MAIN_MENU);
}

fn check(entries: &[crate::schematic_editor::menu_tree::MenuEntry]) {
    for entry in entries {
        if !entry.is_separator() {
            assert!(
                Glyphs::shared().get(entry.name).is_some(),
                "missing menu icon: {}",
                entry.name
            );
        }
        check(entry.children);
    }
}

#[test]
fn manifest_is_valid_and_all_aliases_have_packaged_defaults() {
    let manifest: Manifest =
        serde_json::from_str(include_str!("../../../../glyph/commands/manifest.json")).unwrap();
    for name in manifest.controls.values() {
        assert!(
            super::icon_catalog::COMMANDS
                .iter()
                .any(|(key, _)| key == name),
            "missing {name}"
        );
    }
    for (toolbar, menu) in [
        ("DFSaveBtn", "Save"),
        ("DFCopyBtn", "Copy"),
        ("ToolWire", "mnWire"),
        ("ToolDelete", "mnDelete"),
    ] {
        assert_eq!(manifest.controls[toolbar], manifest.controls[menu]);
    }
}
