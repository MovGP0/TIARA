use super::*;
use std::fs;
use tiara_circuit::component_registry;
use tiara_circuit::device_catalogue::Symbol;
use tiara_circuit::schematic_document::{Pin, Sheet};

const LIBRARY: &str = "* test\n.subckt Buf a b OPTIONAL: VDD=$G_DPWR VSS=$G_DGND params: G=2\nR1 a b 1k\n.ends Buf\n.subckt Diff x y\n.ends Diff\n";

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
        member: None,
        name: "Buffer".into(),
        embed: true,
        library: None,
        device: None,
        pins,
    })
}

#[test]
fn local_archive_invalidates_stale_members_and_checks_the_file_before_save()
-> Result<(), Box<dyn std::error::Error>> {
    use tiara_zip::{File, Package};
    let path = temp("models.zip");
    let out = temp("stale-member.tsm");
    let zip = Package::pack(
        &[
            File {
                path: "analog/buf.lib".into(),
                contents: LIBRARY.as_bytes().to_vec(),
            },
            File {
                path: "bad.lib".into(),
                contents: b"no declaration".to_vec(),
            },
        ],
        b"",
    )?;
    fs::write(&path, zip.encode())?;
    let mut editor = Editor::default();
    let owner = editor.wizard_context(&editor.interactive_owner())?;
    let draft = editor.start_wizard(owner, Loaded::read(&path)?)?;
    assert!(draft.choices.is_empty());
    let selected = editor.select_macro_member(&draft.token, 0)?;
    let spec = Spec {
        token: draft.token,
        choice: 0,
        member: Some(0),
        name: "Buffer".into(),
        embed: true,
        device: None,
        library: None,
        pins: selected.choices[0]
            .terminals
            .iter()
            .enumerate()
            .map(|(terminal, name)| PinBinding {
                name: name.clone(),
                terminal,
            })
            .collect(),
    };
    editor.wizard_preview(&spec)?;
    assert!(editor.select_macro_member(&spec.token, 1).is_err());
    assert!(editor.wizard_preview(&spec).is_err());
    editor.select_macro_member(&spec.token, 0)?;
    editor.wizard_preview(&spec)?;
    fs::write(&path, b"replaced")?;
    assert!(
        editor
            .save_wizard(&spec, &out)
            .is_err_and(|e| e.contains("source changed"))
    );
    assert!(!out.exists());
    fs::remove_file(path)?;
    Ok(())
}

