use super::*;

#[path = "catalogue_tests.rs"]
mod catalogue_tests;
#[path = "macro_export_tests.rs"]
mod macro_export_tests;
#[path = "native_edit_tests.rs"]
mod native_edit_tests;
#[path = "properties_tests.rs"]
mod properties_tests;
#[path = "registry_tests.rs"]
mod registry_tests;
#[path = "rules_tests.rs"]
mod rules_tests;
#[path = "scopes_tests.rs"]
mod scopes_tests;
#[path = "selection_tests.rs"]
mod selection_tests;
#[path = "shape_tests.rs"]
mod shape_tests;
#[path = "targets_tests.rs"]
mod targets_tests;
#[path = "wire_routing_tests.rs"]
mod wire_routing_tests;

#[test]
fn drawing_commands_preserve_kinds_selection_history_and_saved_annotations() -> Result<(), String> {
    let mut editor = Editor::default();
    for kind in ShapeKind::ALL {
        editor.edit(Edit::Shape {
            kind,
            from: Point::new(5, 8),
            to: Point::new(15, 18),
        })?;
    }
    editor.edit(Edit::Note {
        kind: NoteKind::Text,
        at: Point::new(20, 25),
    })?;
    for kind in [NoteKind::Input, NoteKind::Output] {
        editor.edit(Edit::AnalysisMarker {
            kind,
            at: Point::new(20, 25),
            reference: Point::new(20, 29),
        })?;
    }
    editor.edit(Edit::Bus {
        from: Point::new(1, 2),
        to: Point::new(3, 4),
    })?;
    let snapshot = editor.snapshot();
    assert_eq!(
        snapshot
            .shapes
            .iter()
            .map(|shape| shape.kind)
            .collect::<Vec<_>>(),
        ShapeKind::ALL
    );
    assert_eq!(
        snapshot
            .notes
            .iter()
            .map(|note| note.text.as_str())
            .collect::<Vec<_>>(),
        ["Text", "In1", "Out1"]
    );
    assert_eq!(snapshot.wires[0].kind, WireKind::Bus);
    let id = snapshot.shapes[0].id;
    assert_eq!(
        editor
            .edit(Edit::Select {
                id: Some(id.number())
            })?
            .selected,
        [id.number()]
    );
    let moved = editor.edit(Edit::Move { dx: 2, dy: 3 })?;
    assert_eq!(moved.shapes[0].from, Point::new(7, 11));
    assert_eq!(editor.edit(Edit::Undo {})?.shapes, snapshot.shapes);
    editor.edit(Edit::SelectAll {})?;
    assert_eq!(editor.snapshot().selected.len(), 12);
    let path = test_file("drawing-roundtrip.tsm").map_err(|error| error.to_string())?;
    editor.save(&path)?;
    let mut reopened = Editor::default();
    let saved = reopened.open(&path)?;
    assert_eq!(saved.notes, snapshot.notes);
    assert_eq!(saved.shapes, snapshot.shapes);
    assert_eq!(saved.wires, snapshot.wires);
    std::fs::remove_file(path).map_err(|error| error.to_string())?;
    Ok(())
}

