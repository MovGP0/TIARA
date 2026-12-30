use super::*;

#[test]
fn marker_label_edit_checks_identity_and_round_trips_both_file_formats() -> Result<(), String> {
    for (name, kind) in [
        ("marker-label.tsc", NoteKind::Output),
        ("marker-label.tsm", NoteKind::Input),
    ] {
        let target = test_file(name).map_err(|why| why.to_string())?;
        let mut editor = Editor::default();
        if has_extension(&target, "tsc") {
            let source = Path::new(env!("TIARA_TEST_FIXTURES")).join("analog/step.tsc");
            let opened = editor.open(&source)?;
            let input = opened
                .notes
                .iter()
                .find(|note| note.kind == NoteKind::Input)
                .ok_or("Missing native input marker")?;
            editor.edit(Edit::Select {
                id: Some(input.id.number()),
            })?;
            let changed = editor.edit(Edit::MarkerLabel(MarkerLabel {
                owner: opened.interactive_owner,
                previous: Box::new(input.clone()),
                label: "Drive".into(),
            }))?;
            assert!(
                changed
                    .notes
                    .iter()
                    .any(|note| note.id == input.id && note.text == "Drive")
            );
        }
        let original = editor.edit(Edit::AnalysisMarker {
            kind,
            at: Point::new(9, 3),
            reference: Point::new(9, -5),
        })?;
        let note = original.notes.last().ok_or("Missing marker")?;
        let change = |owner: &str, previous: &Note, label: &str| {
            serde_json::from_value(serde_json::json!({
                "type":"markerLabel", "owner":owner, "previous":previous, "label":label
            }))
            .unwrap()
        };
        let owner = &original.interactive_owner;
        let label = "  Δ out:2 ";
        let mut stale = note.clone();
        stale.at.y += 1;
        for invalid in [
            change("stale", note, label),
            change(owner, &stale, label),
            change(owner, note, "a\nb"),
            change(owner, note, "a\0b"),
        ] {
            assert!(editor.edit(invalid).is_err());
            assert_eq!(editor.snapshot().notes, original.notes);
        }
        let updated = editor.edit(change(owner, note, label))?;
        let mut expected = original.notes.clone();
        expected.last_mut().unwrap().text = label.into();
        assert_eq!(updated.notes, expected);
        assert!(editor.edit(change(owner, note, "stale")).is_err());
        assert_eq!(editor.edit(Edit::Undo {})?.notes, original.notes);
        assert!(editor.edit(change(owner, note, &note.text))?.can_redo);
        assert_eq!(editor.edit(Edit::Redo {})?.notes, expected);
        let current = expected.last().unwrap();
        let cleared = editor.edit(change(owner, current, ""))?;
        assert!(cleared.notes.last().unwrap().text.is_empty());
        assert_eq!(editor.edit(Edit::Undo {})?.notes, expected);
        editor.edit(Edit::Select { id: None })?;
        assert!(
            editor
                .edit(change(owner, expected.last().unwrap(), "wrong selection"))
                .is_err()
        );
        editor.save(&target)?;
        let reopened = editor.open(&target)?;
        assert_eq!(reopened.notes, expected);
        std::fs::remove_file(target).map_err(|why| why.to_string())?;
    }
    Ok(())
}

#[test]
fn footprint_report_checks_scope_and_persists_one_native_transaction() -> Result<(), String> {
    let source = Path::new(env!("TIARA_TEST_FIXTURES")).join("analog/rlc.tsc");
    let target = test_file("footprints.tsc").map_err(|why| why.to_string())?;
    let mut editor = Editor::default();
    let opened = editor.open(&source)?;
    let owner = opened.interactive_owner.as_str();
    let row = |component: &str| {
        opened
            .footprints
            .iter()
            .find(|row| row.component == component)
            .ok_or("missing package")
    };
    let r = row("R")?;
    let c = row("C")?;
    let edit = |owner: &str, name: &str| {
        serde_json::from_value::<Edit>(serde_json::json!({
            "type":"footprints", "owner":owner, "changes":[
                {"id":r.id, "previous":r.footprint, "footprint":"R_0805"},
                {"id":c.id, "previous":c.footprint, "footprint":name}
            ]
        }))
        .map_err(|why| why.to_string())
    };
    assert!(editor.edit(edit("other", "C_1206")?).is_err());
    assert!(editor.edit(edit(owner, "NOPCB")?).is_err());
    assert_eq!(editor.snapshot().parts, opened.parts);
    let updated = editor.edit(edit(owner, "C_1206")?)?;
    assert_eq!(updated.wires, opened.wires);
    assert!(updated.modified);
    assert!(editor.edit(edit(owner, "C_1206")?).is_err());
    assert_eq!(editor.edit(Edit::Undo {})?.parts, opened.parts);
    assert_eq!(editor.edit(Edit::Redo {})?.parts, updated.parts);
    editor.save(&target)?;
    let reopened = editor.open(&target)?;
    assert!(!reopened.modified);
    for (component, footprint) in [("R", "R_0805"), ("C", "C_1206")] {
        assert!(
            reopened
                .footprints
                .iter()
                .any(|r| r.component == component && r.footprint == footprint)
        );
    }
    std::fs::remove_file(target).map_err(|why| why.to_string())?;
    Ok(())
}

