use super::*;
use std::collections::BTreeMap;
use tiara_circuit::component_registry::{Entry, Source};
use tiara_circuit::ddb_device::{Figure, Place};
use tiara_circuit::device_catalogue::Symbol;
use tiara_circuit::symbol_library::{SymbolDrawing, SymbolLibrary};

fn entry(id: &str, code: i32) -> Entry {
    Entry {
        id: id.into(),
        code,
        handler: "OwnedFixture".into(),
        source: Source::Library("Owned.dll".into()),
        icon: 0,
        icon_path: "owned/Resistor".into(),
    }
}

fn editor() -> Editor {
    Editor {
        symbols: SymbolLibrary::holding(
            "DEVICES",
            BTreeMap::from([(
                "36".into(),
                SymbolDrawing {
                    designator: "P".into(),
                    figures: vec![Figure::Line {
                        from: Place { x: 0, y: 0 },
                        to: Place { x: 40, y: 0 },
                    }],
                    pins: vec![
                        Pin::new("A", Point::new(0, 0)),
                        Pin::new("B", Point::new(5, 0)),
                        Pin::new("W", Point::new(2, 2)),
                    ],
                },
            )]),
        ),
        ..Editor::default()
    }
}

#[test]
fn installed_catalogue_only_families_preview_with_native_terminals() -> Result<(), String> {
    let Some(root) = std::env::var_os("TIARA_TINA_HOME") else {
        return Ok(());
    };
    let mut editor = Editor {
        symbols: SymbolLibrary::at(Some(root.into())),
        ..Editor::default()
    };
    for (code, count, first, last) in [
        (10000, 3, Point::new(0, 1), Point::new(6, 2)),
        (10500, 11, Point::new(-1, 2), Point::new(11, 4)),
        (1400, 10, Point::new(-1, 2), Point::new(6, 9)),
        (1405, 13, Point::new(-1, 2), Point::new(6, 10)),
    ] {
        let preview = editor.preview_component(&entry("installed_catalogue", code))?;
        assert!(preview.symbol.available, "{code}");
        assert_eq!(preview.part.pins.len(), count, "{code}");
        assert_eq!(preview.part.pins[0].offset, first, "{code}");
        assert_eq!(preview.part.pins[count - 1].offset, last, "{code}");
        assert_eq!(
            preview.part.registry.as_ref().unwrap().symbol,
            Symbol::Component(u16::try_from(code).unwrap())
        );
        let placed =
            editor.place_component(&entry("installed_catalogue", code), Point::new(8, 9))?;
        assert_eq!(placed.parts.last().unwrap().pins, preview.part.pins);
    }
    let path = test_file("catalogue-native-geometry.tsm").map_err(|error| error.to_string())?;
    editor.save(&path)?;
    let before = editor.snapshot();
    let reopened = Editor::default().open(&path)?;
    assert_eq!(reopened.parts, before.parts);
    assert_eq!(reopened.symbols, before.symbols);
    let absent = Editor {
        symbols: SymbolLibrary::at(None),
        ..Editor::default()
    }
    .open(&path)?;
    assert_eq!(absent.parts, before.parts);
    assert!(absent.symbols.iter().all(|symbol| !symbol.available));
    std::fs::remove_file(path).map_err(|error| error.to_string())?;
    Ok(())
}

#[test]
fn registry_identity_controls_history_clipboard_rendering_and_solver_refusal() -> Result<(), String>
{
    let mut editor = editor();
    let entry = entry("owned_pot", 36);
    let preview = editor.preview_component(&entry)?;
    assert!(editor.snapshot().parts.is_empty());
    let placed = editor.place_component(&entry, Point::new(4, 5))?;
    assert_eq!(placed.parts[0].label, "P1");
    assert_eq!(placed.parts[0].pins, preview.part.pins);
    assert_eq!(
        placed.parts[0].registry.as_ref().unwrap().symbol,
        Symbol::Default("36".into())
    );
    assert!(
        editor
            .operating_point()
            .unwrap_err()
            .contains("registry component")
    );
    editor.edit(Edit::Copy {})?;
    let copied = editor.edit(Edit::Paste {})?;
    assert_eq!(copied.parts[1].label, "P2");
    assert_eq!(copied.parts[1].registry, placed.parts[0].registry);
    assert_eq!(editor.edit(Edit::Undo {})?.parts, placed.parts);
    editor.edit(Edit::Redo {})?;
    editor.edit(Edit::Rotate {})?;
    let mirrored = editor.edit(Edit::Mirror {})?;
    assert_eq!(mirrored.parts[1].pins, placed.parts[0].pins);
    assert_eq!(mirrored.parts[1].registry, placed.parts[0].registry);
    let renumbered = editor.edit(Edit::Renumber {})?;
    assert_eq!(renumbered.parts[0].label, "P1");
    assert_eq!(renumbered.parts[1].label, "P2");
    Ok(())
}

#[test]
fn registry_failures_are_atomic_and_saved_identity_never_falls_back_by_caption()
-> Result<(), String> {
    let mut editor = editor();
    editor.place_component(&entry("owned_pot", 36), Point::new(1, 2))?;
    let before = serde_json::to_value(editor.snapshot()).unwrap();
    for entry in [entry("missing", 999), entry("family", -300)] {
        assert!(editor.place_component(&entry, Point::new(2, 3)).is_err());
        assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), before);
    }
    editor.native_file = true;
    assert!(
        editor
            .place_component(&entry("owned_pot", 36), Point::new(2, 3))
            .unwrap_err()
            .contains("native TSC")
    );
    editor.native_file = false;
    let path = test_file("registry-missing-symbol.tsm").map_err(|error| error.to_string())?;
    editor.save(&path)?;
    let mut missing = Editor {
        symbols: SymbolLibrary::at(None),
        ..Editor::default()
    };
    let opened = missing.open(&path)?;
    assert_eq!(opened.parts, editor.snapshot().parts);
    assert!(!opened.symbols[0].available);
    assert!(opened.symbols[0].notices[0].contains("Saved pins are retained"));
    assert!(missing.save(&path.with_extension("tsc")).is_err());
    std::fs::remove_file(path).map_err(|error| error.to_string())?;
    Ok(())
}