#[test]
fn component_placement_checks_ownership_and_changes_position_and_rotation_together()
-> Result<(), String> {
    let mut editor = Editor::default();
    let initial = editor.edit(Edit::Place {
        kind: "R".into(),
        at: Point::new(4, 5),
    })?;
    let part = &initial.parts[0];
    let id = part.id.number();
    let owner = initial.interactive_owner;
    let place = |owner: String, from, from_rotation| {
        Edit::ComponentPlacement(ComponentPlacement {
            owner,
            id,
            from,
            from_rotation,
            at: Point::new(-8, 24),
            rotation: Rotation::ThreeQuarters,
        })
    };
    editor.edit(Edit::Select { id: Some(id) })?;
    let wire = editor.edit(Edit::Wire {
        from: part.at,
        to: Point::new(4, 8),
    })?;
    for rejected in [
        place("other-document".into(), part.at, part.rotation),
        place(owner.clone(), Point::new(3, 5), part.rotation),
        place(owner.clone(), part.at, Rotation::Half),
    ] {
        assert!(editor.edit(rejected).is_err());
        assert_eq!(editor.snapshot().parts, initial.parts);
    }
    let command = serde_json::from_value(serde_json::json!({
        "type": "componentPlacement", "owner": owner, "id": id,
        "from": part.at, "fromRotation": part.rotation,
        "at": { "x": -8, "y": 24 }, "rotation": "ThreeQuarters"
    }))
    .map_err(|why| why.to_string())?;
    let moved = editor.edit(command)?;
    assert_eq!(moved.parts[0].at, Point::new(-8, 24));
    assert_eq!(moved.parts[0].rotation, Rotation::ThreeQuarters);
    assert_eq!(moved.wires, wire.wires);
    assert_eq!(moved.selected, [id]);

    editor.edit(place(
        owner.clone(),
        moved.parts[0].at,
        moved.parts[0].rotation,
    ))?;
    let undone = editor.edit(Edit::Undo {})?;
    assert_eq!(undone.parts, initial.parts);
    assert_eq!(undone.wires, wire.wires);
    assert_eq!(editor.edit(Edit::Redo {})?.parts, moved.parts);
    editor.edit(Edit::Lock { locked: true })?;
    assert!(
        editor
            .edit(place(
                owner.clone(),
                moved.parts[0].at,
                moved.parts[0].rotation
            ))
            .is_err()
    );
    editor.edit(Edit::Select { id: None })?;
    assert!(
        editor
            .edit(place(owner, moved.parts[0].at, moved.parts[0].rotation))
            .is_err()
    );
    Ok(())
}

#[test]
fn component_reference_edit_keeps_other_properties_and_rejects_stale_requests() -> Result<(), String>
{
    let mut editor = Editor::default();
    let initial = editor.edit(Edit::Place {
        kind: "R".into(),
        at: Point::new(4, 5),
    })?;
    let part = &initial.parts[0];
    let id = part.id.number();
    let rename = |owner: &str, previous: &str, label: &str| {
        Edit::ComponentReference(ComponentReference {
            owner: owner.into(),
            id,
            previous: previous.into(),
            label: label.into(),
        })
    };
    editor.edit(Edit::Select { id: Some(id) })?;
    let owner = &initial.interactive_owner;
    for rejected in [
        rename("other-document", "R1", "R8"),
        rename(owner, "R2", "R8"),
        rename(owner, "R1", "R\n8"),
    ] {
        assert!(editor.edit(rejected).is_err());
        assert_eq!(editor.snapshot().parts, initial.parts);
    }
    let mut expected = part.clone();
    expected.label = "R8".into();
    assert_eq!(editor.edit(rename(owner, "R1", "R8"))?.parts, [expected]);
    assert_eq!(editor.edit(Edit::Undo {})?.parts, initial.parts);
    editor.edit(Edit::Lock { locked: true })?;
    assert!(editor.edit(rename(owner, "R1", "R8")).is_err());
    Ok(())
}

#[test]
fn annotation_movement_overflow_is_refused_atomically() -> Result<(), String> {
    let mut editor = Editor::default();
    editor.edit(Edit::Shape {
        kind: ShapeKind::Line,
        from: Point::new(i32::MAX, 0),
        to: Point::new(i32::MAX, 2),
    })?;
    editor.edit(Edit::AnalysisMarker {
        kind: NoteKind::Input,
        at: Point::new(1, i32::MAX - 1),
        reference: Point::new(1, i32::MAX),
    })?;
    editor.edit(Edit::SelectAll {})?;
    let before = serde_json::to_value(editor.snapshot()).unwrap();
    for (dx, dy) in [(1, 0), (0, 1)] {
        assert!(
            editor
                .edit(Edit::Move { dx, dy })
                .unwrap_err()
                .contains("coordinate")
        );
        assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), before);
    }
    Ok(())
}