fn native_file(name: &str) -> Result<PathBuf, String> {
    let path = test_file(name).map_err(|error| error.to_string())?;
    let mut sheet = Sheet::default();
    let id = sheet.place("R", Point::new(5, 10));
    sheet.set_value(id, "1k");
    schematic_file::write(&path, &mut sheet).map_err(|error| error.to_string())?;
    Ok(path)
}

#[test]
fn native_input_marker_moves_as_a_pair_and_reopens_through_the_editor() -> Result<(), String> {
    let source = Path::new(env!("TIARA_TEST_FIXTURES")).join("analog/step.tsc");
    let target = test_file("native-input-marker.tsc").map_err(|error| error.to_string())?;
    let mut editor = Editor::default();
    let opened = editor.open(&source)?;
    let input = opened
        .notes
        .iter()
        .find(|note| note.kind == NoteKind::Input && note.marker.is_some())
        .ok_or("Missing input marker")?;
    editor.edit(Edit::Select {
        id: Some(input.id.number()),
    })?;
    let refused = editor
        .edit(Edit::Move {
            dx: 0,
            dy: i32::MAX - 23,
        })
        .unwrap_err();
    assert!(refused.contains("coordinate range"));
    assert_eq!(editor.snapshot().notes, opened.notes);

    let moved = editor.edit(Edit::Move { dx: 4, dy: -2 })?;
    let input_after = moved
        .notes
        .iter()
        .find(|note| note.id == input.id)
        .ok_or("Missing moved input marker")?;
    assert_eq!(input_after.at, Point::new(27, 18));
    assert_eq!(
        input_after
            .marker
            .ok_or("Missing second terminal")?
            .reference,
        Point::new(27, 23)
    );
    assert!(
        moved
            .notes
            .iter()
            .zip(&opened.notes)
            .all(|(after, before)| { before.id == input.id || after == before })
    );
    editor.save(&target)?;
    let reopened = editor.open(&target)?;
    assert_eq!(reopened.notes, moved.notes);
    std::fs::remove_file(target).map_err(|error| error.to_string())?;
    Ok(())
}

#[test]
fn native_marker_commands_save_with_ordered_terminals_and_the_first_available_subtype()
-> Result<(), String> {
    let source = Path::new(env!("TIARA_TEST_FIXTURES")).join("analog/step.tsc");
    let target = test_file("native-marker-placement.tsc").map_err(|error| error.to_string())?;
    let mut editor = Editor::default();
    let opened = editor.open(&source)?;
    let input = editor.edit(serde_json::from_value(serde_json::json!({
        "type": "analysisMarker", "kind": "Input", "at": { "x": 27, "y": 20 }, "reference": { "x": 27, "y": 25 }
    })).map_err(|error| error.to_string())?)?;
    let out = editor.edit(Edit::AnalysisMarker {
        kind: NoteKind::Output,
        at: Point::new(29, 25),
        reference: Point::new(29, 20),
    })?;
    assert_eq!(out.wires, opened.wires);
    let count = opened.notes.len();
    assert_eq!(out.notes.len(), count + 2);
    assert_eq!(&out.notes[..count], opened.notes.as_slice());
    let placed_input = &out.notes[count];
    let placed_output = &out.notes[count + 1];
    assert_eq!(placed_input.text, "In1");
    assert_eq!(
        placed_input.marker.ok_or("Missing input marker")?.subtype,
        -1
    );
    assert_eq!(placed_output.text, "Out1");
    assert_eq!(placed_output.at, Point::new(29, 25));
    let marker = placed_output.marker.ok_or("Missing output marker")?;
    assert_eq!(marker.reference, Point::new(29, 20));
    assert_eq!(marker.subtype, 1);
    assert_eq!(out.selected, [placed_output.id.number()]);
    assert_eq!(editor.edit(Edit::Undo {})?.notes, input.notes);
    assert_eq!(editor.edit(Edit::Redo {})?.notes, out.notes);
    let before = serde_json::to_value(editor.snapshot()).unwrap();
    assert!(
        editor
            .edit(Edit::AnalysisMarker {
                kind: NoteKind::Output,
                at: Point::new(400_000, 20),
                reference: Point::new(0, 0)
            })
            .is_err()
    );
    assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), before);
    editor.save(&target)?;
    let reopened = editor.open(&target)?;
    assert_eq!(reopened.notes, out.notes);
    assert_eq!(reopened.wires, out.wires);
    std::fs::remove_file(target).map_err(|error| error.to_string())?;
    Ok(())
}

