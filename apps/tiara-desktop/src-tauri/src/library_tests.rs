use super::*;
use tiara_circuit::component_registry::{Entry, Group};

#[test]
fn replaced_inventory_rejects_old_model_ids_and_registry_keys() {
    let make = |names: &[&str], code| ComponentLibrary {
        catalogue: Catalogue::holding(
            names
                .iter()
                .map(|name| {
                    device_catalogue::read_line(
                        &format!("SUBCKT {name} IN OUT DEV:Owned [OpAmp]"),
                        "Owned",
                    )
                    .unwrap()
                })
                .collect(),
        ),
        registry: Registry::holding(vec![Group {
            id: "owned".into(),
            shown: true,
            icon_path: None,
            entries: vec![Entry {
                id: "part".into(),
                code,
                handler: "Owned".into(),
                source: Source::Library("Owned.dll".into()),
                icon: 0,
                icon_path: "Owned".into(),
            }],
        }]),
        ..ComponentLibrary::default()
    };
    let old = make(&["FIRST", "SECOND"], 9);
    let new = make(&["SECOND", "FIRST"], 10);
    let query = CatalogueQuery {
        text: String::new(),
        category: String::new(),
        offset: 0,
    };
    let before = old.search(&query).unwrap();
    let after = new.search(&query).unwrap();
    assert_eq!(old.model(before.entries[0].id).unwrap().name, "FIRST");
    assert_eq!(new.model(after.entries[0].id).unwrap().name, "SECOND");
    assert!(new.model(before.entries[0].id).is_err());
    assert!(new.model(before.entries[1].id).is_err());
    assert!(old.model(after.entries[0].id).is_err());
    assert!(new.model(0).is_err());
    assert_eq!(
        new.search(&query).unwrap().entries[0].id,
        after.entries[0].id
    );
    let old_key = &old.snapshot().groups[0].entries[0].key;
    let new_key = &new.snapshot().groups[0].entries[0].key;
    assert_eq!(old.component(old_key).unwrap().code, 9);
    assert!(
        new.component(old_key)
            .unwrap_err()
            .contains("library changed")
    );
    assert!(new.component("part").is_err());
    assert_eq!(new.component(new_key).unwrap().code, 10);
    assert_ne!(old.snapshot().revision, new.snapshot().revision);
}

#[test]
fn registry_projection_preserves_visible_order_and_does_not_guess_kinds() {
    let entry = |id: &str, code| Entry {
        id: id.into(),
        code,
        handler: "OwnedFixture".into(),
        source: Source::Library("OwnedFixture.dll".into()),
        icon: 0,
        icon_path: "basic/resistor".into(),
    };
    let group = |id: &str, shown, entries| Group {
        id: id.into(),
        shown,
        icon_path: None,
        entries,
    };
    let library = ComponentLibrary {
        registry: Registry::holding(vec![
            group("hidden", false, vec![]),
            group(
                "first",
                true,
                vec![Entry {
                    handler: "TResistor".into(),
                    source: Source::Library("AnaComps.dll".into()),
                    ..entry("id_component_resistor", 9)
                }],
            ),
            group(
                "second",
                true,
                vec![
                    entry("unknown", 9),
                    entry("id_component_resistor", 10),
                    entry("id_component_resistor", 9),
                    Entry {
                        handler: "TResistor".into(),
                        ..entry("id_component_resistor", 9)
                    },
                ],
            ),
        ]),
        catalogue: Catalogue::default(),
        variant_symbols: BTreeMap::new(),
        ..ComponentLibrary::default()
    };
    let snapshot = library.snapshot();
    assert!(snapshot.installed);
    assert_eq!(
        snapshot
            .groups
            .iter()
            .map(|group| group.id.as_str())
            .collect::<Vec<_>>(),
        ["first", "second"]
    );
    assert_eq!(snapshot.groups[0].entries[0].kind, Some("R"));
    assert!(
        snapshot.groups[1]
            .entries
            .iter()
            .all(|entry| entry.kind.is_none())
    );
}

#[test]
fn search_filters_pages_and_preserves_unresolved_identity() -> Result<(), String> {
    let mut entries = Vec::new();
    for index in 0..205 {
        entries.push(
            device_catalogue::read_line(
                &format!("SUBCKT AMP{index:03} IN OUT DEV:Owned [OpAmp]"),
                "Owned maker",
            )
            .ok_or("fixture")?,
        );
    }
    entries.push(
        device_catalogue::read_line("MODEL PRIVATE <X> [Internal]", "Owned maker")
            .ok_or("internal fixture")?,
    );
    entries.push(
        device_catalogue::read_line("MODEL BAD Unresolved pinout 2 terminals [-]", "Owned maker")
            .ok_or("unresolved fixture")?,
    );
    let library = ComponentLibrary {
        registry: Registry::default(),
        catalogue: Catalogue::holding(entries),
        variant_symbols: BTreeMap::new(),
        ..ComponentLibrary::default()
    };
    let query = |text: &str, category: &str, offset| CatalogueQuery {
        text: text.into(),
        category: category.into(),
        offset,
    };
    let page = library.search(&query("owned MAKER", "opamp", 100))?;
    assert_eq!(
        (page.total, page.offset, page.limit, page.entries.len()),
        (205, 100, 100, 100)
    );
    assert_eq!(page.entries[0].name, "AMP100");
    assert_eq!(page.entries[0].pins, ["IN", "OUT"]);
    assert_eq!(
        library
            .search(&query("", "OpAmp", usize::MAX))?
            .entries
            .len(),
        5
    );
    assert_eq!(library.search(&query("AMP204", "", 0))?.total, 1);
    assert_eq!(library.search(&query("PRIVATE", "", 0))?.total, 0);
    let unresolved = library.search(&query("BAD", "", 0))?;
    assert_eq!(
        unresolved.entries[0].reason,
        "The installed catalogue has no resolved pinout."
    );
    assert_eq!(library.snapshot().total_models, 206);
    assert!(library.search(&query(&"x".repeat(257), "", 0)).is_err());
    Ok(())
}

