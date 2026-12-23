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
