use super::*;
use crate::editor::macro_wizard::SavedMacro;
use tiara_circuit::schematic_document::Point;

fn spec() -> BlockSpec {
    BlockSpec {
        name: "Block 1".into(),
        top: "Vcc".into(),
        right: "Q, ~Q~".into(),
        bottom: "GND".into(),
        left: "A\nB".into(),
    }
}

#[test]
fn edit_preview_place_enter_export_reinsert_and_reopen() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::temp_dir().join(format!("tiara-hierarchy-{}.tsm", std::process::id()));
    let export = path.with_extension("export.tsm");
    let mut editor = Editor::default();
    let draft = editor.begin_block(&editor.interactive_owner())?;
    assert_eq!(draft.name, "Block 1");
    let preview = editor.block_preview(&draft.token, &spec(), false)?;
    assert_eq!(preview.part.pins.len(), 6);
    let at = Point::new(1, 3);
    assert!(editor.place_wizard(&draft.token, at).is_err());
    let ready = editor.block_preview(&draft.token, &spec(), true)?;
    assert_eq!(ready.symbol.primitives, preview.symbol.primitives);
    assert!(editor.sheet.document().is_empty());
    assert!(editor.block_preview(&draft.token, &spec(), true).is_err());
    let placed = editor.place_wizard(&draft.token, at)?;
    assert!(editor.place_wizard(&draft.token, at).is_err());
    assert_eq!(placed.parts[0].at, at);
    assert_eq!(placed.parts[0].label, "U1");
    assert_eq!(placed.selected, [placed.parts[0].id.number()]);
    assert_eq!(placed.symbols[0].primitives, preview.symbol.primitives);
    editor.sheet.undo();
    assert!(editor.sheet.document().is_empty());
    editor.sheet.redo();
    assert_eq!(
        editor.begin_block(&editor.interactive_owner())?.name,
        "Block 2"
    );
    editor.save(&path)?;
    let inner = editor.enter_macro_scope()?;
    assert_eq!(inner.symbols.len(), 6);
    assert!(inner.symbols.iter().all(|symbol| symbol.available));
    editor.sheet.place("R", Point::new(4, 4));
    let prepared = editor.prepare_macro_export()?;
    editor.export_macro(&prepared, Some(&export))?;
    editor.leave_macro_scope()?;
    let context = editor.wizard_context(&editor.interactive_owner())?;
    let inserted = editor.start_insert_macro(context, SavedMacro::read(&export)?)?;
    let both = editor.place_wizard(&inserted.token, Point::new(38, 4))?;
    assert_eq!(both.parts[1].label, "U2");
    editor.save(&path)?;
    let mut fresh = Editor::default();
    let reopened = fresh.open(&path)?;
    for (part, symbol) in reopened.parts.iter().zip(&reopened.symbols) {
        assert_eq!(symbol.primitives, preview.symbol.primitives);
        let body = fresh
            .sheet
            .document()
            .macro_body(part.id)
            .ok_or("missing block")?;
        assert_eq!(body.parts().len(), 7);
        assert_eq!(body.macro_ports().len(), 6);
    }
    std::fs::remove_file(path)?;
    std::fs::remove_file(export)?;
    Ok(())
}

#[test]
fn invalid_cancelled_and_stale_blocks_do_not_publish() -> Result<(), String> {
    let mut editor = Editor::default();
    assert!(editor.begin_block("different").is_err());
    let owner = editor.interactive_owner();
    let draft = editor.begin_block(&owner)?;
    let mut invalid = spec();
    invalid.top = "~invalid".into();
    assert!(editor.block_preview(&draft.token, &invalid, true).is_err());
    editor.discard_wizard(&draft.token);
    assert!(editor.block_preview(&draft.token, &spec(), false).is_err());
    assert!(editor.sheet.document().is_empty());
    let draft = editor.begin_block(&owner)?;
    editor.block_preview(&draft.token, &spec(), true)?;
    editor.sheet.place("C", Point::new(0, 0));
    assert!(editor.place_wizard(&draft.token, Point::new(2, 2)).is_err());
    assert_eq!(editor.sheet.document().parts().len(), 1);
    editor.native_file = true;
    assert!(editor.begin_block(&owner).is_err());
    Ok(())
}

