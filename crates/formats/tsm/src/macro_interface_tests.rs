use crate::{self as macro_file, Macro};
use tiara_circuit::macro_interface::{Interface, PinBinding, Source};
use tiara_circuit::schematic_document::Document;

fn definition() -> Interface {
    Interface {
        name: "Buffer".into(),
        source: Source::Spice {
            link: None,
            library: "original.lib".into(),
            model: "Buf".into(),
            defaults: "gain=2".into(),
            embedded: Some(".SUBCKT Buf a b params: gain=2\nR1 a b 1k\n.ENDS".into()),
        },
        terminals: vec!["a".into(), "b".into()],
        pins: vec![
            PinBinding {
                name: "Output".into(),
                terminal: 1,
            },
            PinBinding {
                name: "Input".into(),
                terminal: 0,
            },
        ],
        library: None,
        device: None,
        layout: None,
    }
}

#[test]
fn vector_macro_preserves_declared_order_and_rejects_rebinding()
-> Result<(), Box<dyn std::error::Error>> {
    use crate::{Export, Import, Tsm};
    use tiara_circuit::schematic_document::{Point, Sheet, macro_properties::Edit};

    let vhdl = "entity Buf is port(d:in bit_vector(2 downto 1); q:out bit_vector(0 to 1)); end; architecture logic of Buf is begin q <= d; end;";
    let verilog = "module Buf(input [2:1] d,output [0:1] q); assign q=d; endmodule";
    for (source, terminals, version, reversed) in [
        (
            Source::Vhdl {
                entity: "Buf".into(),
                source: vhdl.into(),
            },
            ["d(2)", "d(1)", "q(0)", "q(1)"],
            50,
            vhdl.replace("2 downto 1", "1 to 2"),
        ),
        (
            Source::Verilog {
                module: "Buf".into(),
                source: verilog.into(),
            },
            ["d[2]", "d[1]", "q[0]", "q[1]"],
            51,
            verilog.replace("2:1", "1:2"),
        ),
    ] {
        let interface = Interface {
            source,
            layout: Some([0, 2, 0, 2]),
            terminals: terminals.map(str::to_owned).into(),
            pins: [3, 2, 1, 0]
                .into_iter()
                .map(|terminal| PinBinding {
                    name: format!("P{terminal}"),
                    terminal,
                })
                .collect(),
            ..definition()
        };
        let tiara_circuit::device_catalogue::Symbol::Block(block) = interface.symbol() else {
            return Err("Missing block".into());
        };
        let mut sheet = Sheet::default();
        let body = Document::default().with_macro_interface(interface.clone())?;
        let id = sheet.place_macro(body, block.drawing()?.pins, Point::default())?;
        let mut bytes = Vec::new();
        Tsm.export(
            &Macro {
                circuit: sheet.project_document(),
                ..Macro::default()
            },
            &mut bytes,
        )?;
        let loaded = Tsm.import(&bytes)?;
        assert_eq!(
            loaded
                .circuit
                .macro_body(id)
                .and_then(Document::macro_interface),
            Some(&interface)
        );
        let mut json: serde_json::Value = serde_json::from_slice(&bytes)?;
        assert_eq!(json["version"], version);
        json["circuit"]["macro_bodies"][0][1]["macro_interface"]["terminals"]
            .as_array_mut()
            .ok_or("Missing terminals")?
            .swap(0, 1);
        assert!(Tsm.import(&serde_json::to_vec(&json)?).is_err());
        let mut sheet = Sheet::imported(loaded.circuit);
        let previous = sheet.project_document();
        let edit = Edit {
            name: "Buffer".into(),
            label: "U".into(),
            parameters: String::new(),
            shape: None,
            embed: false,
        };
        assert!(
            sheet
                .edit_macro_properties_with_hdl(id, edit, Some(reversed.into()))
                .is_err()
        );
        assert_eq!(sheet.project_document(), previous);
    }
    Ok(())
}