#[test]
fn a_failed_native_caption_read_keeps_the_current_document_and_history() -> Result<(), String> {
    let mut source = owned_native_classes();
    let prefix =
        19 + usize::try_from(u32::from_le_bytes(source[15..19].try_into().unwrap())).unwrap();
    let first_size = usize::try_from(u32::from_le_bytes(
        source[prefix + 4..prefix + 8].try_into().unwrap(),
    ))
    .unwrap();
    let count_at = prefix + 8 + first_size + 8 + 9;
    source[count_at..count_at + 4].copy_from_slice(&256_u32.to_le_bytes());
    let path = test_file("invalid-native-caption.tsc").map_err(|error| error.to_string())?;
    std::fs::write(&path, source).map_err(|error| error.to_string())?;
    let mut editor = Editor::default();
    editor.example();
    let before = serde_json::to_value(editor.snapshot()).unwrap();
    let error = editor.open(&path).unwrap_err();
    assert!(error.contains("0x020A"));
    assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), before);
    std::fs::remove_file(path).map_err(|error| error.to_string())?;
    Ok(())
}

#[test]
fn native_ground_refusals_are_atomic_and_own_tsm_ground_keeps_transform_support()
-> Result<(), String> {
    let input = Path::new(env!("TIARA_TEST_FIXTURES")).join("analog/rlc.tsc");
    let source = std::fs::read(&input).unwrap();
    let mut editor = Editor::default();
    let snapshot = editor.open(&input)?;
    let id = snapshot
        .parts
        .iter()
        .find(|part| part.kind == "GND")
        .unwrap()
        .id
        .number();
    editor.edit(Edit::Select { id: Some(id) })?;
    let before = serde_json::to_value(editor.snapshot()).unwrap();
    for edit in [
        Edit::Rotate {},
        Edit::Mirror {},
        Edit::ComponentPlacement(ComponentPlacement {
            owner: snapshot.interactive_owner.clone(),
            id,
            from: Point::new(19, 24),
            from_rotation: Rotation::None,
            at: Point::new(20, 26),
            rotation: Rotation::Quarter,
        }),
        Edit::Value {
            id,
            value: "2k".into(),
        },
    ] {
        let error = editor.edit(edit).unwrap_err();
        assert!(error.contains("Native Ground"));
        assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), before);
        assert_eq!(std::fs::read(&input).unwrap(), source);
    }
    let moved = editor.edit(Edit::ComponentPlacement(ComponentPlacement {
        owner: snapshot.interactive_owner,
        id,
        from: Point::new(19, 24),
        from_rotation: Rotation::None,
        at: Point::new(20, 26),
        rotation: Rotation::None,
    }))?;
    assert_eq!(
        moved
            .parts
            .iter()
            .find(|part| part.id.number() == id)
            .unwrap()
            .at,
        Point::new(20, 26)
    );
    assert!(moved.modified);
    editor.new_document();
    let placed = editor.edit(Edit::Place {
        kind: "GND".into(),
        at: Point::new(4, 5),
    })?;
    let id = placed.parts[0].id.number();
    editor.edit(Edit::Select { id: Some(id) })?;
    editor.edit(Edit::Rotate {})?;
    let mirrored = editor.edit(Edit::Mirror {})?;
    assert_eq!(
        mirrored.parts[0].rotation,
        tiara_circuit::schematic_document::Rotation::Quarter
    );
    assert!(mirrored.parts[0].mirrored);
    assert_eq!(mirrored.format, Format::Tsm);
    Ok(())
}

#[test]
fn native_bus_edit_survives_undo_redo_and_reopen() -> Result<(), String> {
    let path = native_file("native-bus.tsc")?;
    let mut editor = Editor::default();
    editor.open(&path)?;
    let from = Point::new(1, 2);
    let to = Point::new(3, 4);
    let edited = editor.edit(Edit::Bus { from, to })?;
    assert_eq!(edited.wires[0].kind, WireKind::Bus);
    assert!(editor.edit(Edit::Undo {})?.wires.is_empty());
    editor.edit(Edit::Redo {})?;
    editor.save(&path)?;
    let reopened = Editor::default().open(&path)?;
    assert_eq!(reopened.wires.len(), 1);
    let bus = &reopened.wires[0];
    assert_eq!((bus.from, bus.to, bus.kind), (from, to, WireKind::Bus));
    std::fs::remove_file(path).map_err(|why| why.to_string())?;
    Ok(())
}