#[test]
fn edit_keeps_instance_and_stages_only_until_apply() -> Result<(), Box<dyn std::error::Error>> {
    let mut editor = Editor::default();
    let draft = editor.begin_block(&editor.interactive_owner())?;
    editor.block_preview(&draft.token, &spec(), true)?;
    let placed = editor.place_wizard(&draft.token, Point::new(1, 2))?;
    let owner = editor.interactive_owner();
    let id = placed.selected[0];
    assert_eq!(placed.symbols[0].symbol_editor, Some("block"));
    assert!(editor.begin_symbol_edit("stale", id).is_err());
    assert!(editor.begin_symbol_edit(&owner, id + 1).is_err());
    let mut edit = editor.begin_symbol_edit(&owner, id)?;
    assert_eq!(edit.spec.left, "A\nB");
    assert_eq!(edit.spec.right, "Q\n~Q~");
    edit.spec.name = "Latch".into();
    edit.spec.bottom = "GND, EN".into();
    let preview = editor.block_preview(&edit.token, &edit.spec, false)?;
    assert_eq!(preview.part.pins.len(), 7);
    assert_eq!(editor.snapshot().parts, placed.parts);
    assert!(editor.block_preview(&edit.token, &edit.spec, true).is_err());
    assert!(editor.place_wizard(&edit.token, Point::new(3, 5)).is_err());
    let changed = editor.commit_symbol_edit(&edit.token, &edit.spec)?;
    assert!(editor.commit_symbol_edit(&edit.token, &edit.spec).is_err());
    assert_eq!(changed.selected, [id]);
    assert_eq!(changed.parts[0].at, placed.parts[0].at);
    assert_eq!(changed.parts[0].label, "U1");
    assert_eq!(changed.parts[0].value, "Latch");
    assert_eq!(changed.symbols[0].primitives, preview.symbol.primitives);
    assert!(!changed.notices.iter().any(|n| n.contains("placeholder")));
    editor.sheet.undo();
    assert_eq!(editor.sheet.document().parts(), placed.parts);
    editor.sheet.redo();
    let path = std::env::temp_dir().join(format!("tiara-edited-{}.tsm", std::process::id()));
    editor.save(&path)?;
    let reopened = Editor::default().open(&path)?;
    assert_eq!(reopened.symbols, changed.symbols);
    std::fs::remove_file(path)?;
    Ok(())
}

#[test]
fn cancelled_stale_and_locked_symbols_are_unchanged() -> Result<(), String> {
    let mut editor = Editor::default();
    let draft = editor.begin_block(&editor.interactive_owner())?;
    editor.block_preview(&draft.token, &spec(), true)?;
    let placed = editor.place_wizard(&draft.token, Point::new(1, 2))?;
    let owner = editor.interactive_owner();
    let id = placed.selected[0];
    let mut edit = editor.begin_symbol_edit(&owner, id)?;
    edit.spec.top = "A".into();
    assert!(editor.commit_symbol_edit(&edit.token, &edit.spec).is_err());
    editor.discard_wizard(&edit.token);
    assert!(editor.commit_symbol_edit(&edit.token, &spec()).is_err());
    let edit = editor.begin_symbol_edit(&owner, id)?;
    editor.sheet.clear_selection();
    assert!(editor.commit_symbol_edit(&edit.token, &spec()).is_err());
    editor.sheet.select(placed.parts[0].id, false);
    assert_eq!(editor.sheet.document().parts(), placed.parts);
    editor.sheet.set_selection_locked(true);
    assert!(editor.begin_symbol_edit(&owner, id).is_err());
    assert!(editor.commit_symbol_edit(&edit.token, &spec()).is_err());
    Ok(())
}