#[test]
fn named_macro_shapes_keep_their_function_source_and_pin_order()
-> Result<(), Box<dyn std::error::Error>> {
    use std::collections::BTreeMap;
    use tiara_circuit::{
        device_catalogue::{Catalogue, read_line},
        schematic_document::block::BlockSymbol,
        symbol_library::SymbolLibrary,
    };

    let path = temp("shape-source.lib");
    let out = temp("shape-mapping.tsm");
    fs::write(&path, LIBRARY)?;
    let mut editor = Editor::default();
    let mut spec = begin(&mut editor, &path)?;
    let drawing = BlockSymbol {
        name: "Buffer".into(),
        pins: vec!["Y".into(), "A".into()],
        counts: [0, 1, 0, 1],
    }
    .drawing()?;
    let mut wrong = drawing.clone();
    wrong.pins.pop();
    let mut shorted = drawing.clone();
    shorted.pins[1].offset = shorted.pins[0].offset;
    editor.symbols = SymbolLibrary::holding(
        "Logic",
        BTreeMap::from([
            ("Buf".into(), drawing.clone()),
            ("Other".into(), wrong),
            ("Short".into(), shorted),
        ]),
    );
    let mut shapes = editor.wizard_shapes(&spec.token, 0)?;
    let catalogue = Catalogue::holding(vec![
        read_line("SUBCKT X A B Logic:Buf [Amplifier]", "Example").ok_or("example")?,
        read_line("SUBCKT Y A B Other:Buf [Switch]", "Example").ok_or("other")?,
    ]);
    crate::ComponentLibrary::holding_catalogue(catalogue).describe_macro_shapes(&mut shapes);
    assert_eq!(shapes.len(), 1);
    let shape = &shapes[0];
    assert_eq!(shape.functions, ["Amplifier"]);
    assert_eq!(shape.pins, ["Y", "A"]);
    spec.device = Some(shape.device.clone());
    spec.library = Some("Other".into());
    for (pin, name) in spec.pins.iter_mut().zip(&shape.pins) {
        pin.name.clone_from(name);
    }
    assert!(editor.wizard_preview(&spec).is_err());
    spec.library.clone_from(&shape.library);
    spec.device = Some("Short".into());
    assert!(editor.save_wizard(&spec, &out).is_err());
    spec.device = Some(shape.device.clone());
    let preview = editor.wizard_preview(&spec)?;
    assert_eq!(preview.part.pins, drawing.pins);
    editor.save_wizard(&spec, &out)?;
    let saved = SavedMacro::read(&out)?;
    let interface = saved.body.macro_interface().ok_or("missing interface")?;
    assert_eq!(interface.pins[0].terminal, 1);
    assert!(
        matches!(interface.symbol(), Symbol::Stored { library, device }
        if library.eq_ignore_ascii_case("Logic") && device == "Buf")
    );
    let placement =
        editor.start_insert_macro(editor.wizard_context(&editor.interactive_owner())?, saved)?;
    assert_eq!(placement.preview.part.pins, preview.part.pins);
    let placed = editor.place_wizard(&placement.token, Point::new(0, 0))?;
    assert_eq!(placed.parts[0].pins, preview.part.pins);
    fs::remove_file(path)?;
    fs::remove_file(out)?;
    Ok(())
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
    assert_eq!(session.source()?.choices.len(), 2);
    let choices = serde_json::to_value(&session.source()?.choices)?;
    assert_eq!(choices[0]["terminals"], serde_json::json!(["a", "b"]));
    assert_eq!(
        choices[0]["optionalTerminals"],
        serde_json::json!([["VDD", "$G_DPWR"], ["VSS", "$G_DGND"]])
    );
    assert_eq!(choices[1]["optionalTerminals"], serde_json::json!([]));
    assert_eq!(session.source()?.choices[0].line, 2);
    assert_eq!(session.source()?.choices[0].end_line, 4);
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

fn native_stage(divider: bool) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    use tiara_circuit::{schematic_document::WireKind, schematic_file::Tsc};
    use tiara_format_ports::ExportMapper;
    use tiara_format_tsc::Record;

    let mut sheet = Sheet::default();
    let r = sheet.place("R", Point::new(4, 5));
    sheet.set_value(r, "1k");
    for (a, b) in [(2, 4), (9, 11)] {
        sheet.draw_wire(Point::new(a, 5), Point::new(b, 5), WireKind::Wire);
    }
    if divider {
        let low = sheet.place("R", Point::new(13, 5));
        sheet.set_value(low, "1k");
        for (a, b) in [(11, 13), (18, 20)] {
            sheet.draw_wire(Point::new(a, 5), Point::new(b, 5), WireKind::Wire);
        }
    }
    let mut native = Tsc.to_record(sheet.document())?;
    let end = native.records.pop().ok_or("end")?;
    let mut terminals = vec![(0x23b, 16, 2, "IN"), (0x23b, 88, 0, "OUT")];
    if divider {
        terminals.push((0x23b, 160, 3, "REF"));
    } else {
        terminals.push((0x204, 32, 0, "BlockPin"));
    }
    for (tag, x, direction, label) in terminals {
        let mut data = vec![x, 0, 40, 0, 0, 0, 0, 0, 3, u8::try_from(label.len())?];
        data.extend(label.as_bytes());
        data.extend([direction, 0, 1, 0, 0, 0, 0xab, 0xcd]);
        native.records.push(Record {
            tag,
            version: 0x42,
            data,
        });
    }
    if !divider {
        native.records.push(Record {
            tag: 0x7111,
            version: 0x55,
            data: b"uninterpreted symbol".to_vec(),
        });
    }
    native.records.push(end);
    Ok(tiara_format_tsc::encode(&native)?)
}