#[test]
fn verilog_uses_version_51_and_preserves_case_sensitive_connections()
-> Result<(), Box<dyn std::error::Error>> {
    use crate::{Export, Import, Tsm};
    use tiara_circuit::schematic_document::{Point, Sheet, macro_properties::Edit};
    let mut interface = definition();
    let source = "module Buf(input a, output A); assign A = a; endmodule";
    interface.terminals[1] = "A".into();
    interface.source = Source::Verilog {
        module: "Buf".into(),
        source: source.into(),
    };
    interface.layout = Some([0, 1, 0, 1]);
    let tiara_circuit::device_catalogue::Symbol::Block(block) = interface.symbol() else {
        return Err("Missing block".into());
    };
    let mut sheet = Sheet::default();
    let body = Document::default().with_macro_interface(interface.clone())?;
    let id = sheet.place_macro(body, block.drawing()?.pins, Point::default())?;
    sheet.select(id, false);
    assert!(!sheet.enter_macro());
    let mut bytes = Vec::new();
    Tsm.export(
        &Macro {
            circuit: sheet.project_document(),
            ..Macro::default()
        },
        &mut bytes,
    )?;
    let saved = Tsm.import(&bytes)?;
    assert_eq!(
        saved
            .circuit
            .macro_body(id)
            .and_then(Document::macro_interface),
        Some(&interface)
    );
    let mut json: serde_json::Value = serde_json::from_slice(&bytes)?;
    assert_eq!(json["version"], 51);
    json["version"] = 50.into();
    assert!(Tsm.import(&serde_json::to_vec(&json)?).is_err());
    let edit = || Edit {
        name: "Buffer".into(),
        label: "U".into(),
        parameters: String::new(),
        shape: None,
        embed: false,
    };
    let previous = sheet.project_document();
    for bad in [
        source.replace("Buf", "buf"),
        source.replace("input a", "output a"),
        source.replace("output A", "output y"),
        source.replace("input a, output A", "output A, input a"),
        format!("\x60include \"other.v\"\n{source}"),
        format!("{source}\n{source}"),
    ] {
        assert!(
            sheet
                .edit_macro_properties_with_hdl(id, edit(), Some(bad.into()))
                .is_err()
        );
        assert_eq!(sheet.project_document(), previous);
    }
    let changed = source.replace("= a", "= ~a");
    sheet.edit_macro_properties_with_hdl(id, edit(), Some(changed.clone().into()))?;
    let edited = sheet
        .document()
        .macro_body(id)
        .and_then(Document::macro_interface)
        .ok_or("missing interface")?;
    assert_eq!(edited.pins, interface.pins);
    assert!(matches!(&edited.source, Source::Verilog { source, .. } if source.as_ref() == changed));
    sheet.undo();
    assert_eq!(sheet.project_document(), previous);
    Ok(())
}

#[test]
fn vhdl_requires_version_50_and_checks_the_embedded_port_declaration()
-> Result<(), Box<dyn std::error::Error>> {
    use crate::{Export, Import, Tsm};
    use tiara_circuit::schematic_document::{Point, Sheet, WireKind, macro_properties::Edit};
    let mut interface = definition();
    let source = "entity Buf is port(a:in bit; b:out bit); end; architecture logic of Buf is begin b <= a; end;";
    interface.source = Source::Vhdl {
        entity: "Buf".into(),
        source: source.into(),
    };
    interface.layout = Some([0, 1, 0, 1]);
    let tiara_circuit::device_catalogue::Symbol::Block(block) = interface.symbol() else {
        return Err("Missing block".into());
    };
    let pins = block.drawing()?.pins;
    let output = pins[0].offset;
    let mut sheet = Sheet::default();
    let body = Document::default().with_macro_interface(interface.clone())?;
    let id = sheet.place_macro(body, pins, Point::default())?;
    sheet.draw_wire(output, Point::new(output.x + 30, output.y), WireKind::Wire);
    sheet.select(id, false);
    assert!(!sheet.enter_macro());
    let mut bytes = Vec::new();
    Tsm.export(
        &Macro {
            circuit: sheet.project_document(),
            ..Macro::default()
        },
        &mut bytes,
    )?;
    let loaded = Tsm.import(&bytes)?;
    assert_eq!(
        loaded
            .circuit
            .macro_body(id)
            .and_then(Document::macro_interface),
        Some(&interface)
    );
    let mut json: serde_json::Value = serde_json::from_slice(&bytes)?;
    assert_eq!(json["version"], 50);
    json["version"] = 49.into();
    assert!(Tsm.import(&serde_json::to_vec(&json)?).is_err());
    json["version"] = 50.into();
    json["circuit"]["macro_bodies"][0][1]["macro_interface"]["terminals"] =
        serde_json::json!(["b", "a"]);
    assert!(Tsm.import(&serde_json::to_vec(&json)?).is_err());
    let edit = || Edit {
        name: "WideBufferName".into(),
        label: "U".into(),
        parameters: String::new(),
        shape: None,
        embed: false,
    };
    let previous = sheet.project_document();
    assert!(
        sheet
            .edit_macro_properties_with_hdl(
                id,
                edit(),
                Some(source.replace("a:in", "a:out").into())
            )
            .is_err()
    );
    assert_eq!(sheet.project_document(), previous);
    sheet.edit_macro_properties_with_hdl(
        id,
        edit(),
        Some(source.replace("<= a", "<= not a").into()),
    )?;
    let moved = sheet.document().parts()[0].pins[0].offset;
    assert_ne!(moved, output);
    assert_eq!(sheet.document().wires()[0].from, moved);
    sheet.undo();
    assert_eq!(sheet.project_document(), previous);
    Ok(())
}