#[test]
fn native_refusals_and_failed_saves_preserve_selection_history_and_checkpoint() -> Result<(), String>
{
    let path = native_file("native-atomic.tsc")?;
    let original = std::fs::read(&path).unwrap();
    let mut editor = Editor::default();
    let opened = editor.open(&path)?;
    let id = opened.parts[0].id.number();
    editor.edit(Edit::Select { id: Some(id) })?;
    editor.edit(Edit::Move { dx: 1, dy: 0 })?;
    editor.edit(Edit::Undo {})?;
    let before = serde_json::to_value(editor.snapshot()).unwrap();
    for edit in [
        Edit::Move {
            dx: i32::MAX,
            dy: 0,
        },
        Edit::Move { dx: 40_000, dy: 0 },
        Edit::Value {
            id,
            value: "µ1".into(),
        },
        Edit::Value {
            id,
            value: "1".repeat(17),
        },
        Edit::Place {
            kind: "D".into(),
            at: Point::new(0, 0),
        },
        Edit::Hide {},
        Edit::Lock { locked: true },
        Edit::Bus {
            from: Point::new(1, 2),
            to: Point::new(40_000, 4),
        },
        Edit::Shape {
            kind: ShapeKind::Line,
            from: Point::new(1, 2),
            to: Point::new(3, 4),
        },
        Edit::Polygon {
            points: vec![Point::new(1, 2), Point::new(3, 4), Point::new(1, 4)],
        },
        Edit::Note {
            kind: NoteKind::Input,
            at: Point::new(4, 5),
        },
    ] {
        assert!(editor.edit(edit).is_err());
        assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), before);
        assert_eq!(std::fs::read(&path).unwrap(), original);
    }
    editor.edit(Edit::Redo {})?;
    let dirty = serde_json::to_value(editor.snapshot()).unwrap();
    assert!(editor.save(&path.join("cannot-create.tsc")).is_err());
    assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), dirty);
    assert!(editor.is_modified());
    assert_eq!(std::fs::read(&path).unwrap(), original);
    std::fs::remove_file(path).map_err(|error| error.to_string())?;
    Ok(())
}

#[test]
fn native_current_source_round_trips_without_an_installed_library() -> Result<(), String> {
    let path = native_file("native-current-fallback.tsc")?;
    let offline = || Editor {
        symbols: tiara_circuit::symbol_library::SymbolLibrary::at(None),
        ..Editor::default()
    };
    let mut editor = offline();
    let original = editor.open(&path)?;
    let placed = editor.edit(Edit::Place {
        kind: "I".into(),
        at: Point::new(20, 20),
    })?;
    assert_eq!(placed.parts.len(), original.parts.len() + 1);
    let source = placed.parts.last().unwrap();
    assert_eq!(source.pins.len(), 2);
    editor.save(&path)?;
    let mut reader = offline();
    let reopened = reader.open(&path)?;
    let saved = reopened.parts.last().unwrap();
    assert_eq!(
        reader.sheet.document().native_component_class(saved.id),
        Some(0x20e)
    );
    assert_eq!(saved.pins, source.pins);
    std::fs::remove_file(path).map_err(|error| error.to_string())?;
    Ok(())
}

#[test]
fn missing_installed_generator_pins_leave_the_sheet_unchanged() -> Result<(), String> {
    let path = native_file("native-missing-library.tsc")?;
    let incomplete = tiara_circuit::symbol_library::SymbolDrawing {
        designator: "IG".into(),
        figures: Vec::new(),
        pins: Vec::new(),
    };
    let mut editor = Editor {
        symbols: tiara_circuit::symbol_library::SymbolLibrary::holding(
            "DEVICES",
            [("15".into(), incomplete)].into(),
        ),
        ..Editor::default()
    };
    editor.open(&path)?;
    let before = serde_json::to_value(editor.snapshot()).unwrap();
    // Never mix the fallback contacts with a different installed body.
    let error = tiara_circuit::schematic_file::place_stock(
        &mut editor.sheet,
        &mut editor.symbols,
        "IG",
        Point::new(20, 20),
        "0",
    )
    .unwrap_err();
    assert_eq!(error.to_string(), "Installed native IG symbol unavailable");
    assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), before);
    std::fs::remove_file(path).map_err(|error| error.to_string())?;
    Ok(())
}

