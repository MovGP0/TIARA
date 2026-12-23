use super::*;
use std::fs;
use tiara_circuit::component_registry;
use tiara_circuit::device_catalogue::Symbol;
use tiara_circuit::schematic_document::{Pin, Sheet};

const LIBRARY: &str =
    "* test\n.subckt Buf a b params: G=2\nR1 a b 1k\n.ends Buf\n.subckt Diff x y\n.ends Diff\n";

fn temp(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("tiara-wizard-{}-{name}", std::process::id()))
}
fn begin(editor: &mut Editor, path: &Path) -> Result<Spec, String> {
    let source = Loaded::read(path)?;
    let owner = editor.wizard_context(&editor.interactive_owner())?;
    let draft = editor.start_wizard(owner, source)?;
    assert!(!draft.choices.is_empty());
    let pins = draft.choices[0]
        .terminals
        .iter()
        .enumerate()
        .rev()
        .map(|(terminal, n)| PinBinding {
            name: format!("Pin-{n}"),
            terminal,
        })
        .collect();
    Ok(Spec {
        token: draft.token,
        choice: 0,
        name: "Buffer".into(),
        embed: true,
        device: None,
        pins,
    })
}

#[test]
fn choose_preview_save_place_and_reopen_macro() -> Result<(), Box<dyn std::error::Error>> {
    let path = temp("ready.lib");
    let out = temp("ready.tsm");
    let sheet = temp("sheet.tsm");
    fs::write(&path, LIBRARY)?;
    let mut editor = Editor::default();
    let spec = begin(&mut editor, &path)?;
    let session = editor.wizard_for(&spec.token)?;
    assert_eq!(session.loaded.choices.len(), 2);
    assert_eq!(session.loaded.choices[0].line, 2);
    assert_eq!(session.loaded.choices[0].end_line, 4);
    assert!(editor.wizard_shapes(&spec.token, usize::MAX).is_err());
    let preview = editor.wizard_preview(&spec)?;
    assert_eq!(preview.part.pins[0].name, "Pin-b");
    assert!(editor.place_wizard(&spec.token, Point::new(1, 2)).is_err());
    editor.save_wizard(&spec, &out)?;
    assert!(editor.sheet.document().parts().is_empty());
    let saved = macro_file::read(&out)?;
    assert_eq!(saved.name, "Buffer");
    assert_eq!(saved.parameters, "G=2");
    assert!(
        matches!(&saved.circuit.macro_interface().ok_or("missing interface")?.source,
        Source::Spice {model,embedded:Some(text),..} if model=="Buf" && text.as_ref()==LIBRARY)
    );
    fs::remove_file(path)?;
    let at = Point::new(6, 7);
    let snap = editor.place_wizard(&spec.token, at)?;
    assert_eq!(snap.parts[0].at, at);
    assert!(editor.place_wizard(&spec.token, at).is_err());
    editor.save(&sheet)?;
    let mut fresh = Editor::default();
    let reopened = fresh.open(&sheet)?;
    assert_eq!(reopened.symbols[0].primitives, preview.symbol.primitives);
    assert_eq!(
        fresh.sheet.document().macro_body(snap.parts[0].id),
        Some(&saved.circuit)
    );
    fs::remove_file(sheet)?;
    fs::remove_file(out)?;
    Ok(())
}

#[test]
fn stale_and_cancelled_wizards_cannot_write_or_place() -> Result<(), Box<dyn std::error::Error>> {
    let path = temp("stale.cir");
    let out = temp("stale.tsm");
    fs::write(&path, LIBRARY)?;
    fs::write(&out, "untouched")?;
    let mut editor = Editor::default();
    let mut spec = begin(&mut editor, &path)?;
    let mut elsewhere = Editor::default();
    assert!(elsewhere.wizard_preview(&spec).is_err());
    editor.discard_wizard(&spec.token);
    assert!(editor.save_wizard(&spec, &out).is_err());
    spec = begin(&mut editor, &path)?;
    editor.sheet.place("R", Point::new(0, 0));
    assert!(editor.save_wizard(&spec, &out).is_err());
    spec = begin(&mut editor, &path)?;
    fs::write(&path, LIBRARY.replace("1k", "2k"))?;
    assert!(editor.save_wizard(&spec, &out).is_err());
    assert_eq!(fs::read_to_string(&out)?, "untouched");
    spec = begin(&mut editor, &path)?;
    spec.embed = false;
    editor.save_wizard(&spec, &out)?;
    fs::write(&path, LIBRARY)?;
    assert!(editor.place_wizard(&spec.token, Point::new(1, 1)).is_err());
    assert_eq!(editor.sheet.document().parts().len(), 1);
    fs::remove_file(path)?;
    fs::remove_file(out)?;
    Ok(())
}

#[test]
fn schematic_macro_uses_only_declared_ports_and_protects_source()
-> Result<(), Box<dyn std::error::Error>> {
    let path = temp("source.tsm");
    let out = temp("circuit.tsm");
    let mut sheet = Sheet::default();
    let id = sheet.place_registry(
        component_registry::Identity {
            id: "id_component_macro_pin".into(),
            name: "Macro Pin".into(),
            code: 58,
            handler: "TMacroPin".into(),
            library: "AnaComps.dll".into(),
            symbol: Symbol::Default("58".into()),
            designator: "Pin".into(),
        },
        Point::new(1, 1),
        vec![Pin::new("p", Point::new(0, 0))],
    );
    sheet.place("Terminal", Point::new(5, 2));
    macro_file::write(
        &path,
        &Macro {
            circuit: sheet.project_document(),
            ..Macro::default()
        },
    )?;
    let mut editor = Editor::default();
    let spec = begin(&mut editor, &path)?;
    assert_eq!(spec.pins.len(), 1);
    assert!(editor.save_wizard(&spec, &path).is_err());
    editor.save_wizard(&spec, &out)?;
    let placed = editor.place_wizard(&spec.token, Point::new(0, 0))?;
    let body = editor
        .sheet
        .document()
        .macro_body(placed.parts[0].id)
        .ok_or("missing circuit")?;
    assert_eq!(
        body.macro_interface().ok_or("missing interface")?.source,
        Source::Schematic { ports: vec![id] }
    );
    assert!(editor.sheet.enter_macro());
    assert_eq!(editor.sheet.document().parts().len(), 2);
    fs::remove_file(path)?;
    fs::remove_file(out)?;
    Ok(())
}

#[test]
fn bad_sources_report_declaration_names_and_lines_without_choices()
-> Result<(), Box<dyn std::error::Error>> {
    let path = temp("invalid.lib");
    for (text, detail) in [
        (".subckt Buf a b\n.ends X", "Buf"),
        (".subckt Buf a b\n.ends\n.subckt Buf a b\n.ends", "Buf"),
        (".subckt Buf a A\n.ends", "Buf"),
        (".subckt Buf a b", "Buf"),
    ] {
        fs::write(&path, text)?;
        let Err(why) = Loaded::read(&path) else {
            panic!("expected a source error")
        };
        assert!(why.contains(detail) && why.contains("line"), "{why}");
    }
    fs::write(&path, ".model diode D")?;
    assert!(matches!(Loaded::read(&path),Err(message) if message.contains("No top-level")));
    fs::remove_file(path)?;
    Ok(())
}
