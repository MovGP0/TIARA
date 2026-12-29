use super::super::{Editor, Loaded, PinBinding, Point, SavedMacro, Source, Spec};
use std::fs;
use tiara_circuit::ddb_device::Facing;

type Checked = Result<(), Box<dyn std::error::Error>>;

const ADDER: &str = "entity PairSum is
    port (A: in bit; S: out bit; B: in bit; C: out bit);
end entity;
architecture rtl of PairSum is begin
    S <= A xor B after 12 ns;
    C <= A and B;
end rtl;";

#[test]
fn vhdl_interleaved_ports_keep_their_declaration_indices_after_save_and_insert() -> Checked {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("Pair.VhD");
    let target = dir.path().join("Pair.tsm");
    fs::write(&path, format!("\u{feff}{ADDER}"))?;
    let mut editor = Editor::default();
    let owner = editor.interactive_owner();
    let draft = editor.start_wizard(editor.wizard_context(&owner)?, Loaded::read(&path)?)?;
    assert_eq!(draft.text, ADDER);
    assert!(draft.can_embed && draft.package.must_embed && !draft.schematic);
    assert_eq!(draft.choices[0].terminals, ["A", "S", "B", "C"]);
    assert_eq!(draft.vhdl_inputs, Some(vec![true, false, true, false]));
    let mut spec = Spec {
        token: draft.token,
        choice: 0,
        member: None,
        name: "Half".into(),
        embed: false,
        library: None,
        device: None,
        pins: [("Sum", 1), ("Carry", 3), ("InB", 2), ("InA", 0)]
            .map(|(name, terminal)| PinBinding {
                name: name.into(),
                terminal,
            })
            .to_vec(),
    };
    assert!(editor.wizard_preview(&spec).is_err());
    spec.embed = true;
    spec.pins.swap(0, 3);
    assert!(editor.wizard_preview(&spec).is_err());
    spec.pins.swap(0, 3);
    let preview = editor.wizard_preview(&spec)?;
    assert_eq!(
        preview
            .part
            .pins
            .iter()
            .map(|p| p.facing)
            .collect::<Vec<_>>(),
        [Facing::Right, Facing::Right, Facing::Left, Facing::Left]
    );
    assert!(editor.save_wizard(&spec, &path).is_err());
    fs::write(&path, "changed")?;
    assert!(editor.save_wizard(&spec, &target).is_err());
    assert!(!target.exists());
    fs::write(&path, format!("\u{feff}{ADDER}"))?;
    editor.save_wizard(&spec, &target)?;
    fs::remove_file(&path)?;
    let first = editor.place_wizard(&spec.token, Point::default())?;
    assert_eq!(first.parts[0].pins, preview.part.pins);
    let saved = SavedMacro::read(&target)?;
    let interface = saved.body.macro_interface().ok_or("missing interface")?;
    assert_eq!(interface.layout, Some([0, 2, 0, 2]));
    assert_eq!(
        interface.in_terminal_order(&[10, 20, 30, 40])?,
        [&40, &10, &30, &20]
    );
    assert!(
        matches!(&interface.source, Source::Vhdl{entity,source} if entity=="PairSum" && source.as_ref()==ADDER)
    );
    let placement = editor.start_insert_macro(editor.wizard_context(&owner)?, saved)?;
    let second = editor.place_wizard(&placement.token, Point::new(80, 0))?;
    assert_eq!(second.parts[1].pins, preview.part.pins);
    let doc = editor.sheet.document();
    assert_eq!(
        doc.macro_body(second.parts[1].id),
        doc.macro_body(first.parts[0].id)
    );
    Ok(())
}

#[test]
fn vhdl_rejects_bad_files_before_preview_and_invalid_code_in_imported_macros() -> Checked {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("Pair.vhdl");
    fs::write(&path, [0xff, 0xff])?;
    assert!(Loaded::read(&path).is_err());
    fs::write(&path, vec![b' '; 256 * 1024 + 1])?;
    assert!(Loaded::read(&path).is_err_and(|e| e.contains("256 KiB")));
    fs::write(&path, ADDER.replace("A xor B", "Missing"))?;
    assert!(Loaded::read(&path).is_err_and(|e| e.contains("VHDL")));
    fs::write(&path, ADDER)?;
    let mut editor = Editor::default();
    let draft = editor.start_wizard(
        editor.wizard_context(&editor.interactive_owner())?,
        Loaded::read(&path)?,
    )?;
    let spec = Spec {
        token: draft.token,
        choice: 0,
        member: None,
        name: "Unit1".into(),
        embed: true,
        library: None,
        device: None,
        pins: [1, 3, 0, 2]
            .map(|terminal| PinBinding {
                name: draft.choices[0].terminals[terminal].clone(),
                terminal,
            })
            .to_vec(),
    };
    let target = path.with_extension("tsm");
    editor.save_wizard(&spec, &target)?;
    let text = fs::read_to_string(&target)?;
    assert!(text.contains("A xor B"));
    fs::write(&target, text.replace("A xor B", "Missing"))?;
    assert!(SavedMacro::read(&target).is_err());
    Ok(())
}