#[test]
fn installed_projection_covers_the_complete_external_inventory() -> Result<(), String> {
    let Some(root) = std::env::var_os("TIARA_TINA_HOME").map(PathBuf::from) else {
        return Ok(());
    };
    let library = ComponentLibrary::at(Some(&root));
    let snapshot = library.snapshot();
    assert!(
        snapshot.installed,
        "TIARA_TINA_HOME must name a readable installation"
    );
    assert!(!snapshot.groups.is_empty());
    assert!(snapshot.total_models > 0);
    assert_eq!(snapshot.groups.len(), library.registry.tabs().len());
    assert_eq!(
        snapshot
            .groups
            .iter()
            .map(|group| group.entries.len())
            .sum::<usize>(),
        library
            .registry
            .tabs()
            .iter()
            .map(|group| group.entries.len())
            .sum::<usize>()
    );
    let mut seen = 0;
    while seen < snapshot.total_models {
        let page = library.search(&CatalogueQuery {
            text: String::new(),
            category: String::new(),
            offset: seen,
        })?;
        assert_eq!(page.offset, seen);
        assert!(!page.entries.is_empty());
        seen += page.entries.len();
    }
    assert_eq!(seen, snapshot.total_models);
    Ok(())
}

#[test]
fn component_resolution_rejects_unknown_ids_and_variants_outside_their_family() {
    let family = Entry {
        id: "transformer".into(),
        code: -301,
        handler: "THndlNonLinMagneticComps".into(),
        source: Source::Library("Owned.dll".into()),
        icon: 0,
        icon_path: "Transformers".into(),
    };
    let library = ComponentLibrary {
        registry: Registry::holding(vec![Group {
            id: "owned".into(),
            shown: true,
            icon_path: None,
            entries: vec![family],
        }]),
        ..ComponentLibrary::default()
    };
    assert_eq!(
        library
            .component(&library.identity.component("transformer@46"))
            .unwrap()
            .identity()
            .unwrap()
            .symbol,
        device_catalogue::Symbol::Default("46".into())
    );
    for id in [
        "unknown",
        "transformer@9",
        "transformer@-301",
        "transformer@abc",
        "transformer@46@9",
        "transformer@2147483648",
    ] {
        assert!(
            library.component(&library.identity.component(id)).is_err(),
            "{id}"
        );
    }
}

#[test]
fn installed_ic_converter_and_rf_families_list_concrete_catalogue_choices() -> Result<(), String> {
    let Some(root) = std::env::var_os("TIARA_TINA_HOME") else {
        return Ok(());
    };
    let library = ComponentLibrary::at(Some(&PathBuf::from(root)));
    let snapshot = library.snapshot();
    let mut families = 0;
    let mut choices = 0;
    for entry in library
        .registry
        .tabs()
        .into_iter()
        .flat_map(|group| &group.entries)
    {
        if entry.code >= 0
            || !matches!(&entry.source, Source::Library(path) if Path::new(path).extension().is_some_and(|extension| extension.eq_ignore_ascii_case("dll")))
        {
            continue;
        }
        let codes = tiara_core::registry_variants::codes(entry);
        assert!(!codes.is_empty(), "unresolved family {}", entry.id);
        let visible = snapshot
            .groups
            .iter()
            .flat_map(|group| &group.entries)
            .find(|item| item.id == entry.id)
            .unwrap();
        assert!(!visible.variants.is_empty(), "empty family {}", entry.id);
        for variant in &visible.variants {
            let selected = library.component(&variant.key)?;
            assert!(codes.contains(&selected.code));
            if entry.handler == "THandleICs" || entry.handler == "TADDAHandler" {
                choices += 1;
            }
        }
        families += 1;
    }
    assert!(families >= 30, "{families} families");
    assert!(choices >= 300, "{choices} IC and converter choices");
    let gates = snapshot
        .groups
        .iter()
        .flat_map(|group| &group.entries)
        .find(|entry| entry.id == "id_component_gates")
        .unwrap();
    assert!(
        gates
            .variants
            .iter()
            .any(|variant| variant.name.starts_with("7400 ·"))
    );
    println!("Resolved {families} families, including {choices} IC and converter choices.");
    Ok(())
}