#[test]
fn named_macro_symbols_preserve_the_library_and_require_version_47()
-> Result<(), Box<dyn std::error::Error>> {
    use crate::{Export, Import, Tsm};
    use std::collections::BTreeMap;
    use tiara_circuit::{
        device_catalogue::Symbol,
        schematic_document::{Point, Sheet},
        symbol_library::SymbolLibrary,
    };
    let mut interface = definition();
    let drawing = SymbolLibrary::at(None)
        .drawing_of(&interface.symbol())
        .ok_or("missing drawing")?;
    let mut symbols =
        SymbolLibrary::holding("Acme", BTreeMap::from([("42".into(), drawing.clone())]));
    interface.device = Some("42".into());
    assert_eq!(interface.symbol(), Symbol::Default("42".into()));
    assert!(symbols.drawing_of(&interface.symbol()).is_none());
    let mut bytes = Vec::new();
    Tsm.export(
        &Macro {
            circuit: Document::default().with_macro_interface(interface.clone())?,
            ..Macro::default()
        },
        &mut bytes,
    )?;
    let old: serde_json::Value = serde_json::from_slice(&bytes)?;
    assert_eq!(old["version"], 10);
    assert!(old["circuit"]["macro_interface"].get("library").is_none());
    interface.library = Some("ACME".into());
    let body = Document::default().with_macro_interface(interface.clone())?;
    let mut sheet = Sheet::default();
    let id = sheet.place_macro(body, drawing.pins.clone(), Point::new(1, 2))?;
    bytes.clear();
    Tsm.export(
        &Macro {
            circuit: sheet.project_document(),
            ..Macro::default()
        },
        &mut bytes,
    )?;
    let reopened = Tsm.import(&bytes)?;
    let restored = reopened
        .circuit
        .macro_body(id)
        .and_then(Document::macro_interface)
        .ok_or("missing restored interface")?;
    assert_eq!(restored, &interface);
    assert_eq!(symbols.drawing_of(&restored.symbol()), Some(drawing));
    assert!(reopened.circuit.editable_symbol(id).is_err());
    let mut record: serde_json::Value = serde_json::from_slice(&bytes)?;
    assert_eq!(record["version"], 47);
    record["version"] = 46.into();
    assert!(Tsm.import(&serde_json::to_vec(&record)?).is_err());
    Ok(())
}

#[test]
fn standalone_macro_keeps_source_and_mapping_and_rejects_tampering()
-> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::temp_dir().join(format!("tiara-mapping-{}.tsm", std::process::id()));
    let what = Macro {
        name: "Buffer".into(),
        circuit: Document::default().with_macro_interface(definition())?,
        ..Macro::default()
    };
    macro_file::write(&path, &what)?;
    assert_eq!(macro_file::read(&path)?, what);
    let mut data: serde_json::Value = serde_json::from_slice(&std::fs::read(&path)?)?;
    assert_eq!(data["version"], 10);
    data["version"] = 9.into();
    std::fs::write(&path, serde_json::to_vec(&data)?)?;
    assert!(macro_file::read(&path).is_err());
    data["version"] = 10.into();
    data["circuit"]["macro_interface"]["pins"][0]["terminal"] = 0.into();
    std::fs::write(&path, serde_json::to_vec(&data)?)?;
    assert!(macro_file::read(&path).is_err());
    std::fs::remove_file(path)?;
    Ok(())
}

