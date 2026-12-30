use std::collections::BTreeMap;

use super::*;
use tiara_circuit::ddb_device::{Figure, Place};
use tiara_circuit::device_catalogue::{Entry, read_line};
use tiara_circuit::symbol_library::{SymbolDrawing, SymbolLibrary};

fn symbols() -> SymbolLibrary {
    let drawing = |end: i16| SymbolDrawing {
        designator: "X".into(),
        figures: vec![Figure::Line {
            from: Place { x: 0, y: 0 },
            to: Place { x: end * 8, y: 0 },
        }],
        pins: vec![
            Pin::new("1", Point::new(0, 0)),
            Pin::new("2", Point::new(i32::from(end), 0)),
        ],
    };
    SymbolLibrary::holding(
        "Owned",
        BTreeMap::from([("first".into(), drawing(5)), ("second".into(), drawing(9))]),
    )
}

fn entry(device: &str) -> Entry {
    let mut entry = read_line(
        &format!("SUBCKT SAME A B Owned:{device} [Owned]"),
        "Owned maker",
    )
    .unwrap();
    entry.source = PathBuf::from(format!("{device}.tld"));
    entry
}

fn editor() -> Editor {
    Editor {
        symbols: symbols(),
        ..Editor::default()
    }
}

#[test]
fn preview_placement_clipboard_and_reopen_keep_duplicate_model_names_distinct() -> Result<(), String>
{
    let mut editor = editor();
    let before = serde_json::to_value(editor.snapshot()).unwrap();
    let preview = editor.preview_model(&entry("first"))?;
    assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), before);
    assert!(preview.symbol.available);
    assert_eq!(preview.part.pins[1].offset, Point::new(5, 0));
    editor.place_model(&entry("first"), Point::new(7, 8))?;
    editor.place_model(&entry("second"), Point::new(15, 16))?;
    editor.edit(Edit::Copy {})?;
    let pasted = editor.edit(Edit::Paste {})?;
    assert_eq!(pasted.parts[2].pins[1].offset, Point::new(9, 0));
    assert_eq!(pasted.parts[2].catalogue, pasted.parts[1].catalogue);
    assert_eq!(pasted.parts[2].at, Point::new(17, 18));
    assert_eq!(editor.edit(Edit::Undo {})?.parts.len(), 2);
    editor.edit(Edit::Redo {})?;
    editor.edit(Edit::Move { dx: 20, dy: 0 })?;
    editor.edit(Edit::Rotate {})?;
    let rotated = editor.edit(Edit::Mirror {})?;
    assert_eq!(rotated.parts[2].pins, pasted.parts[2].pins);
    assert_eq!(rotated.parts[2].catalogue, pasted.parts[2].catalogue);
    let path = test_file("catalogue-identities.tsm").map_err(|error| error.to_string())?;
    editor.save(&path)?;
    let stored: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&path).map_err(|error| error.to_string())?)
            .unwrap();
    assert_eq!(
        stored["version"], 2,
        "older readers must refuse identity they cannot retain"
    );
    let mut reopened = Editor {
        symbols: symbols(),
        ..Editor::default()
    };
    let saved = reopened.open(&path)?;
    assert_eq!(saved.parts, rotated.parts);
    assert_eq!(saved.symbols, rotated.symbols);
    assert!(reopened.netlist().contains("catalogue model"));
    assert!(
        reopened
            .operating_point()
            .unwrap_err()
            .contains("catalogue model")
    );
    let mut missing = Editor {
        symbols: SymbolLibrary::at(None),
        ..Editor::default()
    };
    let missing = missing.open(&path)?;
    assert_eq!(missing.parts, saved.parts);
    assert!(missing.symbols.iter().all(|symbol| !symbol.available));
    assert!(
        missing
            .notices
            .iter()
            .any(|notice| notice.contains("Saved pins are retained"))
    );
    std::fs::remove_file(path).map_err(|error| error.to_string())?;
    Ok(())
}

#[test]
fn missing_or_incompatible_symbols_and_native_placement_never_change_the_sheet()
-> Result<(), String> {
    let mut editor = editor();
    editor.example();
    editor.symbols = symbols();
    let before = serde_json::to_value(editor.snapshot()).unwrap();
    for entry in [
        entry("missing"),
        read_line("MODEL BAD Unresolved pinout 2 terminals [-]", "Owned").unwrap(),
    ] {
        assert!(editor.place_model(&entry, Point::new(4, 5)).is_err());
        assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), before);
    }
    editor.native_file = true;
    let native_before = serde_json::to_value(editor.snapshot()).unwrap();
    assert!(
        editor
            .place_model(&entry("first"), Point::new(4, 5))
            .unwrap_err()
            .contains("native TSC")
    );
    assert_eq!(
        serde_json::to_value(editor.snapshot()).unwrap(),
        native_before
    );
    editor.native_file = false;
    let mut sheet = Sheet::default();
    sheet.place_catalogue(
        entry("first").identity(),
        Point::new(2, 3),
        vec![Pin::new("wrong", Point::new(4, 0))],
    );
    let path = test_file("catalogue-incompatible-pins.tsm").map_err(|error| error.to_string())?;
    macro_file::write(
        &path,
        &macro_file::Macro {
            circuit: sheet.project_document(),
            ..macro_file::Macro::default()
        },
    )
    .map_err(|error| error.to_string())?;
    let mismatch = editor.open(&path)?;
    assert_eq!(mismatch.parts[0].pins[0].name, "wrong");
    assert!(!mismatch.symbols[0].available);
    assert!(
        mismatch
            .notices
            .iter()
            .any(|notice| notice.contains("saved pins differ"))
    );
    std::fs::remove_file(path).map_err(|error| error.to_string())?;
    Ok(())
}