#[test]
fn native_undo_redo_restores_new_symbol_identity_and_saved_wire_edits() -> Result<(), String> {
    let path = native_file("native-history.tsc")?;
    let mut editor = Editor::default();
    let original = editor.open(&path)?;
    let placed = editor.edit(Edit::Place {
        kind: "R".into(),
        at: Point::new(30, 30),
    })?;
    let part = placed.parts.last().unwrap().clone();
    let symbol = placed.symbols.last().unwrap().clone();
    let undone = editor.edit(Edit::Undo {})?;
    assert_eq!(undone.parts.len(), original.parts.len());
    assert!(
        !undone
            .symbols
            .iter()
            .any(|symbol| symbol.id == part.id.number())
    );
    let redone = editor.edit(Edit::Redo {})?;
    assert_eq!(redone.parts.last().unwrap().pins, part.pins);
    assert_eq!(redone.symbols.last(), Some(&symbol));
    assert_eq!(
        editor.sheet.document().native_component_class(part.id),
        Some(0x20a)
    );
    let wired = editor.edit(Edit::Wire {
        from: Point::new(30, 30),
        to: Point::new(35, 30),
    })?;
    let wire = wired.wires.last().unwrap().id.number();
    editor.save(&path)?;
    editor.edit(Edit::Select { id: Some(wire) })?;
    let moved = editor.edit(Edit::Move { dx: 1, dy: -1 })?;
    assert_eq!(moved.wires.last().unwrap().from, Point::new(31, 29));
    assert_eq!(moved.wires.last().unwrap().to, Point::new(36, 29));
    editor.save(&path)?;
    let mut reopened = Editor::default();
    let reopened = reopened.open(&path)?;
    assert_eq!(reopened.wires.last().unwrap().from, Point::new(31, 29));
    assert_eq!(reopened.wires.last().unwrap().to, Point::new(36, 29));
    assert_eq!(
        editor.edit(Edit::Undo {})?.wires.last().unwrap().from,
        Point::new(30, 30)
    );
    assert!(editor.is_modified());
    assert_eq!(
        editor.edit(Edit::Redo {})?.wires.last().unwrap().from,
        Point::new(31, 29)
    );
    assert!(!editor.is_modified());
    assert!(editor.edit(Edit::Delete {})?.wires.is_empty());
    assert_eq!(editor.edit(Edit::Undo {})?.wires.len(), 1);
    std::fs::remove_file(path).map_err(|error| error.to_string())?;
    Ok(())
}

fn topology(editor: &Editor) -> Vec<Vec<(String, String)>> {
    let document = editor.sheet.document();
    let mut nets = tiara_circuit::netlist::nets(document)
        .into_iter()
        .map(|net| {
            let mut pins = net
                .pins
                .into_iter()
                .map(|(id, pin)| {
                    let part = document.parts().iter().find(|part| part.id == id).unwrap();
                    (part.label.clone(), pin)
                })
                .collect::<Vec<_>>();
            pins.sort();
            pins
        })
        .collect::<Vec<_>>();
    nets.sort();
    nets
}

#[test]
fn rlc_edits_reopen_with_the_expected_world_pins_and_connectivity() -> Result<(), String> {
    let input = Path::new(env!("TIARA_TEST_FIXTURES")).join("analog/rlc.tsc");
    let original = std::fs::read(&input).unwrap();
    let path = test_file("native-edited-rlc.tsc").map_err(|error| error.to_string())?;
    let mut editor = Editor::default();
    let opened = editor.open(&input)?;
    let part = opened.parts.iter().find(|part| part.kind == "R").unwrap();
    let id = part.id.number();
    assert_eq!(part.at, Point::new(19, 19));
    assert_eq!(part.pin_places()[1].1, Point::new(24, 19));
    let label = part.label.clone();
    editor.edit(Edit::Select { id: Some(id) })?;
    editor.edit(Edit::Value {
        id,
        value: "2k".into(),
    })?;
    editor.edit(Edit::Move { dx: 2, dy: -1 })?;
    editor.edit(Edit::Mirror {})?;
    editor.edit(Edit::Rotate {})?;
    editor.edit(Edit::Wire {
        from: Point::new(21, 13),
        to: Point::new(33, 24),
    })?;
    let expected_topology = topology(&editor);
    let saved = editor.save(&path)?;
    assert!(!saved.modified);
    let mut reopened = Editor::default();
    let result = reopened.open(&path)?;
    let part = result
        .parts
        .iter()
        .find(|part| part.label == label)
        .unwrap();
    assert_eq!(part.kind, "R");
    assert_eq!(part.value, "2k");
    assert_eq!(part.at, Point::new(21, 18));
    assert_eq!(
        part.rotation,
        tiara_circuit::schematic_document::Rotation::Quarter
    );
    assert!(part.mirrored);
    assert_eq!(
        part.pin_places()
            .into_iter()
            .map(|(_, at)| at)
            .collect::<Vec<_>>(),
        [Point::new(21, 18), Point::new(21, 13)]
    );
    assert_eq!(
        reopened.sheet.document().native_component_class(part.id),
        Some(0x20a)
    );
    assert_eq!(topology(&reopened), expected_topology);
    assert_eq!(std::fs::read(&input).unwrap(), original);
    std::fs::remove_file(path).map_err(|error| error.to_string())?;
    Ok(())
}

