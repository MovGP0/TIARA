use super::*;
use crate::library::{Catalogue, Registry};
use std::collections::BTreeMap;
use tiara_circuit::component_registry::{Entry, Group};

#[test]
fn only_verified_family_variants_get_concrete_ids_and_the_component_browser_caption()
-> Result<(), String> {
    let library = ComponentLibrary {
        catalogue: Catalogue::default(),
        registry: Registry::holding(vec![Group {
            id: "family".into(),
            shown: true,
            icon_path: None,
            entries: vec![Entry {
                id: "nonlinear".into(),
                code: -300,
                handler: "THndlNonLinMagneticComps".into(),
                source: Source::Library("Owned.dll".into()),
                icon: 0,
                icon_path: "basic/magnetic".into(),
            }],
        }]),
        variant_symbols: BTreeMap::from([(77, ("L".into(), 2))]),
        ..ComponentLibrary::default()
    };
    let inventory = library.finder_inventory()?;
    let row = inventory
        .entries
        .iter()
        .find(|row| row.name.ends_with("(77)"))
        .ok_or("Variant result")?;
    assert_eq!(
        row.name,
        library.snapshot().groups[0].entries[0].variants[0].name
    );
    assert!(
        matches!(inventory.target(row.component_id)?, FinderTarget::Component(id) if id == &library.identity.component("nonlinear@77"))
    );
    assert!(!inventory.targets.iter().any(|target| matches!(target, FinderTarget::Component(id) if id == "nonlinear" || id == "nonlinear@76")));
    Ok(())
}

fn library() -> Result<ComponentLibrary, String> {
    let entries = [
        "SUBCKT AMP IN OUT DEV:Owned [OpAmp]",
        "MODEL PRIVATE <X> [Internal]",
        "TSMMACRO MAC DEV:Owned [Macro]",
    ]
    .into_iter()
    .map(|line| {
        device_catalogue::read_line(line, "Owned maker")
            .ok_or_else(|| format!("Invalid fixture: {line}"))
    })
    .collect::<Result<Vec<_>, _>>()?;
    Ok(ComponentLibrary {
        catalogue: Catalogue::holding(entries),
        registry: Registry::holding(vec![Group {
            id: "hidden".into(),
            shown: false,
            icon_path: None,
            entries: vec![
                Entry {
                    id: "id_component_resistor".into(),
                    code: 9,
                    handler: "TResistor".into(),
                    source: Source::Library("AnaComps.dll".into()),
                    icon: 0,
                    icon_path: "basic/resistor".into(),
                },
                Entry {
                    id: "category".into(),
                    code: -1,
                    handler: String::new(),
                    source: Source::Category("[OpAmp]".into()),
                    icon: 0,
                    icon_path: String::new(),
                },
            ],
        }]),
        variant_symbols: BTreeMap::default(),
        ..ComponentLibrary::default()
    })
}

#[test]
fn inventory_has_runtime_models_hidden_registry_parts_and_builtin_fallbacks() -> Result<(), String>
{
    let library = library()?;
    let inventory = library.finder_inventory()?;
    assert!(inventory.entries.iter().any(|entry| entry.name == "AMP"));
    assert!(inventory.entries.iter().any(|entry| entry.name == "MAC"));
    let macro_row = inventory
        .entries
        .iter()
        .find(|entry| entry.name == "MAC")
        .ok_or("Macro row")?;
    // A finder ID and a catalogue selection ID have independent lifetimes.
    assert!(matches!(
        inventory.target(macro_row.component_id)?,
        FinderTarget::Model(id) if library.model(*id)?.name == "MAC"
    ));
    assert!(
        !inventory
            .entries
            .iter()
            .any(|entry| entry.name == "PRIVATE")
    );
    assert!(
        !inventory
            .entries
            .iter()
            .any(|entry| entry.name == "category")
    );
    assert_eq!(
        inventory
            .targets
            .iter()
            .filter(|target| matches!(target, FinderTarget::Basic("R")))
            .count(),
        1
    );
    for (index, entry) in inventory.entries.iter().enumerate() {
        assert_eq!(
            usize::try_from(entry.component_id).map_err(|error| error.to_string())?,
            index
        );
        inventory.target(entry.component_id)?;
    }
    assert!(inventory.target(u32::MAX).is_err());
    Ok(())
}

