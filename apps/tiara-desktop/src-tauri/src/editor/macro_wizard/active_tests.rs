use super::{linked_tests::path, *};
use std::fs;
use tiara_circuit::{
    component_registry,
    device_catalogue::Symbol,
    schematic_document::{Id, Pin, WireKind, block::BlockSymbol},
};

type Checked = Result<(), Box<dyn std::error::Error>>;

fn port(editor: &mut Editor, at: Point, name: &str, count: usize) -> Id {
    let id = editor.sheet.place_registry(
        component_registry::Identity {
            id: "id_component_macro_pin".into(),
            name: "Macro Pin".into(),
            code: 58,
            handler: "TMacroPin".into(),
            library: "AnaComps.dll".into(),
            symbol: Symbol::Default("58".into()),
            designator: "Pin".into(),
        },
        at,
        vec![Pin::new("P", Point::new(0, 0)); count],
    );
    assert!(
        editor
            .sheet
            .set_properties(id, name.to_owned(), String::new())
    );
    id
}

fn spec(draft: Draft) -> Spec {
    Spec {
        token: draft.token,
        choice: 0,
        member: None,
        name: "Stage".into(),
        embed: true,
        library: None,
        device: None,
        pins: draft.choices[0]
            .terminals
            .iter()
            .enumerate()
            .rev()
            .map(|(terminal, name)| PinBinding {
                name: name.clone(),
                terminal,
            })
            .collect(),
    }
}

#[test]
fn current_macro_source_embeds_the_unwritten_sheet_and_maps_ports_once() -> Checked {
    let mut editor = Editor::default();
    let a = Point::new(1, 1);
    let b = Point::new(5, 1);
    let first = port(&mut editor, a, "B", 1);
    editor.sheet.place("Terminal", Point::new(10, 4));
    let second = port(&mut editor, b, "A", 1);
    editor.sheet.draw_wire(a, b, WireKind::Wire).ok_or("wire")?;
    let original = editor.sheet.document().clone();
    let owner = editor.interactive_owner();
    let draft = editor.current_macro_source(&owner)?;
    assert!(draft.current && draft.schematic && draft.can_embed);
    assert!(draft.text.is_empty());
    assert_eq!(draft.choices[0].terminals, ["B", "A"]);
    let mut request = spec(draft);
    request.pins[0].terminal = 0;
    assert!(editor.wizard_preview(&request).is_err());
    request.pins[0].terminal = 1;
    request.choice = 1;
    assert!(editor.wizard_preview(&request).is_err());
    request.choice = 0;
    let preview = editor.wizard_preview(&request)?;
    let out = path("current-unsaved.tsm");
    editor.save_wizard(&request, &out)?;
    assert_eq!(editor.sheet.document(), &original);
    assert!(editor.path.is_none());
    let saved = SavedMacro::read(&out)?;
    fs::remove_file(out)?;
    assert_eq!(saved.body.wires(), original.wires());
    assert_eq!(saved.body.parts(), original.parts());
    let mapping = saved.body.macro_interface().ok_or("missing interface")?;
    assert_eq!(
        mapping.source,
        Source::Schematic {
            ports: vec![first, second]
        }
    );
    assert_eq!(mapping.pins, request.pins);
    let placed = editor.place_wizard(&request.token, Point::new(80, 10))?;
    let instance = placed.parts.last().ok_or("missing instance")?;
    assert_eq!(instance.pins, preview.part.pins);
    assert!(
        editor
            .sheet
            .document()
            .macro_body(instance.id)
            .is_some_and(|body| body.same_contents(&saved.body))
    );
    editor.sheet.undo();
    assert_eq!(editor.sheet.document(), &original);
    Ok(())
}

#[test]
fn current_macro_source_rejects_bad_terminals_and_non_drafts() {
    for (name, count, reason) in [
        ("", 1, "name"),
        ("Out", 0, "one electrical pin"),
        ("Out", 2, "one electrical pin"),
        ("in", 1, "Duplicate"),
    ] {
        let mut editor = Editor::default();
        port(&mut editor, Point::new(0, 0), "IN", 1);
        port(&mut editor, Point::new(1, 0), name, count);
        let owner = editor.interactive_owner();
        assert!(
            editor
                .current_macro_source(&owner)
                .is_err_and(|e| e.contains(reason))
        );
        assert!(editor.wizard.is_none());
    }
    let mut editor = Editor::default();
    editor.sheet.place("Terminal", Point::new(0, 2));
    let owner = editor.interactive_owner();
    assert!(
        editor
            .current_macro_source(&owner)
            .is_err_and(|e| e.contains("no Macro Pin"))
    );
    port(&mut editor, Point::new(0, 0), "IN", 1);
    assert!(editor.current_macro_source("stale").is_err());
    editor.native_file = true;
    assert!(editor.current_macro_source(&owner).is_err());
}

#[test]
fn current_macro_source_uses_the_inner_body_and_retains_its_prefix_through_file_rebuild() -> Checked
{
    let mut editor = Editor::default();
    let body = BlockSymbol::body("Stage", ["", "Out", "", "In"])?
        .with_macro_defaults("AMP".into(), String::new())?;
    editor.place_macro_body(body, Point::new(3, 5))?;
    assert!(editor.sheet.enter_macro());
    editor.sheet.place("C", Point::new(2, 1));
    let before = editor.sheet.document().clone();
    let request = spec(editor.current_macro_source(&editor.interactive_owner())?);
    let file = path("current-inner.tsm");
    assert_eq!(editor.save_wizard(&request, &file)?.part.label, "AMP1");
    assert_eq!(editor.sheet.document(), &before);
    assert!(editor.sheet.leave_macro());
    assert!(
        editor
            .place_wizard(&request.token, Point::new(6, 6))
            .is_err()
    );
    let origin = editor.wizard_context(&editor.interactive_owner())?;
    let draft = editor.start_wizard(origin, Loaded::read(&file)?)?;
    assert!(!draft.current);
    let out = path("current-rebuilt.tsm");
    editor.save_wizard(&spec(draft), &out)?;
    let saved = SavedMacro::read(&out)?;
    assert_eq!(saved.body.macro_label(), "AMP");
    assert_eq!(saved.body.parts(), before.parts());
    fs::remove_file(file)?;
    fs::remove_file(out)?;
    Ok(())
}

#[test]
fn current_macro_source_refuses_stale_edits_and_protects_the_open_file() -> Checked {
    let mut editor = Editor::default();
    port(&mut editor, Point::new(0, 0), "A", 1);
    let file = path("current-owner.tsm");
    editor.save(&file)?;
    let original = fs::read(&file)?;
    editor.sheet.place("C", Point::new(4, 3));
    let owner = editor.interactive_owner();
    let request = spec(editor.current_macro_source(&owner)?);
    assert!(editor.save_wizard(&request, &file).is_err());
    assert_eq!(fs::read(&file)?, original);
    let out = path("current-stale.tsm");
    fs::write(&out, "untouched")?;
    editor.sheet.place("R", Point::new(1, 3));
    assert!(editor.save_wizard(&request, &out).is_err());
    let request = spec(editor.current_macro_source(&owner)?);
    editor.discard_wizard(&request.token);
    assert!(editor.save_wizard(&request, &out).is_err());
    assert_eq!(fs::read_to_string(&out)?, "untouched");
    fs::remove_file(file)?;
    fs::remove_file(out)?;
    Ok(())
}
