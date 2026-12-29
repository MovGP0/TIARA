use super::*;
use crate::editor::macro_wizard::{
    SavedMacro,
    linked_tests::{path, place},
};
use std::{collections::BTreeMap, fs};
use tiara_circuit::schematic_document::{
    Point, WireKind, block::BlockSymbol, virtual_connections::ConnectionEnd,
};
use tiara_circuit::symbol_library::DEFAULT_LIBRARY;

type Checked = Result<(), Box<dyn std::error::Error>>;

fn spec(draft: &Draft) -> Spec {
    Spec {
        token: draft.token.clone(),
        name: draft.name.clone(),
        label: draft.label.clone(),
        parameters: draft.parameters.clone(),
        embed: false,
        vhdl: draft.vhdl.clone(),
        verilog: draft.verilog.clone(),
        device: None,
        library: None,
    }
}

#[test]
fn macro_properties_export_reuses_the_default_prefix_and_overrides_only_on_new_placements()
-> Checked {
    let mut editor = Editor::default();
    let library = path("definition.lib");
    let id = place(&mut editor, &library)?;
    let owner = editor.interactive_owner();
    let target = editor.spice_target(&owner, id)?;
    editor.apply_spice_refresh(target.read(&library)?)?;
    fs::remove_file(library)?;
    let linked = editor.begin_macro_properties(&owner, id)?;
    assert!(linked.spice.is_none());
    let mut request = spec(&linked);
    request.embed = true;
    request.name = "Divider A".into();
    request.label = "DIV".into();
    request.parameters = "high=5k".into();
    let updated = editor.commit_macro_properties(&request)?;
    assert_eq!(updated.parts[0].label, "U1");
    let prepared = editor.prepare_macro_export()?;
    let output = path("definition-reusable.tsm");
    assert_eq!(editor.export_macro(&prepared, None)?, None);
    editor.sheet.clear_selection();
    assert!(editor.export_macro(&prepared, Some(&output)).is_err());
    editor.sheet.select(updated.parts[0].id, false);
    editor.export_macro(&prepared, Some(&output))?;
    let mut encoded: serde_json::Value = serde_json::from_slice(&fs::read(&output)?)?;
    assert_eq!(encoded["version"], 46);
    encoded["version"] = 45.into();
    assert!(tiara_core::macro_file::decode(&serde_json::to_vec(&encoded)?).is_err());
    let saved = SavedMacro::read(&output)?;
    let placement = editor.start_insert_macro(editor.wizard_context(&owner)?, saved)?;
    let placed = editor.place_wizard(&placement.token, Point::new(60, 60))?;
    fs::remove_file(output)?;
    assert_eq!(placed.parts[1].label, "DIV1");
    assert_eq!(placed.parts[1].value, "Divider A");
    let again = editor.begin_macro_properties(&owner, placed.parts[1].id.number())?;
    assert_eq!(again.parameters, "high=5k");
    assert!(again.defaults.contains("high=3k"));
    assert!(
        again
            .spice
            .as_deref()
            .is_some_and(|text| text.contains("high=3k"))
    );
    assert!(matches!(again.storage, Storage::Embedded));
    Ok(())
}

#[test]
fn macro_properties_refresh_checks_the_effective_parameters_before_replacing_a_snapshot() -> Checked
{
    let mut editor = Editor::default();
    let library = path("definition-refresh.lib");
    let id = place(&mut editor, &library)?;
    let owner = editor.interactive_owner();
    let target = editor.spice_target(&owner, id)?;
    editor.apply_spice_refresh(target.read(&library)?)?;
    let mut request = spec(&editor.begin_macro_properties(&owner, id)?);
    request.parameters = "high=5k".into();
    editor.commit_macro_properties(&request)?;
    let previous = editor.sheet.document().clone();
    let text = fs::read_to_string(&library)?;
    let invalid = text.replace(
        "R1 TOP TAP {high}",
        ".PARAM adjusted={1/(high-5000)}\nR1 TOP TAP {adjusted}",
    );
    fs::write(&library, invalid)?;
    assert!(editor.spice_target(&owner, id)?.read(&library).is_err());
    assert_eq!(editor.sheet.document(), &previous);
    fs::write(&library, text.replace("R3 RET VMID 1k", "R3 RET VMID 2k"))?;
    let target = editor.spice_target(&owner, id)?;
    editor.apply_spice_refresh(target.read(&library)?)?;
    fs::remove_file(library)?;
    assert_eq!(
        editor.begin_macro_properties(&owner, id)?.parameters,
        "high=5k"
    );
    Ok(())
}