#[test]
fn installed_native_palette_orientations_topology_and_repeated_saves_keep_actual_pins()
-> Result<(), String> {
    if std::env::var_os("TIARA_TINA_HOME").is_none() {
        return Ok(());
    }
    let path = native_file("native-palette.tsc")?;
    let mut editor = Editor::default();
    editor.open(&path)?;
    for (kind, expected_kind, class) in [
        ("R", "R", 0x20a),
        ("C", "C", 0x20b),
        ("L", "L", 0x20c),
        ("V", "VS", 0x20f),
    ] {
        let placed = editor.edit(Edit::Place {
            kind: kind.into(),
            at: Point::new(20, 20),
        })?;
        let part = placed.parts.last().unwrap();
        assert_eq!(part.kind, expected_kind);
        assert_eq!(part.pins.len(), 2);
        assert_eq!(part.pins[0].offset, Point::new(0, 0));
        assert_eq!(part.pins[1].offset, Point::new(5, 0));
        assert_eq!(
            editor.sheet.document().native_component_class(part.id),
            Some(class)
        );
        assert!(placed.symbols.last().unwrap().available);
        let id = part.id.number();
        editor.edit(Edit::Select { id: Some(id) })?;
        for mirrored in [false, true] {
            if mirrored {
                editor.edit(Edit::Mirror {})?;
            }
            for _ in 0..4 {
                let current = editor.snapshot().parts.last().unwrap().clone();
                let expected = current
                    .pin_places()
                    .into_iter()
                    .map(|(name, at)| (name.to_owned(), at))
                    .collect::<Vec<_>>();
                editor.save(&path)?;
                let mut reopened = Editor::default();
                let saved = reopened.open(&path)?;
                let actual = saved.parts.last().unwrap();
                assert_eq!(
                    actual
                        .pin_places()
                        .into_iter()
                        .map(|(name, at)| (name.to_owned(), at))
                        .collect::<Vec<_>>(),
                    expected
                );
                assert_eq!(actual.rotation, current.rotation);
                assert_eq!(actual.mirrored, mirrored);
                editor.edit(Edit::Rotate {})?;
            }
        }
    }
    editor.edit(Edit::Wire {
        from: Point::new(20, 20),
        to: Point::new(25, 20),
    })?;
    let expected = topology(&editor);
    assert!(expected.iter().any(|net| net.len() >= 4));
    editor.save(&path)?;
    let mut reopened = Editor::default();
    reopened.open(&path)?;
    assert_eq!(topology(&reopened), expected);
    let id = editor.snapshot().parts[0].id.number();
    editor.edit(Edit::Select { id: Some(id) })?;
    editor.edit(Edit::Delete {})?;
    editor.save(&path)?;
    let survivor = editor.snapshot().parts[0].id.number();
    editor.edit(Edit::Value {
        id: survivor,
        value: "7k".into(),
    })?;
    editor.save(&path)?;
    let saved = reopened.open(&path)?;
    assert_eq!(saved.parts[0].value, "7k");
    assert_eq!(saved.parts.len(), 4);
    std::fs::remove_file(path).map_err(|error| error.to_string())?;
    Ok(())
}

#[test]
fn native_value_that_the_reader_cannot_recover_is_refused_atomically() -> Result<(), String> {
    let path = test_file("native-refused-value.tsc").map_err(|error| error.to_string())?;
    let mut source = Sheet::default();
    let id = source.place("R", Point::new(5, 10));
    source.set_value(id, "1k");
    schematic_file::write(&path, &mut source).map_err(|error| error.to_string())?;
    let bytes = std::fs::read(&path).unwrap();
    let mut editor = Editor::default();
    let opened = editor.open(&path)?;
    let before = serde_json::to_value(&opened).unwrap();
    assert!(
        editor
            .edit(Edit::Value {
                id: opened.parts[0].id.number(),
                value: "not-a-value".into()
            })
            .is_err()
    );
    assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), before);
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
    std::fs::remove_file(path).map_err(|error| error.to_string())?;
    Ok(())
}

