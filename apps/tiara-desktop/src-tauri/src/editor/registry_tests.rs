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
    editor.edit(Edit::Move { dx: 20, dy: 0 })?;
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

#[test]
fn registry_resistor_and_capacitor_load_the_same_divider_after_reopening() -> Result<(), String> {
    let drawing = |designator: &str| SymbolDrawing {
        designator: designator.into(),
        figures: vec![Figure::Line {
            from: Place { x: 0, y: 0 },
            to: Place { x: 0, y: 192 },
        }],
        // The drawing stores pin 2 before pin 1.
        pins: vec![
            Pin::new("2", Point::new(0, 24)),
            Pin::new("1", Point::new(0, 0)),
        ],
    };
    let mut editor = Editor::default();
    editor.example();
    editor.symbols = SymbolLibrary::holding(
        "DEVICES",
        BTreeMap::from([("9".into(), drawing("R")), ("10".into(), drawing("C"))]),
    );
    for (id, code, handler, x) in [
        ("id_component_resistor", 9, "TResistor", 64),
        ("id_component_capacitor", 10, "TCapacitor", 84),
    ] {
        let placed = editor.place_component(
            &Entry {
                handler: handler.into(),
                source: Source::Library("AnaComps.dll".into()),
                ..entry(id, code)
            },
            Point::new(x, 12),
        )?;
        for y in [12, 36] {
            editor.edit(Edit::Wire {
                from: Point::new(x - 20, y),
                to: Point::new(x, y),
            })?;
        }
        assert!(
            !placed
                .notices
                .iter()
                .any(|message| message.contains("Catalogue model simulation"))
        );
    }
    let measure = |editor: &mut Editor| -> Result<(), String> {
        let node = spice_netlist::node_at(editor.sheet.document(), Point::new(44, 12))
            .ok_or("missing output")?;
        assert!(editor.analysis_status().sources.iter().any(|s| s == "R3"));
        let prepared = editor.prepare_analysis(AnalysisRequest::OperatingPoint)?;
        let pages = prepared.execute_pages()?;
        let table = &pages[0].table;
        let output = table
            .columns
            .iter()
            .position(|key| key == &format!("V({node})"))
            .ok_or("missing voltage")?;
        let lower = 1.0 / (1.0 / 1000.0 + 1.0 / 1000.0);
        let expected = 10.0 * lower / (1000.0 + lower);
        assert!((table.rows[0][output] - expected).abs() < 1e-10);
        Ok(())
    };
    measure(&mut editor)?;
    let dir = tempfile::tempdir().map_err(|why| why.to_string())?;
    let path = dir.path().join("registry.tsm");
    editor.save(&path)?;
    let mut reopened = Editor {
        symbols: SymbolLibrary::at(None),
        ..Editor::default()
    };
    reopened.open(&path)?;
    measure(&mut reopened)
}