#[test]
fn uninstalled_library_still_exposes_the_actual_editable_palette() -> Result<(), String> {
    let inventory = ComponentLibrary::default().finder_inventory()?;
    assert_eq!(inventory.entries.len(), 33);
    for (group, count) in [("Power", 4), ("Ground", 6), ("Basic", 6)] {
        assert_eq!(
            inventory
                .entries
                .iter()
                .filter(|e| e.category == group)
                .count(),
            count
        );
    }
    assert_eq!(
        inventory
            .entries
            .iter()
            .filter(|entry| entry.category == "Instruments")
            .count(),
        17
    );
    assert!(
        inventory
            .targets
            .iter()
            .all(|target| matches!(target, FinderTarget::Basic(_)))
    );
    Ok(())
}

#[test]
fn inventory_text_contains_every_source_and_its_count_instead_of_a_search_subset()
-> Result<(), String> {
    let inventory = library()?.finder_inventory()?;
    let text = tiara_core::component_finder::build_catalogue_inventory(&inventory);
    assert!(text.contains("AMP\tOpAmp"));
    assert!(text.contains("MAC\tMacro"));
    assert!(text.contains("Resistor\t"));
    assert!(text.ends_with(&format!(
        "#Total number of components: {}\r\n",
        inventory.entries.len()
    )));
    Ok(())
}

#[test]
fn finder_result_pages_and_keyboard_moves_reach_every_model_without_rebinding_ids()
-> Result<(), String> {
    use crate::{Editor, FinderSelection};
    use tiara_core::component_finder::MatchPosition;
    let entries = (0..205)
        .map(|index| {
            device_catalogue::read_line(
                &format!("SUBCKT AMP{index:03} IN OUT DEV:Owned [OpAmp]"),
                "Owned maker",
            )
            .ok_or("Model fixture")
        })
        .collect::<Result<Vec<_>, _>>()?;
    let library = ComponentLibrary {
        catalogue: Catalogue::holding(entries),
        registry: Registry::default(),
        variant_symbols: BTreeMap::default(),
        ..ComponentLibrary::default()
    };
    let mut editor = Editor::default();
    let initial = editor.open_finder(&library)?;
    editor.change_finder_input(&initial.session, "AMP".into(), Some(MatchPosition::Start))?;
    let info = editor.search_finder(&initial.session, &library)?;
    assert_eq!((info.total, info.offset, info.entries.len()), (205, 0, 100));
    let last = editor.select_finder(
        &info.session,
        &info.revision,
        FinderSelection::Last,
        &library,
    )?;
    assert_eq!(
        (last.offset, last.entries.len(), last.selected_index),
        (200, 5, Some(204))
    );
    assert_eq!(last.entries.last().ok_or("Last result")?.name, "AMP204");
    assert!(!last.can_insert && last.reason.is_some());
    assert!(
        editor
            .insert_finder(&info.session, &info.revision, &library)
            .is_err()
    );
    let first = editor.select_finder(
        &info.session,
        &info.revision,
        FinderSelection::Select {
            id: info.entries[0].component_id,
        },
        &library,
    )?;
    assert_eq!((first.offset, first.selected_index), (0, Some(0)));
    let page = editor.select_finder(
        &info.session,
        &info.revision,
        FinderSelection::Page { offset: 100 },
        &library,
    )?;
    assert_eq!((page.offset, page.selected_index), (100, Some(100)));
    let previous = editor.select_finder(
        &info.session,
        &info.revision,
        FinderSelection::Step { delta: -1 },
        &library,
    )?;
    assert_eq!((previous.offset, previous.selected_index), (0, Some(99)));
    let following = editor.select_finder(
        &info.session,
        &info.revision,
        FinderSelection::Step { delta: 1 },
        &library,
    )?;
    assert_eq!(
        (following.offset, following.selected_index),
        (100, Some(100))
    );
    let mut found = following;
    for (time, key) in (10..).zip("AMP204".chars()) {
        found = editor.finder_key(&info.session, &info.revision, key, time, &library)?;
    }
    assert_eq!((found.offset, found.selected_index), (200, Some(204)));
    Ok(())
}