#[test]
fn fixture_passive_value_edits_are_atomic_and_reopen_from_tsc() -> Result<(), String> {
    let input = Path::new(env!("TIARA_TEST_FIXTURES")).join("analog/rlc.tsc");
    let output =
        test_file("shipped-native-passive-values.tsc").map_err(|error| error.to_string())?;
    let mut editor = Editor::default();
    let original = editor.open(&input)?;
    let resistor = original.parts.iter().find(|part| part.kind == "R").unwrap();
    let id = resistor.id.number();
    assert_eq!(resistor.value, "100");
    assert!(
        editor
            .edit(Edit::Value {
                id,
                value: "1.0e999".into(),
            })
            .is_err()
    );
    assert_eq!(
        serde_json::to_value(editor.snapshot()).unwrap(),
        serde_json::to_value(original).unwrap()
    );
    editor.edit(Edit::Value {
        id,
        value: "2.2k".into(),
    })?;
    editor.save(&output)?;
    let mut reopened = Editor::default();
    let saved = reopened.open(&output)?;
    let resistor = saved.parts.iter().find(|part| part.kind == "R").unwrap();
    assert_eq!(resistor.value, "2.2k");
    std::fs::remove_file(output).map_err(|error| error.to_string())?;
    Ok(())
}

#[test]
fn native_adapter_value_move_and_history_round_trip() -> Result<(), String> {
    let path = test_file("native-edit.tsc").map_err(|error| error.to_string())?;
    let mut source = Sheet::default();
    let id = source.place("R", Point::new(5, 10));
    source.set_value(id, "1k");
    schematic_file::write(&path, &mut source).map_err(|error| error.to_string())?;
    let mut editor = Editor::default();
    let opened = editor.open(&path)?;
    let id = opened.parts[0].id.number();
    editor.edit(Edit::Select { id: Some(id) })?;
    editor.edit(Edit::Value {
        id,
        value: "2k".into(),
    })?;
    let moved = editor.edit(Edit::Move { dx: 3, dy: -2 })?;
    assert_eq!(moved.parts[0].at, Point::new(8, 8));
    assert!(moved.modified);
    assert_eq!(editor.edit(Edit::Undo {})?.parts[0].at, Point::new(5, 10));
    editor.edit(Edit::Redo {})?;
    editor.save(&path)?;
    let mut reopened = Editor::default();
    let result = reopened.open(&path)?;
    assert_eq!(result.parts[0].value, "2k");
    assert_eq!(result.parts[0].at, Point::new(8, 8));
    assert_eq!(
        reopened
            .sheet
            .document()
            .native_component_class(result.parts[0].id),
        Some(0x20a)
    );
    assert!(!result.modified);
    assert!(!result.can_undo);
    std::fs::remove_file(path).map_err(|error| error.to_string())?;
    Ok(())
}

fn record(tag: u16, version: u16, body: &[u8]) -> Vec<u8> {
    let mut result = tag.to_le_bytes().to_vec();
    result.extend(version.to_le_bytes());
    result.extend(u32::try_from(body.len()).unwrap().to_le_bytes());
    result.extend_from_slice(body);
    result
}

fn embedded(records: &[u8]) -> Vec<u8> {
    let mut result = b"OBSS\x1a\x01\0\0\0\0\0".to_vec();
    result.extend(record(0x200, 0x15, b"\x0a$Circuit$\0"));
    result.extend_from_slice(records);
    result.extend(record(0xff, 0, &[]));
    result
}

fn component(tag: u16, label: &str, nested: Option<&[u8]>) -> Vec<u8> {
    let mut body = vec![0; 13];
    body[..2].copy_from_slice(&32_i16.to_le_bytes());
    body[2..4].copy_from_slice(&40_i16.to_le_bytes());
    body[9] = u8::try_from(label.len()).unwrap();
    for unit in label.encode_utf16().chain(std::iter::once(0)) {
        body.extend(unit.to_le_bytes());
    }
    body.extend(b"\0\0\0\0\0\x34k7\0");
    if let Some(nested) = nested {
        body.extend(b"owned opaque symbol bytes");
        body.extend(u32::try_from(nested.len()).unwrap().to_le_bytes());
        body.extend_from_slice(nested);
        body.extend(b"owned opaque tail");
    }
    record(tag, 0x46, &body)
}