#[test]
fn installed_catalogue_preview_places_real_geometry_and_only_stores_external_references()
-> Result<(), String> {
    let Some(root) = std::env::var_os("TIARA_TINA_HOME").map(PathBuf::from) else {
        return Ok(());
    };
    let catalogue = tiara_circuit::device_catalogue::Catalogue::read_folder(
        &tiara_circuit::device_catalogue::folder_in(&root),
    );
    let entry = catalogue
        .parts()
        .find(|entry| {
            matches!(
                entry.symbol,
                tiara_circuit::device_catalogue::Symbol::Stored { .. }
                    | tiara_circuit::device_catalogue::Symbol::Default(_)
            )
        })
        .ok_or("installed model with a symbol")?;
    let mut editor = Editor::default();
    let preview = editor.preview_model(entry)?;
    let expected = editor
        .symbols
        .drawing_of(&entry.symbol)
        .ok_or("installed drawing")?;
    assert_eq!(preview.part.pins, expected.pins);
    assert!(!preview.symbol.primitives.is_empty());
    let placed = editor.place_model(entry, Point::new(10, 20))?;
    assert_eq!(placed.parts[0].catalogue.as_ref(), Some(&entry.identity()));
    assert_eq!(placed.parts[0].pins, expected.pins);
    let metadata = serde_json::to_string(placed.parts[0].catalogue.as_ref().unwrap()).unwrap();
    assert!(!metadata.contains(&root.to_string_lossy().to_string()));
    assert!(!metadata.contains("primitives"));
    Ok(())
}

#[test]
fn installed_semiconductor_families_have_their_registered_symbols() -> Result<(), String> {
    let Some(root) = std::env::var_os("TIARA_TINA_HOME").map(PathBuf::from) else {
        return Ok(());
    };
    let catalogue = tiara_circuit::device_catalogue::Catalogue::read_folder(
        &tiara_circuit::device_catalogue::folder_in(&root),
    );
    let mut editor = Editor::default();
    for family in ["D", "DZ", "DS", "NPN", "PNP", "NMOSE", "PMOSE", "NJF"] {
        let entry = catalogue
            .parts()
            .find(|entry| {
                entry.symbol == tiara_circuit::device_catalogue::Symbol::Drawn(family.into())
            })
            .ok_or_else(|| format!("No installed {family} test model"))?;
        let preview = editor.preview_model(entry)?;
        assert!(!preview.part.pins.is_empty(), "{family}");
        assert!(!preview.symbol.primitives.is_empty(), "{family}");
    }
    Ok(())
}

#[test]
fn installed_symbol_review_preserves_preview_and_placed_geometry() -> Result<(), String> {
    let Some(root) = std::env::var_os("TIARA_TINA_HOME").map(PathBuf::from) else {
        return Ok(());
    };
    let catalogue = tiara_circuit::device_catalogue::Catalogue::read_installation(&root);
    let mut review = Vec::new();
    for name in [
        "TLC339", "TLV3401", "TLV3501", "LM111", "LM741", "LMH7324", "2N2222",
    ] {
        let entry = catalogue
            .parts()
            .find(|entry| entry.name.eq_ignore_ascii_case(name))
            .or_else(|| {
                catalogue
                    .parts()
                    .find(|entry| entry.name.to_ascii_uppercase().contains(name))
            })
            .ok_or_else(|| format!("Missing review model: {name}"))?;
        let mut editor = Editor::default();
        let preview = editor.preview_model(entry)?;
        let placed = editor.place_model(entry, Point::new(12, 18))?;
        assert_eq!(placed.parts[0].pins, preview.part.pins, "{}", entry.name);
        assert_eq!(
            placed.symbols[0].primitives, preview.symbol.primitives,
            "{}",
            entry.name
        );
        assert_eq!(placed.parts[0].catalogue.as_ref(), Some(&entry.identity()));
        assert!(preview.symbol.available);
        assert!(!preview.symbol.primitives.is_empty());
        review.push(serde_json::json!({ "name": entry.name, "preview": preview }));
    }
    // External geometry is exported only on explicit request and stays ignored.
    if std::env::var_os("TIARA_EXPORT_SYMBOL_REVIEW").is_some() {
        let output = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../.temp");
        std::fs::create_dir_all(&output).map_err(|error| error.to_string())?;
        let json = serde_json::to_vec_pretty(&review).map_err(|error| error.to_string())?;
        std::fs::write(output.join("installed-model-review.json"), json)
            .map_err(|error| error.to_string())?;
    }
    Ok(())
}