#[test]
fn macro_properties_replacement_preserves_wires_and_pin_addresses() -> Checked {
    let mut editor = Editor::default();
    let file = path("shape.lib");
    let id = place(&mut editor, &file)?;
    fs::remove_file(file)?;
    let part = &editor.sheet.document().parts()[0];
    let instance = part.id;
    let start = part.joins()[0];
    let names = part.pins.iter().map(|p| p.name.clone()).collect::<Vec<_>>();
    let drawing = BlockSymbol {
        name: "Gate".into(),
        pins: names,
        counts: [1, 1, 1, 0],
    }
    .drawing()?;
    let mut wrong = drawing.clone();
    wrong.pins.swap(0, 1);
    let mut short = drawing.clone();
    short.pins[0].offset = short.pins[1].offset;
    editor.symbols = SymbolLibrary::holding(
        DEFAULT_LIBRARY,
        BTreeMap::from([
            ("Gate".into(), drawing),
            ("Swapped".into(), wrong),
            ("Short".into(), short),
        ]),
    );
    let wire = editor
        .sheet
        .draw_wire(start, Point::new(60, 10), WireKind::Wire)
        .ok_or("wire")?;
    editor.sheet.add_virtual_label(
        ConnectionEnd {
            id: instance,
            pin: Some(1),
        },
        "OUT",
        Point::new(1, 1),
    )?;
    editor.sheet.add_virtual_label(
        ConnectionEnd {
            id: wire,
            pin: None,
        },
        "U1:Out",
        Point::new(1, 1),
    )?;
    editor.sheet.select(instance, false);
    let before = editor.sheet.document().clone();
    let owner = editor.interactive_owner();
    let draft = editor.begin_macro_properties(&owner, id)?;
    assert!(draft.shapes.iter().any(|s| s.device == "Gate"));
    assert!(!draft.shapes.iter().any(|s| s.device == "Swapped"));
    let mut request = spec(&draft);
    for rejected in ["Swapped", "Short", "Missing"] {
        request.device = Some(rejected.into());
        assert!(editor.preview_macro_properties(&request).is_err());
        assert_eq!(editor.sheet.document(), &before);
    }
    request.device = Some("Gate".into());
    let preview = editor.preview_macro_properties(&request)?;
    let changed = editor.commit_macro_properties(&request)?;
    assert_eq!(changed.parts[0].pins, preview.part.pins);
    let end = changed.parts[0].joins()[0];
    assert_ne!(start, end);
    let after = editor.sheet.document();
    assert_eq!(after.wires()[0].from, end);
    assert_eq!(after.wires()[0].id, wire);
    assert!(after.virtual_connection_errors().is_empty());
    assert_eq!(
        after
            .macro_body(instance)
            .and_then(Document::macro_interface)
            .ok_or("interface")?
            .pins[0]
            .terminal,
        1
    );
    let mut automatic = spec(&editor.begin_macro_properties(&owner, id)?);
    automatic.device = Some(String::new());
    editor.commit_macro_properties(&automatic)?;
    assert!(editor.sheet.document().same_contents(&before));
    editor.sheet.undo();
    assert_eq!(editor.sheet.document().wires()[0].from, end);
    editor.sheet.undo();
    assert_eq!(&before, editor.sheet.document());
    Ok(())
}

#[test]
fn macro_properties_block_lock_selection_and_no_change_preserve_history() -> Checked {
    let mut editor = Editor::default();
    let body = BlockSymbol::body("Stage", ["", "Out", "", "In"])?;
    let original = editor.place_macro_body(body, Point::new(30, 30))?;
    let id = original.parts[0].id;
    let owner = editor.interactive_owner();
    let draft = editor.begin_macro_properties(&owner, id.number())?;
    assert!(matches!(draft.storage, Storage::Block));
    assert!(draft.shapes.is_empty());
    let mut edit = spec(&draft);
    editor.sheet.clear_selection();
    assert!(editor.preview_macro_properties(&edit).is_err());
    editor.sheet.select(id, false);
    edit.label = "Bad.1".into();
    assert!(editor.preview_macro_properties(&edit).is_err());
    editor.commit_macro_properties(&spec(&draft))?;
    editor.sheet.set_selection_locked(true);
    assert!(editor.begin_macro_properties(&owner, id.number()).is_err());
    editor.sheet.undo();
    editor.sheet.undo();
    assert!(editor.sheet.document().parts().is_empty());
    Ok(())
}