#[test]
fn native_macro_pin_wizard_preserves_source_connections_and_nested_archive()
-> Result<(), Box<dyn std::error::Error>> {
    use tiara_circuit::netlist;
    let bytes = native_stage(false)?;
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("Resistor.TSC");
    let out = dir.path().join("Stage.tsm");
    let parent = dir.path().join("Parent.tsm");
    fs::write(&path, &bytes)?;
    let mut editor = Editor::default();
    let spec = begin(&mut editor, &path)?;
    assert_eq!(spec.pins.len(), 2);
    fs::write(&path, b"changed")?;
    assert!(editor.save_wizard(&spec, &out).is_err());
    assert!(!out.exists());
    fs::write(&path, &bytes)?;
    editor.save_wizard(&spec, &out)?;
    assert_eq!(fs::read(&path)?, bytes);
    fs::remove_file(path)?;
    let saved = SavedMacro::read(&out)?;
    let interface = saved.body.macro_interface().ok_or("mapping")?;
    assert_eq!(interface.terminals, ["OUT", "IN"]);
    assert_eq!(interface.pins, spec.pins);
    let placed = editor.place_wizard(&spec.token, Point::new(1, 1))?;
    editor.save(&parent)?;
    let reopened = macro_file::read(&parent)?;
    let body = reopened
        .circuit
        .macro_body(placed.parts[0].id)
        .ok_or("body")?;
    assert!(body.same_contents(&saved.body));
    assert_eq!(body.native_macro_archive(), Some(bytes.as_slice()));
    let nets = netlist::nets(body);
    for (port, name) in body.macro_ports() {
        assert_eq!(body.native_component_class(port), Some(0x23b));
        let net = nets
            .iter()
            .find(|net| net.parts.contains(&port))
            .ok_or("net")?;
        let contact = if name == "IN" { "1" } else { "2" };
        assert!(net.pins.contains(&(body.parts()[0].id, contact.to_owned())));
    }
    let mut json: serde_json::Value = serde_json::from_slice(&fs::read(parent)?)?;
    assert_eq!(json["version"], 53);
    json["version"] = 52.into();
    assert!(macro_file::decode(&serde_json::to_vec(&json)?).is_err());
    Ok(())
}

fn wire_divider(sheet: &mut Sheet) -> Result<Point, String> {
    use tiara_circuit::schematic_document::WireKind;
    let stock = |kind| {
        tiara_circuit::draft_symbols::definition(kind)
            .unwrap()
            .pins
            .iter()
            .map(|p| Pin::new(&p.name, Point::new(p.x, p.y)))
            .collect()
    };
    sheet.place_pinned_with_value("V", Point::new(0, 3), stock("V"), "10");
    sheet.place_pinned("GND", Point::new(0, 6), stock("GND"));
    let part = sheet.document().parts()[0].clone();
    let mut output = None;
    for (name, at) in part.pin_places() {
        let other = match name {
            "Pin-IN" => Point::new(0, 0),
            "Pin-REF" => Point::new(0, 6),
            "Pin-OUT" => {
                output = Some(at);
                at.moved(0, 2)
            }
            _ => return Err(name.to_owned()),
        };
        sheet.draw_wire(at, other, WireKind::Wire);
    }
    output.ok_or_else(|| "Missing tap".into())
}