#[test]
fn output_placement_refuses_a_full_slot_table_and_reuses_the_first_freed_slot() -> Result<(), String>
{
    let mut editor = Editor::default();
    let at = Point::new(1, 2);
    let reference = Point::new(1, 3);
    let place = |reference| Edit::AnalysisMarker {
        kind: NoteKind::Output,
        at,
        reference,
    };
    let cancelled = editor.edit(place(at))?;
    assert!(cancelled.notes.is_empty());
    assert!(!cancelled.modified);
    assert!(!cancelled.can_undo);
    for _ in 0..100 {
        editor.edit(place(reference))?;
    }
    let full = editor.snapshot();
    assert!(!full.can_insert_output_marker);
    assert_eq!(
        full.notes
            .last()
            .and_then(|note| note.marker)
            .map(|marker| marker.subtype),
        Some(99)
    );
    assert!(
        editor
            .edit(place(reference))
            .unwrap_err()
            .contains("100 output marker slots")
    );
    assert_eq!(editor.snapshot().notes, full.notes);
    editor.edit(Edit::Select {
        id: Some(full.notes[7].id.number()),
    })?;
    assert!(editor.edit(Edit::Delete {})?.can_insert_output_marker);
    let replaced = editor.edit(place(reference))?;
    let note = replaced
        .notes
        .last()
        .ok_or("Missing replacement output marker")?;
    assert_eq!(
        note.marker.ok_or("Missing replacement reference")?.subtype,
        7
    );
    assert_eq!(note.text, "Out8");
    assert!(!replaced.can_insert_output_marker);
    Ok(())
}

#[test]
fn migrated_clipboard_and_transform_commands_use_core_history() -> Result<(), String> {
    let mut editor = Editor::default();
    editor.edit(Edit::Place {
        kind: "R".into(),
        at: Point::new(5, 6),
    })?;
    editor.sheet.mark_saved();
    let selected = editor.edit(Edit::SelectAll {})?;
    assert_eq!(selected.selected.len(), 1);
    let copied = editor.edit(Edit::Copy {})?;
    assert!(!copied.modified);
    assert!(copied.can_paste);
    let pasted = editor.edit(Edit::Paste {})?;
    assert_eq!(pasted.parts.len(), 2);
    assert_eq!(pasted.parts[1].at, Point::new(7, 8));
    assert_eq!(pasted.parts[1].pins, pasted.parts[0].pins);
    assert!(
        editor
            .edit(Edit::RotateLeft {})
            .is_err_and(|e| e.contains("overlap"))
    );
    assert_eq!(editor.snapshot().parts, pasted.parts);
    editor.edit(Edit::Move { dx: 8, dy: 0 })?;
    let rotated = editor.edit(Edit::RotateLeft {})?;
    assert_eq!(
        rotated.parts[1].rotation,
        tiara_circuit::schematic_document::Rotation::ThreeQuarters
    );
    let hidden = editor.edit(Edit::Hide {})?;
    assert!(hidden.parts[1].hidden);
    let locked = editor.edit(Edit::Lock { locked: true })?;
    assert!(locked.parts[1].locked);
    let unlocked = editor.edit(Edit::ClearLocks {})?;
    assert!(!unlocked.parts[1].locked);
    let cut = editor.edit(Edit::Cut {})?;
    assert_eq!(cut.parts.len(), 1);
    assert_eq!(editor.edit(Edit::Undo {})?.parts.len(), 2);
    Ok(())
}

#[test]
fn clipboard_overflow_is_refused_without_changing_the_document() -> Result<(), String> {
    let mut editor = Editor::default();
    editor.edit(Edit::Place {
        kind: "R".into(),
        at: Point::new(i32::MAX, 6),
    })?;
    editor.edit(Edit::SelectAll {})?;
    editor.edit(Edit::Copy {})?;
    let before = serde_json::to_value(editor.snapshot()).unwrap();
    assert!(
        editor
            .edit(Edit::Paste {})
            .unwrap_err()
            .contains("coordinate")
    );
    assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), before);
    Ok(())
}

#[test]
fn migrated_arrangement_preserves_order_history_and_rejects_unknown_commands() -> Result<(), String>
{
    let mut editor = Editor::default();
    for x in [3, 13, 23] {
        editor.edit(Edit::Place {
            kind: "R".into(),
            at: Point::new(x, 6),
        })?;
    }
    let original = editor.snapshot();
    let id = original.parts[1].id;
    editor.edit(Edit::Select {
        id: Some(id.number()),
    })?;
    let arranged = editor.edit(Edit::Arrange {
        command: "mnBringToFront".into(),
    })?;
    assert_eq!(arranged.parts.last().map(|part| part.id), Some(id));
    assert_eq!(editor.edit(Edit::Undo {})?.parts, original.parts);
    let before = serde_json::to_value(editor.snapshot()).unwrap();
    assert!(
        editor
            .edit(Edit::Arrange {
                command: "unknown".into()
            })
            .is_err()
    );
    assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), before);
    Ok(())
}