#[test]
fn native_fractional_drag_checks_the_projection_before_committing() -> Result<(), String> {
    let path = test_file("native-fractional-drag.tsc").map_err(|why| why.to_string())?;
    let prefix = owned_native_classes();
    let descriptor =
        19 + usize::try_from(u32::from_le_bytes(prefix[15..19].try_into().unwrap())).unwrap();
    let mut source = prefix[..descriptor].to_vec();
    let mut resistor = component(0x20a, "R1", None);
    resistor[8..12].copy_from_slice(&[33, 0, 41, 0]);
    source.extend(resistor);
    source.extend(record(0xff, 0, &[]));
    std::fs::write(&path, &source).map_err(|why| why.to_string())?;
    let mut editor = Editor::default();
    let opened = editor.open(&path)?;
    let selected = editor.edit(Edit::Select {
        id: Some(opened.parts[0].id.number()),
    })?;
    let before = serde_json::to_value(selected).unwrap();
    assert!(editor.edit(Edit::Move { dx: -5, dy: 0 }).is_err());
    assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), before);
    assert_eq!(std::fs::read(&path).unwrap(), source);
    let moved = editor.edit(Edit::Move { dx: 1, dy: -1 })?;
    assert_eq!(moved.parts[0].at, Point::new(5, 4));
    assert_eq!(editor.edit(Edit::Undo {})?.parts[0].at, Point::new(4, 5));
    editor.edit(Edit::Redo {})?;
    editor.save(&path)?;
    source[descriptor + 8..descriptor + 12].copy_from_slice(&[41, 0, 33, 0]);
    assert_eq!(std::fs::read(&path).unwrap(), source);
    let persisted = Editor::default().open(&path)?;
    assert_eq!(persisted.parts[0].at, Point::new(5, 4));
    assert!(!persisted.modified);
    std::fs::remove_file(path).map_err(|why| why.to_string())?;
    Ok(())
}

#[test]
fn native_root_edits_keep_independent_nested_macro_bodies_and_opaque_bytes() -> Result<(), String> {
    let leaf = embedded(&component(0x20a, "R7", None));
    let branch = embedded(&component(0x23a, "U10", Some(&leaf)));
    let prefix = owned_native_classes();
    let prefix_end =
        19 + usize::try_from(u32::from_le_bytes(prefix[15..19].try_into().unwrap())).unwrap();
    let mut source = prefix[..prefix_end].to_vec();
    source.extend(component(0x23a, "U1", Some(&branch)));
    source.extend(component(0x23a, "U2", Some(&branch)));
    let opaque = record(0x42, 7, b"owned root opaque bytes");
    source.extend_from_slice(&opaque);
    source.extend(record(0xff, 0, &[]));
    let path = test_file("native-nested.tsc").map_err(|error| error.to_string())?;
    std::fs::write(&path, &source).map_err(|error| error.to_string())?;
    let mut editor = Editor::default();
    let opened = editor.open(&path)?;
    let before = opened
        .parts
        .iter()
        .map(|part| {
            serde_json::to_value(editor.sheet.document().macro_body(part.id).unwrap()).unwrap()
        })
        .collect::<Vec<_>>();
    editor.edit(Edit::Select {
        id: Some(opened.parts[0].id.number()),
    })?;
    // Both source macros start at (4, 5). Separate their full symbols before rotation.
    assert!(
        editor
            .edit(Edit::Move { dx: 3, dy: 4 })
            .is_err_and(|e| e.contains("overlap"))
    );
    editor.edit(Edit::Move { dx: 20, dy: 4 })?;
    editor.save(&path)?;
    editor.edit(Edit::Rotate {})?;
    editor.save(&path)?;
    let mut reopened = Editor::default();
    let result = reopened.open(&path)?;
    assert_eq!(result.parts[0].at, Point::new(24, 9));
    assert_eq!(result.parts[1].at, Point::new(4, 5));
    for (index, part) in result.parts.iter().enumerate() {
        let body = reopened.sheet.document().macro_body(part.id).unwrap();
        assert_eq!(serde_json::to_value(body).unwrap(), before[index]);
        let nested = body.macro_body(body.parts()[0].id).unwrap();
        assert_eq!(nested.parts()[0].value, "4k7");
    }
    let saved = std::fs::read(&path).unwrap();
    assert!(saved.windows(opaque.len()).any(|bytes| bytes == opaque));
    assert_eq!(
        saved
            .windows(branch.len())
            .filter(|bytes| *bytes == branch)
            .count(),
        2
    );
    let copy = path.with_extension("copy.tsc");
    reopened.save(&copy)?;
    assert_eq!(std::fs::read(&copy).unwrap(), saved);
    std::fs::remove_file(path).map_err(|error| error.to_string())?;
    std::fs::remove_file(copy).map_err(|error| error.to_string())?;
    Ok(())
}