#[test]
fn native_divider_reversed_pins_solve_and_export_after_source_removal()
-> Result<(), Box<dyn std::error::Error>> {
    use crate::editor::SpiceExportOptions;
    use tiara_circuit::spice_netlist;
    use tiara_simulation::spice_export::{MacroMode, ProgressReporter};
    struct Silent;
    impl ProgressReporter for Silent {
        fn show(&mut self, _: &str) {}
        fn close(&mut self) {}
    }

    let temp = tempfile::tempdir()?;
    let file = |name: &str| temp.path().join(name);
    fs::write(file("Divider.tsc"), native_stage(true)?)?;
    let mut wizard = Editor::default();
    let spec = begin(&mut wizard, &file("Divider.tsc"))?;
    assert_eq!(
        spec.pins.iter().map(|p| p.terminal).collect::<Vec<_>>(),
        [2, 1, 0]
    );
    wizard.save_wizard(&spec, &file("Divider.tsm"))?;
    fs::remove_file(file("Divider.tsc"))?;
    let mut editor = Editor::default();
    let pending = insert(&mut editor, &file("Divider.tsm"))?;
    let id = editor
        .place_wizard(&pending.token, Point::new(25, 10))?
        .parts[0]
        .id;
    fs::remove_file(file("Divider.tsm"))?;
    let output = wire_divider(&mut editor.sheet)?;
    editor.save(&file("Parent.tsm"))?;
    let mut fresh = Editor::default();
    fresh.open(&file("Parent.tsm"))?;
    let graph = fresh.sheet.document();
    let node = |at| spice_netlist::node_at(graph, at).ok_or("missing node");
    let tap = node(output)?;
    let high = node(Point::new(0, 0))?;
    let deck = spice_netlist::of(graph, "Native divider");
    assert!(deck.wanting.is_empty(), "{:?}", deck.wanting);
    let point = tiara_simulation::dc_solver::operating_point(&deck)?;
    let actual = point.column(&format!("V({tap})")).ok_or("tap")?[0];
    assert!((actual - 10. * 1000. / (1000. + 1000.)).abs() < 1e-10);
    let info = fresh.open_spice_export()?;
    let options = SpiceExportOptions {
        transient: false,
        macro_mode: MacroMode::Content,
        ..Default::default()
    };
    let prepared = fresh.prepare_spice_export(&info.session, options, Path::new(""))?;
    fresh.export_spice(&prepared, Some(&file("Divider.cir")), &mut Silent)?;
    let text = fs::read_to_string(file("Divider.cir"))?;
    let prefix = format!("RXM{}_", id.number());
    for line in [
        format!("{prefix}R1 {high} {tap} 1e3"),
        format!("{prefix}R2 {tap} 0 1e3"),
    ] {
        assert!(deck.lines.contains(&line), "{:?}", deck.lines);
        assert!(text.lines().any(|actual| actual == line), "{text}");
    }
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
    let mut other = Editor::default();
    let pending = insert(&mut other, &out)?;
    other.place_wizard(&pending.token, Point::new(1, 1))?;
    assert!(other.sheet.enter_macro());
    assert_eq!(
        other.sheet.document().macro_ports(),
        editor.sheet.document().macro_ports()
    );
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

fn insert(editor: &mut Editor, path: &Path) -> Result<Placement, String> {
    let owner = editor.wizard_context(&editor.interactive_owner())?;
    editor.start_insert_macro(owner, SavedMacro::read(path)?)
}

fn saved_file(name: &str, embed: bool) -> Result<PathBuf, Box<dyn std::error::Error>> {
    let path = temp(&format!("{name}.lib"));
    let out = temp(&format!("{name}.TSM"));
    fs::write(&path, LIBRARY)?;
    let mut editor = Editor::default();
    let mut spec = begin(&mut editor, &path)?;
    spec.embed = embed;
    editor.save_wizard(&spec, &out)?;
    fs::remove_file(path)?;
    Ok(out)
}

#[test]
fn insert_owns_the_saved_body_and_undo_restores_the_sheet() -> Result<(), Box<dyn std::error::Error>>
{
    let file = saved_file("insert", true)?;
    let saved = macro_file::read(&file)?;
    let sheet = temp("with-insert.tsm");
    let mut editor = Editor::default();
    let pending = insert(&mut editor, &file)?;
    let at = Point::new(2, 4);
    assert!(editor.sheet.document().parts().is_empty());
    let first = editor.place_wizard(&pending.token, at)?;
    assert_eq!(first.parts[0].at, at);
    assert_eq!(first.parts[0].pins, pending.preview.part.pins);
    assert_eq!(first.parts[0].pins[0].name, "Pin-b");
    assert_eq!(first.selected, [first.parts[0].id.number()]);
    assert!(editor.place_wizard(&pending.token, at).is_err());
    let another = insert(&mut editor, &file)?;
    let both = editor.place_wizard(&another.token, Point::new(32, 4))?;
    assert_ne!(both.parts[0].label, both.parts[1].label);
    fs::remove_file(file)?;
    editor.sheet.undo();
    assert_eq!(editor.sheet.document().parts().len(), 1);
    editor.sheet.redo();
    assert_eq!(editor.sheet.document().parts().len(), 2);
    editor.save(&sheet)?;
    let mut fresh = Editor::default();
    let reopened = fresh.open(&sheet)?;
    assert_eq!(reopened.parts.len(), 2);
    for part in reopened.parts {
        assert_eq!(
            fresh.sheet.document().macro_body(part.id),
            Some(&saved.circuit)
        );
    }
    fs::remove_file(sheet)?;
    Ok(())
}

#[test]
fn insertion_checks_token_owner_and_file_without_following_library_links()
-> Result<(), Box<dyn std::error::Error>> {
    let file = saved_file("insert-link", false)?;
    let mut editor = Editor::default();
    let at = Point::new(1, 1);
    let pending = insert(&mut editor, &file)?;
    editor.discard_wizard(&pending.token);
    assert!(editor.place_wizard(&pending.token, at).is_err());
    let context = editor.wizard_context(&editor.interactive_owner())?;
    editor.sheet.place("R", at);
    assert!(
        editor
            .start_insert_macro(context, SavedMacro::read(&file)?)
            .is_err()
    );
    let pending = insert(&mut editor, &file)?;
    editor.sheet.place("C", at);
    assert!(editor.place_wizard(&pending.token, at).is_err());
    let pending = insert(&mut editor, &file)?;
    fs::write(&file, "changed")?;
    assert!(matches!(editor.place_wizard(&pending.token,at), Err(why) if why.contains("changed")));
    assert_eq!(editor.sheet.document().parts().len(), 2);
    editor.native_file = true;
    assert!(editor.wizard_context(&editor.interactive_owner()).is_err());
    fs::remove_file(file)?;
    Ok(())
}

#[test]
fn insert_refuses_bad_files_before_publishing_a_preview() -> Result<(), Box<dyn std::error::Error>>
{
    let file = saved_file("insert-bad", true)?;
    let mut editor = Editor::default();
    let mut data: serde_json::Value = serde_json::from_slice(&fs::read(&file)?)?;
    let interface = &mut data["circuit"]["macro_interface"];
    interface["device"] = "missing-device".into();
    fs::write(&file, serde_json::to_vec(&data)?)?;
    assert!(insert(&mut editor, &file).is_err());
    data["circuit"]["macro_interface"]["device"] = serde_json::Value::Null;
    data["circuit"]["macro_interface"]["terminals"][0] = "wrong".into();
    fs::write(&file, serde_json::to_vec(&data)?)?;
    assert!(matches!(insert(&mut editor, &file), Err(why) if why.contains("SPICE declaration")));
    macro_file::write(&file, &Macro::default())?;
    assert!(matches!(insert(&mut editor, &file), Err(why) if why.contains("New Macro Wizard")));
    fs::write(&file, [0, 1, 2, 3])?;
    assert!(insert(&mut editor, &file).is_err());
    assert!(editor.wizard.is_none());
    assert!(editor.sheet.document().parts().is_empty());
    fs::remove_file(file)?;
    Ok(())
}