#[test]
fn save_existing_retains_path_and_dirty_state_on_failure() -> Result<(), String> {
    let mut editor = Editor::default();
    assert!(editor.save_existing()?.is_none());
    let path = test_file("save-current.tsm").map_err(|error| error.to_string())?;
    editor.example();
    editor.save(&path)?;
    editor.edit(Edit::SelectAll {})?;
    editor.edit(Edit::Move { dx: 1, dy: 2 })?;
    assert!(!editor.save_existing()?.ok_or("saved snapshot")?.modified);
    let saved = macro_file::read(&path).map_err(|error| error.to_string())?;
    assert_eq!(saved.circuit.parts(), editor.sheet.document().parts());
    std::fs::remove_file(&path).map_err(|error| error.to_string())?;
    std::fs::create_dir(&path).map_err(|error| error.to_string())?;
    editor.edit(Edit::Move { dx: 1, dy: 0 })?;
    let before = serde_json::to_value(editor.snapshot()).unwrap();
    assert!(editor.save_existing().is_err());
    assert_eq!(editor.path.as_deref(), Some(path.as_path()));
    assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), before);
    std::fs::remove_dir(&path).map_err(|error| error.to_string())?;
    Ok(())
}

#[test]
fn installed_native_library_supplies_imported_part_pins() -> Result<(), String> {
    let Some(_root) = std::env::var_os("TIARA_TINA_HOME").map(PathBuf::from) else {
        return Ok(());
    };
    let source = Path::new(env!("TIARA_TEST_FIXTURES")).join("analog/rlc.tsc");
    let mut editor = Editor::default();
    let snapshot = editor.open(&source)?;
    assert!(
        snapshot
            .parts
            .iter()
            .filter(|part| matches!(part.kind.as_str(), "R" | "C" | "L"))
            .all(|part| !part.pins.is_empty()),
        "native passives must use actual installed pins"
    );
    assert_eq!(snapshot.format, Format::Tsc);
    assert_eq!(snapshot.access, Access::Edit);
    assert!(snapshot.symbols.iter().all(|symbol| symbol.available));
    assert!(
        snapshot
            .symbols
            .iter()
            .all(|symbol| symbol.notices.is_empty()),
        "verified RLC primitives must have no decoder-gap notices"
    );
    for part in snapshot
        .parts
        .iter()
        .filter(|part| matches!(part.kind.as_str(), "R" | "C" | "L" | "VG"))
    {
        let symbol = snapshot
            .symbols
            .iter()
            .find(|symbol| symbol.id == part.id.number())
            .ok_or("native body projection missing")?;
        assert!(
            !symbol.primitives.is_empty(),
            "{} must project body geometry",
            part.kind
        );
    }
    let resistor = snapshot
        .parts
        .iter()
        .find(|part| part.kind == "R")
        .ok_or("native resistor missing")?;
    let symbol = snapshot
        .symbols
        .iter()
        .find(|symbol| symbol.id == resistor.id.number())
        .ok_or("resistor geometry missing")?;
    assert_eq!(symbol.class, Some(0x20a));
    assert!(symbol.primitives.iter().any(|primitive| matches!(primitive,
        symbols::Primitive::Shape { mode: tiara_circuit::ddb_graphics::ShapeMode::Rectangle, from, to, .. }
            if *from == symbols::LocalPoint { x: 1.0, y: -0.5 }
                && *to == symbols::LocalPoint { x: 4.0, y: 0.5 })));
    assert_native_source_primitives(&snapshot)?;
    let expected = snapshot.symbols.clone();
    editor.symbols = tiara_circuit::symbol_library::SymbolLibrary::at(None);
    let selected = editor.edit(Edit::Select {
        id: Some(resistor.id.number()),
    })?;
    assert_eq!(
        selected.symbols, expected,
        "snapshots must use prepared geometry"
    );
    assert!(!selected.modified);
    assert!(!selected.can_undo);
    Ok(())
}

