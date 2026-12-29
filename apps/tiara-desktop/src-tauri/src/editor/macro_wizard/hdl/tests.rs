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
    roundtrip("VhD", ADDER, ["A", "S", "B", "C"])
}

#[test]
fn verilog_case_sensitive_ports_survive_reordering_and_insertion() -> Checked {
    let source = "module PairSum(input A, output S, input a, output C);
        assign S = A ^ a;
        assign C = A & a;
        endmodule";
    roundtrip("V", source, ["A", "S", "a", "C"])
}

#[test]
fn system_verilog_combinational_module_keeps_exact_code_and_terminals() -> Checked {
    let source = include_str!("../../../../../examples/system-verilog/PairSum.sv");
    roundtrip("SV", source, ["A", "S", "B", "C"])?;
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("Clocked.sv");
    fs::write(
        &path,
        include_str!("../../../../../examples/system-verilog/Counter.sv"),
    )?;
    assert!(Loaded::read(&path).is_err_and(|why| why.contains("SystemVerilog Test Bench")));
    Ok(())
}

fn roundtrip(extension: &str, code: &str, ports: [&str; 4]) -> Checked {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("Pair").with_extension(extension);
    let target = dir.path().join("Pair.tsm");
    fs::write(&path, format!("\u{feff}{code}"))?;
    let mut editor = Editor::default();
    let owner = editor.interactive_owner();
    let draft = editor.start_wizard(editor.wizard_context(&owner)?, Loaded::read(&path)?)?;
    assert_eq!(draft.text, code);
    assert!(draft.can_embed && draft.package.must_embed && !draft.schematic);
    assert_eq!(draft.choices[0].terminals, ports);
    let inputs = Some(vec![true, false, true, false]);
    if matches!(extension, "V" | "SV") {
        assert_eq!(draft.verilog_inputs, inputs);
        assert!(draft.vhdl_inputs.is_none());
    } else {
        assert_eq!(draft.vhdl_inputs, inputs);
        assert!(draft.verilog_inputs.is_none());
    }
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
    fs::write(&path, format!("\u{feff}{code}"))?;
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
    match &interface.source {
        Source::Vhdl { entity, source } if extension == "VhD" => {
            assert_eq!((entity.as_str(), source.as_ref()), ("PairSum", code));
        }
        Source::Verilog { module, source } if matches!(extension, "V" | "SV") => {
            assert_eq!((module.as_str(), source.as_ref()), ("PairSum", code));
        }
        _ => return Err("unexpected HDL source".into()),
    }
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

#[test]
fn verilog_rejects_unresolved_nets_and_mismatched_language_extensions() -> Checked {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("Cell.v");
    for bad in [
        ADDER,
        "module Cell(input D, output Q); assign Q = missing; endmodule",
    ] {
        fs::write(&path, bad)?;
        assert!(Loaded::read(&path).is_err());
    }
    Ok(())
}