#[test]
fn macro_placement_copy_history_and_nested_version() -> Result<(), Box<dyn std::error::Error>> {
    use tiara_circuit::schematic_document::{Point, Sheet};
    let mut sheet = Sheet::default();
    let body = Document::default().with_macro_interface(definition())?;
    let at = Point::new(1, 2);
    assert!(sheet.place_macro(body.clone(), vec![], at).is_err());
    let pins = tiara_circuit::symbol_library::SymbolLibrary::at(None)
        .drawing_of(&definition().symbol())
        .ok_or("missing drawing")?
        .pins;
    let id = sheet.place_macro(body.clone(), pins, at)?;
    assert!(!sheet.enter_macro());
    assert_eq!(sheet.document().macro_body(id), Some(&body));
    sheet.undo();
    assert!(sheet.document().parts().is_empty());
    assert!(sheet.document().macro_body(id).is_none());
    sheet.redo();
    assert_eq!(sheet.document().macro_body(id), Some(&body));
    sheet.copy_selection();
    sheet.paste(Point::new(50, 0));
    let copy = &sheet.document().parts()[1];
    assert_ne!(copy.id, id);
    assert_eq!(copy.label, "U2");
    assert_eq!(sheet.document().macro_body(copy.id), Some(&body));
    let path = std::env::temp_dir().join(format!("tiara-nested-macro-{}.tsm", std::process::id()));
    let what = Macro {
        circuit: sheet.project_document(),
        ..Macro::default()
    };
    macro_file::write(&path, &what)?;
    let mut data: serde_json::Value = serde_json::from_slice(&std::fs::read(&path)?)?;
    assert_eq!(data["version"], 10);
    let reopened = macro_file::read(&path)?;
    assert_eq!(reopened.circuit.macro_body(copy.id), Some(&body));
    data["circuit"]["parts"][1]["pins"][0]["name"] = "renamed".into();
    std::fs::write(&path, serde_json::to_vec(&data)?)?;
    assert!(macro_file::read(&path).is_err());
    std::fs::remove_file(path)?;
    Ok(())
}

#[test]
fn nested_block_layout_requires_version_eleven_and_matching_pin_geometry()
-> Result<(), Box<dyn std::error::Error>> {
    use crate::{Export, Import, Tsm};
    use tiara_circuit::schematic_document::{Point, Sheet, block::BlockSymbol};
    let body = BlockSymbol::body("Latch", ["Vcc", "Q, ~Q~", "GND", "S\nR"])?;
    let mut library = tiara_circuit::symbol_library::SymbolLibrary::at(None);
    let drawing = library
        .drawing_of(&body.macro_interface().ok_or("missing interface")?.symbol())
        .ok_or("missing drawing")?;
    let mut sheet = Sheet::default();
    let id = sheet.place_macro(body.clone(), drawing.pins, Point::new(1, 2))?;
    let mut bytes = Vec::new();
    Tsm.export(
        &Macro {
            circuit: sheet.project_document(),
            ..Macro::default()
        },
        &mut bytes,
    )?;
    let reopened = Tsm.import(&bytes)?;
    assert_eq!(reopened.circuit.macro_body(id), Some(&body));
    let mut json: serde_json::Value = serde_json::from_slice(&bytes)?;
    assert_eq!(json["version"], 48);
    let revision = body.block_modified_ms().ok_or("missing block revision")?;
    assert_eq!(
        json["circuit"]["macro_bodies"][0][1]["block_modified_ms"],
        revision
    );
    json["version"] = 11.into();
    assert!(Tsm.import(&serde_json::to_vec(&json)?).is_err());
    // Older blocks have no edit time. Preserve their original reader floor.
    json["circuit"]["macro_bodies"][0][1]
        .as_object_mut()
        .ok_or("missing block")?
        .remove("block_modified_ms");
    let old = Tsm.import(&serde_json::to_vec(&json)?)?;
    assert_eq!(
        old.circuit
            .macro_body(id)
            .ok_or("missing legacy block")?
            .block_modified_ms(),
        None
    );
    bytes.clear();
    Tsm.export(&old, &mut bytes)?;
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&bytes)?["version"],
        11
    );
    json["version"] = 10.into();
    assert!(Tsm.import(&serde_json::to_vec(&json)?).is_err());
    json["version"] = 11.into();
    json["circuit"]["parts"][0]["pins"][0]["offset"]["x"] = 999.into();
    assert!(Tsm.import(&serde_json::to_vec(&json)?).is_err());
    let mut bytes = Vec::new();
    Tsm.export(
        &Macro {
            circuit: body,
            ..Macro::default()
        },
        &mut bytes,
    )?;
    let mut json: serde_json::Value = serde_json::from_slice(&bytes)?;
    json["circuit"]["macro_interface"]["source"]["Block"]["counts"][0] = 512.into();
    assert!(Tsm.import(&serde_json::to_vec(&json)?).is_err());
    Ok(())
}