fn assert_native_source_primitives(snapshot: &Snapshot) -> Result<(), String> {
    let source_part = snapshot
        .parts
        .iter()
        .find(|part| part.kind == "VG")
        .ok_or("native voltage generator missing")?;
    let source_symbol = snapshot
        .symbols
        .iter()
        .find(|symbol| symbol.id == source_part.id.number())
        .ok_or("source symbol missing")?;
    assert!(source_symbol.primitives.iter().any(|primitive| matches!(
        primitive,
        symbols::Primitive::Shape {
            mode: tiara_circuit::ddb_graphics::ShapeMode::Ellipse,
            ..
        }
    )));
    assert!(source_symbol.primitives.iter().any(
        |primitive| matches!(primitive, symbols::Primitive::Text { text, font, at, .. }
        if text == "+" && font == "Arial" && *at == symbols::LocalPoint { x: 0.125, y: -1.875 })
    ));
    let inductor = snapshot
        .parts
        .iter()
        .find(|part| part.kind == "L")
        .ok_or("inductor missing")?;
    assert!(
        snapshot
            .symbols
            .iter()
            .find(|symbol| symbol.id == inductor.id.number())
            .ok_or("inductor symbol missing")?
            .primitives
            .iter()
            .any(|primitive| matches!(
                primitive,
                symbols::Primitive::Shape {
                    mode: tiara_circuit::ddb_graphics::ShapeMode::QuarterArc,
                    ..
                }
            ))
    );
    Ok(())
}

fn owned_native_classes() -> Vec<u8> {
    let record = |tag: u16, version: u16, data: &[u8]| {
        let mut bytes = tag.to_le_bytes().to_vec();
        bytes.extend(version.to_le_bytes());
        bytes.extend(u32::try_from(data.len()).unwrap().to_le_bytes());
        bytes.extend_from_slice(data);
        bytes
    };
    let mut descriptor = Vec::new();
    for text in ["Circuit Description", "V1.10", "", "", "TINA", ""] {
        descriptor.push(u8::try_from(text.len() + 1).unwrap());
        descriptor.extend(text.as_bytes());
        descriptor.push(0);
    }
    descriptor.extend(0_u32.to_le_bytes());
    let mut source = b"OBSS\x1a\x01\0".to_vec();
    source.extend(0_u32.to_le_bytes());
    source.extend(record(2, 0, &descriptor));
    let mut body = vec![0; 13];
    body[9..13].copy_from_slice(&1_u32.to_le_bytes());
    body.extend([b'R', 0, 0, 0]);
    body.extend(b"owned opaque test tail");
    for class in [0x204, 0x20a, 0x220] {
        source.extend(record(class, 0x46, &body));
    }
    source.extend(record(0xff, 0, &[]));
    source
}

#[test]
fn installed_native_projection_uses_class_identity_when_all_labels_are_r() -> Result<(), String> {
    let Some(_root) = std::env::var_os("TIARA_TINA_HOME") else {
        return Ok(());
    };
    let path = test_file("native-classes.tsc").map_err(|error| error.to_string())?;
    let source = owned_native_classes();
    std::fs::write(&path, &source).map_err(|error| error.to_string())?;
    let mut editor = Editor::default();
    let snapshot = editor.open(&path)?;
    assert_eq!(snapshot.parts.len(), 3);
    assert!(snapshot.parts.iter().all(|part| part.kind == "R"));
    assert_eq!(snapshot.symbols[0].class, Some(0x204));
    assert_eq!(snapshot.symbols[0].name, "Terminal");
    assert_eq!(snapshot.parts[0].pins.len(), 1);
    assert_ne!(
        snapshot.symbols[0].primitives,
        snapshot.symbols[1].primitives
    );
    assert_eq!(snapshot.symbols[1].class, Some(0x20a));
    assert_eq!(snapshot.parts[1].pins.len(), 2);
    assert!(!snapshot.symbols[2].available);
    assert_eq!(snapshot.symbols[2].name, "Unknown native symbol");
    assert!(
        snapshot
            .notices
            .iter()
            .any(|notice| notice.contains("0x0220"))
    );
    editor.save(&path)?;
    assert_eq!(
        std::fs::read(&path).map_err(|error| error.to_string())?,
        source
    );
    std::fs::remove_file(path).map_err(|error| error.to_string())?;
    Ok(())
}