#[test]
fn automatic_models_use_catalogue_terminals_and_reopen_without_an_installation()
-> Result<(), String> {
    let entry = read_line("SUBCKT OWNED_OSC V+ GND Clock <AutoShape> [Misc]", "Owned").unwrap();
    let mut editor = Editor {
        symbols: SymbolLibrary::at(None),
        ..Editor::default()
    };
    let preview = editor.preview_model(&entry)?;
    assert!(preview.symbol.available);
    assert_eq!(
        preview
            .part
            .pins
            .iter()
            .map(|pin| pin.name.as_str())
            .collect::<Vec<_>>(),
        ["V+", "GND", "Clock"]
    );
    assert!(preview.symbol.notices[0].contains("TIARA automatic symbol"));
    let placed = editor.place_model(&entry, Point::new(5, 10))?;
    assert!(placed.symbols[0].automatic);
    let path = test_file("automatic-symbol.tsm").map_err(|error| error.to_string())?;
    editor.save(&path)?;
    let stored: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&path).map_err(|error| error.to_string())?)
            .unwrap();
    assert_eq!(stored["version"], 3);
    let reopened = Editor {
        symbols: SymbolLibrary::at(None),
        ..Editor::default()
    }
    .open(&path)?;
    assert_eq!(reopened.parts, placed.parts);
    assert_eq!(reopened.symbols, placed.symbols);
    std::fs::remove_file(path).map_err(|error| error.to_string())?;
    Ok(())
}

#[test]
fn installed_registry_components_preview_place_and_round_trip() -> Result<(), String> {
    let Some(root) = std::env::var_os("TIARA_TINA_HOME").map(PathBuf::from) else {
        return Ok(());
    };
    let registry = tiara_circuit::component_registry::Registry::read(
        &tiara_circuit::component_registry::file_in(&root),
    );
    let mut editor = Editor::default();
    let mut failures = Vec::new();
    for entry in registry
        .groups()
        .iter()
        .flat_map(|group| &group.entries)
        .filter(|entry| entry.identity().is_some())
    {
        match editor.preview_component(entry) {
            Ok(preview) => {
                assert_eq!(preview.part.registry.as_ref().unwrap().id, entry.id);
                assert!(!preview.symbol.primitives.is_empty());
                let placed = editor.place_component(entry, Point::new(8, 9))?;
                assert_eq!(placed.parts.last().unwrap().pins, preview.part.pins);
            }
            Err(reason) => failures.push(format!("{} ({}): {reason}", entry.id, entry.code)),
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    let library = crate::ComponentLibrary::at(Some(&root));
    let snapshot = library.snapshot();
    let mut variants = 0;
    for variant in snapshot
        .groups
        .iter()
        .flat_map(|group| &group.entries)
        .flat_map(|entry| &entry.variants)
    {
        let entry = library.component(&variant.key)?;
        let preview = editor.preview_component(&entry)?;
        let placed = editor.place_component(&entry, Point::new(12, 18))?;
        assert_eq!(placed.parts.last().unwrap().pins, preview.part.pins);
        variants += 1;
    }
    assert!(
        variants >= 490,
        "all recovered families must be exercised: {variants}"
    );
    println!("Previewed, placed and saved {variants} installed component variants.");
    let path = test_file("registry-identities.tsm").map_err(|error| error.to_string())?;
    let before = editor.snapshot();
    editor.save(&path)?;
    let stored: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&path).map_err(|error| error.to_string())?)
            .unwrap();
    assert_eq!(stored["version"], 3);
    assert!(
        !stored
            .to_string()
            .contains(&root.to_string_lossy().to_string())
    );
    let reopened = Editor::default().open(&path)?;
    assert_eq!(reopened.parts, before.parts);
    assert_eq!(reopened.symbols, before.symbols);
    std::fs::remove_file(path).map_err(|error| error.to_string())?;
    Ok(())
}

#[test]
fn installed_tsml_catalogues_place_their_actual_embedded_symbols() -> Result<(), String> {
    let Some(root) = std::env::var_os("TIARA_TINA_HOME").map(PathBuf::from) else {
        return Ok(());
    };
    let catalogue = tiara_circuit::device_catalogue::Catalogue::read_installation(&root);
    let mut editor = Editor::default();
    let mut count = 0;
    let mut failures = Vec::new();
    for entry in catalogue
        .parts()
        .filter(|entry| entry.kind == tiara_circuit::device_catalogue::Kind::NativeMacro)
    {
        match editor.preview_model(entry) {
            Ok(preview) => {
                assert!(preview.symbol.available);
                let placed = editor.place_model(entry, Point::new(0, 0))?;
                assert_eq!(placed.parts.last().unwrap().pins, preview.part.pins);
                assert_eq!(
                    placed.parts.last().unwrap().catalogue,
                    Some(entry.identity())
                );
                count += 1;
            }
            Err(reason) => failures.push(reason),
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    assert!(count > 20, "native TSMLD entries: {count}");
    println!("Placed {count} native macro catalogue entries with their embedded symbols.");
    Ok(())
}