#[test]
fn edited_automatic_symbols_retain_spice_mapping_and_require_version_twelve()
-> Result<(), Box<dyn std::error::Error>> {
    use crate::{Export, Import, Tsm};
    use tiara_circuit::{
        schematic_document::{Point, Sheet, block::BlockSymbol},
        symbol_library::SymbolLibrary,
    };
    let mut sheet = Sheet::default();
    let interface = definition();
    let drawing = SymbolLibrary::at(None)
        .drawing_of(&interface.symbol())
        .ok_or("no drawing")?;
    let id = sheet.place_macro(
        Document::default().with_macro_interface(interface.clone())?,
        drawing.pins,
        Point::new(0, 0),
    )?;
    let layout = sheet.document().editable_symbol(id)?;
    assert_eq!(layout.pins, ["Input", "Output"]);
    sheet.edit_symbol(id, &layout)?;
    assert!(
        sheet
            .edit_symbol(id, &BlockSymbol::parse("Buf", ["Input", "", "", ""])?)
            .is_err()
    );
    let changed = BlockSymbol::parse("BUF", ["Input", "", "Output", ""])?;
    sheet.edit_symbol(id, &changed)?;
    let mut bytes = Vec::new();
    Tsm.export(
        &Macro {
            circuit: sheet.project_document(),
            ..Macro::default()
        },
        &mut bytes,
    )?;
    let restored = Tsm.import(&bytes)?;
    assert_eq!(restored.circuit.editable_symbol(id)?, changed);
    let mapped = restored
        .circuit
        .macro_body(id)
        .and_then(Document::macro_interface)
        .ok_or("body")?;
    assert_eq!(mapped.source, interface.source);
    assert_eq!(mapped.in_terminal_order(&[3, 9])?, [&3, &9]);
    let mut data: serde_json::Value = serde_json::from_slice(&bytes)?;
    assert_eq!(data["version"], 12);
    data["version"] = 11.into();
    assert!(Tsm.import(&serde_json::to_vec(&data)?).is_err());
    Ok(())
}

#[test]
fn linked_signatures_need_version_32_and_preserve_known_empty_bindings()
-> Result<(), Box<dyn std::error::Error>> {
    use crate::{Export, Import, Tsm};
    use tiara_circuit::macro_interface::SpiceLink;
    let mut interface = definition();
    let Source::Spice { link, embedded, .. } = &mut interface.source else {
        unreachable!()
    };
    *embedded = None;
    *link = Some(SpiceLink {
        optional_terminals: vec![],
        snapshot: None,
    });
    let linked = Macro {
        circuit: Document::default().with_macro_interface(interface)?,
        ..Macro::default()
    };
    let mut bytes = Vec::new();
    Tsm.export(&linked, &mut bytes)?;
    assert_eq!(Tsm.import(&bytes)?, linked);
    let mut record: serde_json::Value = serde_json::from_slice(&bytes)?;
    assert_eq!(record["version"], 32);
    record["version"] = 31.into();
    assert!(Tsm.import(&serde_json::to_vec(&record)?).is_err());
    record["version"] = 10.into();
    record["circuit"]["macro_interface"]["source"]["Spice"]
        .as_object_mut()
        .ok_or("missing source")?
        .remove("link");
    let old = Tsm.import(&serde_json::to_vec(&record)?)?;
    assert!(matches!(
        old.circuit
            .macro_interface()
            .ok_or("missing interface")?
            .source,
        Source::Spice {
            link: None,
            embedded: None,
            ..
        }
    ));
    Ok(())
}