#[test]
fn native_projection_without_an_installation_draws_each_rlc_symbol() -> Result<(), String> {
    let path = Path::new(env!("TIARA_TEST_FIXTURES")).join("analog/rlc.tsc");
    let mut editor = Editor {
        symbols: tiara_circuit::symbol_library::SymbolLibrary::at(None),
        ..Editor::default()
    };
    let snapshot = editor.open(&path)?;
    assert_eq!(snapshot.parts.len(), 6);
    assert_eq!(snapshot.symbols.len(), snapshot.parts.len());
    assert!(snapshot.parts.iter().all(|part| !part.pins.is_empty()));
    assert!(
        snapshot
            .symbols
            .iter()
            .all(|symbol| symbol.available && !symbol.primitives.is_empty())
    );
    assert!(
        !snapshot
            .notices
            .iter()
            .any(|notice| notice.contains("symbol unavailable"))
    );
    assert!(!snapshot.modified);
    Ok(())
}

#[test]
fn imported_tsm_keeps_explicit_pins_instead_of_using_installed_stock_geometry() -> Result<(), String>
{
    let path = test_file("explicit-pins.tsm").map_err(|error| error.to_string())?;
    let pins = vec![
        Pin::new("1", Point::new(0, 0)),
        Pin::new("2", Point::new(-5, 0)),
    ];
    let mut sheet = Sheet::default();
    sheet.place_pinned("R", Point::new(4, 5), pins.clone());
    macro_file::write(
        &path,
        &macro_file::Macro {
            circuit: sheet.project_document(),
            ..macro_file::Macro::default()
        },
    )
    .map_err(|error| error.to_string())?;
    let mut editor = Editor::default();
    let snapshot = editor.open(&path)?;
    assert_eq!(snapshot.format, Format::Tsm);
    assert!(snapshot.symbols.is_empty());
    assert_eq!(snapshot.parts[0].pins, pins);
    assert!(
        snapshot
            .notices
            .iter()
            .any(|notice| notice.contains("pin layout differs"))
    );
    assert!(!snapshot.modified);
    std::fs::remove_file(path).map_err(|error| error.to_string())?;
    Ok(())
}

#[test]
fn placement_value_and_history_are_core_edits() -> Result<(), String> {
    let mut editor = Editor::default();
    let placed = editor.edit(Edit::Place {
        kind: "R".into(),
        at: Point::new(8, 9),
    })?;
    assert_eq!(placed.parts.len(), 1);
    assert_eq!(placed.parts[0].pins.len(), 2);
    assert_eq!(placed.parts[0].value, "1k");
    let id = placed.parts[0].id.number();
    editor.edit(Edit::Value {
        id,
        value: "2k".into(),
    })?;
    assert_eq!(editor.edit(Edit::Undo {})?.parts[0].value, "1k");
    assert_eq!(editor.edit(Edit::Redo {})?.parts[0].value, "2k");
    editor.edit(Edit::Undo {})?;
    assert!(editor.edit(Edit::Undo {})?.parts.is_empty());
    Ok(())
}

#[test]
fn refused_edit_keeps_document_and_history() -> Result<(), String> {
    let mut editor = Editor::default();
    assert!(
        editor
            .edit(Edit::Place {
                kind: "unknown".into(),
                at: Point::default()
            })
            .is_err()
    );
    assert!(!editor.snapshot().can_undo);
    assert!(editor.edit(Edit::Select { id: Some(1000) }).is_err());
    let placed = editor.edit(Edit::Place {
        kind: "V".into(),
        at: Point::default(),
    })?;
    assert!(
        editor
            .edit(Edit::Value {
                id: placed.parts[0].id.number(),
                value: "10\n.END".into()
            })
            .is_err()
    );
    assert_eq!(editor.snapshot().parts[0].value, "10");
    Ok(())
}

#[test]
fn example_solves_the_expected_divider() -> Result<(), String> {
    let mut editor = Editor::default();
    editor.example();
    let netlist = spice_netlist::of(editor.sheet.document(), "Divider");
    assert!(netlist.wanting.is_empty(), "{:?}", netlist.wanting);
    let table = dc_solver::operating_point(&netlist).map_err(|error| error.to_string())?;
    // Equal resistors divide the 10 V source in half.
    let expected = 10.0 * 1000.0 / (1000.0 + 1000.0);
    assert!(
        table
            .rows
            .iter()
            .flatten()
            .any(|value| (value - expected).abs() < 1e-9)
    );
    assert!(editor.operating_point()?.contains("5.000000"));
    Ok(())
}

#[test]
fn ipc_contract_is_tagged_and_rejects_unknown_fields() -> Result<(), serde_json::Error> {
    let edit: Edit = serde_json::from_str(r#"{"type":"place","kind":"C","at":{"x":4,"y":5}}"#)?;
    assert!(matches!(edit, Edit::Place { .. }));
    assert!(serde_json::from_str::<Edit>(r#"{"type":"undo","path":"somewhere"}"#).is_err());
    let snapshot = serde_json::to_value(Editor::default().snapshot())?;
    assert_eq!(snapshot["canUndo"], false);
    assert!(snapshot.get("native_source").is_none());
    Ok(())
}

#[test]
fn failed_open_or_save_preserves_the_current_document() {
    let mut editor = Editor::default();
    editor.example();
    let before = editor.netlist();
    assert!(
        editor
            .open(Path::new("this-file-does-not-exist.tsc"))
            .is_err()
    );
    assert!(editor.save(Path::new("wrong-extension.json")).is_err());
    assert_eq!(editor.netlist(), before);
    assert!(editor.is_modified());
}

pub(super) fn test_file(name: &str) -> Result<PathBuf, std::io::Error> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../.temp/tauri-draft-tests");
    std::fs::create_dir_all(&folder)?;
    Ok(folder.join(format!("{}-{name}", std::process::id())))
}

#[test]
fn saving_and_reopening_a_draft_preserves_pins_values_connectivity_and_metadata()
-> Result<(), String> {
    let path = test_file("divider.tsm").map_err(|error| error.to_string())?;
    let mut editor = Editor::default();
    editor.example();
    editor.macro_metadata.name = "Divider".into();
    editor.macro_metadata.parameters = "R=1k".into();
    let expected_netlist = editor.netlist();
    let expected_result = editor.operating_point()?;
    let snapshot = editor.save(&path)?;
    assert!(!snapshot.modified);
    let mut reopened = Editor::default();
    let snapshot = reopened.open(&path)?;
    assert!(!snapshot.modified);
    assert_eq!(snapshot.access, Access::Edit);
    assert_eq!(snapshot.parts.len(), 4);
    assert_eq!(reopened.netlist(), expected_netlist);
    assert_eq!(reopened.operating_point()?, expected_result);
    assert_eq!(reopened.macro_metadata.name, "Divider");
    assert_eq!(reopened.macro_metadata.parameters, "R=1k");
    std::fs::remove_file(path).map_err(|error| error.to_string())?;
    Ok(())
}

#[test]
fn native_import_keeps_native_solver_gating_and_an_unchanged_copy_keeps_every_byte()
-> Result<(), String> {
    let source = test_file("source.tsc").map_err(|error| error.to_string())?;
    let copy = test_file("copy.tsc").map_err(|error| error.to_string())?;
    let mut sheet = Sheet::default();
    let id = sheet.place("R", Point::new(5, 10));
    sheet.set_value(id, "1k");
    schematic_file::write(&source, &mut sheet).map_err(|error| error.to_string())?;
    let original = std::fs::read(&source).map_err(|error| error.to_string())?;
    let mut editor = Editor::default();
    let snapshot = editor.open(&source)?;
    assert_eq!(snapshot.access, Access::Edit);
    assert!(!snapshot.modified);
    assert!(editor.operating_point().is_err());
    editor.save(&copy)?;
    assert_eq!(
        std::fs::read(&copy).map_err(|error| error.to_string())?,
        original
    );
    std::fs::remove_file(source).map_err(|error| error.to_string())?;
    std::fs::remove_file(copy).map_err(|error| error.to_string())?;
    Ok(())
}
#[path = "drag_tests.rs"]
mod drag_tests;
