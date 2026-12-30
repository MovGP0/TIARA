use super::{EXTENSION, Error, Macro, read, with_extension, write};
use std::path::{Path, PathBuf};
use tiara_circuit::schematic_document::{Point, Sheet, WireKind};

fn a_path(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("tiara-macro-{}-{name}.tsm", std::process::id()))
}

fn a_macro() -> Macro {
    let mut sheet = Sheet::default();
    sheet.place("R", Point::new(2, 2));
    sheet.place("C", Point::new(6, 2));
    sheet.draw_wire(Point::new(2, 2), Point::new(6, 2), WireKind::Wire);

    Macro {
        name: "Divider".to_owned(),
        label: "U".to_owned(),
        parameters: "R=1k".to_owned(),
        circuit: sheet.document().clone(),
    }
}

#[test]
fn what_was_written_is_what_comes_back() {
    let path = a_path("round-trip");
    let written = a_macro();
    write(&path, &written).unwrap();

    let read_back = read(&path).unwrap();
    assert_eq!(read_back.name, "Divider");
    assert_eq!(read_back.label, "U");
    assert_eq!(read_back.parameters, "R=1k");
    assert_eq!(read_back.circuit.parts().len(), 2);
    assert_eq!(read_back.circuit.wires().len(), 1);

    let _ = std::fs::remove_file(&path);
}

#[test]
fn nested_python_text_requires_version_52_and_cannot_be_a_popup()
-> Result<(), Box<dyn std::error::Error>> {
    use tiara_circuit::schematic_document::TextAppearance;
    use tiara_format_ports::Export;
    let mut body = Sheet::default();
    body.write_python_script(
        "print('Ω')".into(),
        Point::new(1, 2),
        false,
        TextAppearance::native_default(),
    )?;
    let mut sheet = Sheet::default();
    let part = sheet.place("U", Point::default());
    sheet.set_macro_body(part, body.document().clone());
    let mut data = Vec::new();
    super::Tsm.export(
        &Macro {
            circuit: sheet.project_document(),
            ..Macro::default()
        },
        &mut data,
    )?;
    let reopened = super::decode(&data)?;
    let nested = reopened
        .circuit
        .macro_body(part)
        .ok_or("missing nested sheet")?;
    assert_eq!(nested.notes(), body.document().notes());
    let mut json: serde_json::Value = serde_json::from_slice(&data)?;
    assert_eq!(json["version"], 52);
    json["version"] = 51.into();
    assert_eq!(
        super::decode(&serde_json::to_vec(&json)?),
        Err(Error::NotAMacro)
    );
    let mut invalid = serde_json::to_value(body.document())?;
    invalid["notes"][0]["appearance"]["popup"] = true.into();
    let doc: tiara_circuit::schematic_document::Document = serde_json::from_value(invalid)?;
    assert!(!doc.valid_text_appearances());
    Ok(())
}

#[test]
fn title_blocks_require_version_nine_including_nested_sheets()
-> Result<(), Box<dyn std::error::Error>> {
    let mut body = Sheet::default();
    let data = tiara_circuit::schematic_document::TitleData {
        anchor: [3, -1],
        template: vec!["VER=1.2".into()],
        fields: vec![(0, "Test".into())],
        alignment: 0,
    };
    body.set_title_block(None, data).ok_or("missing block")?;
    assert_eq!(super::mapper::document_version(body.document()), 9);
    let mut sheet = Sheet::default();
    let part = sheet.place("U", Point::new(0, 0));
    sheet.set_macro_body(part, body.document().clone());
    let path = a_path("title-v9");
    let stored = Macro {
        circuit: sheet.document().clone(),
        ..Macro::default()
    };
    write(&path, &stored)?;
    let json: serde_json::Value = serde_json::from_slice(&std::fs::read(&path)?)?;
    assert_eq!(json["version"], 9);
    let reopened = read(&path)?;
    assert_eq!(
        reopened
            .circuit
            .macro_body(part)
            .ok_or("missing nested sheet")?
            .title_blocks(),
        body.document().title_blocks()
    );
    std::fs::remove_file(path)?;
    Ok(())
}

#[test]
fn formatted_notes_require_version_eight_including_inside_macro_bodies() {
    let mut body = Sheet::default();
    body.write_text(r"\f(n,d)".into(), Point::new(0, 0));
    assert_eq!(super::mapper::document_version(body.document()), 1);
    body.write_equation_text(r"\f(n,d)".into(), Point::new(1, 2))
        .unwrap();
    assert_eq!(super::mapper::document_version(body.document()), 8);
    let mut sheet = Sheet::default();
    let part = sheet.place("U", Point::new(3, 4));
    sheet.set_macro_body(part, body.document().clone());
    assert_eq!(super::mapper::document_version(sheet.document()), 8);
}

#[test]
fn formatted_note_source_and_type_survive_an_actual_macro_file_round_trip() {
    let mut sheet = Sheet::default();
    sheet
        .write_equation_text("Ω = \\f(n,\\f(a,b))".into(), Point::new(3, 4))
        .unwrap();
    let what = Macro {
        circuit: sheet.document().clone(),
        ..Macro::default()
    };
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../.temp/typed-note-macro");
    let path = directory.join(format!("equation-{}.tsm", std::process::id()));
    write(&path, &what).unwrap();
    let json: serde_json::Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(json["version"], 8);
    let loaded = read(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    let _ = std::fs::remove_dir(directory);
    assert!(loaded.circuit.same_contents(&what.circuit));
    assert_eq!(
        loaded.circuit.notes()[0].text_format,
        tiara_text::equation_text::TextFormat::Tina
    );
}

#[test]
fn owned_macro_hierarchy_survives_export_and_reload() {
    let mut sheet = Sheet::default();
    let first = sheet.place("U", Point::new(1, 1));
    let second = sheet.place("U", Point::new(4, 1));
    let body = a_macro().circuit;
    sheet.set_macro_body(first, body.clone());
    sheet.set_macro_body(second, body);
    sheet.select(first, false);
    sheet.enter_macro();
    let resistor = sheet.document().parts()[0].id;
    sheet.set_value(resistor, "12k");
    sheet.leave_macro();
    let what = Macro {
        name: "Pair".to_owned(),
        circuit: sheet.document().clone(),
        ..Macro::default()
    };
    let folder =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../.temp/macro-hierarchy-export");
    let path = folder.join(format!("pair-{}.tsm", std::process::id()));
    write(&path, &what).unwrap();
    let loaded = read(&path).unwrap();
    std::fs::remove_file(path).unwrap();
    let _ = std::fs::remove_dir(folder);
    assert_eq!(
        loaded.circuit.macro_body(first).unwrap().parts()[0].value,
        "12k"
    );
    assert_eq!(
        loaded.circuit.macro_body(second).unwrap().parts()[0].value,
        ""
    );
}

#[test]
fn macro_scope_returned_document_saves_component_pins_values_and_boundary_wires() {
    use tiara_circuit::schematic_document::Pin;
    let mut sheet = Sheet::default();
    let selected = sheet.place_pinned(
        "R",
        Point::new(0, 0),
        vec![
            Pin::new("1", Point::new(0, 0)),
            Pin::new("2", Point::new(8, 0)),
        ],
    );
    sheet.place_pinned(
        "C",
        Point::new(16, 0),
        vec![Pin::new("1", Point::new(0, 0))],
    );
    sheet.draw_wire(Point::new(8, 0), Point::new(16, 0), WireKind::Wire);
    sheet.select(selected, false);
    sheet.enter_macro();
    sheet.set_value(selected, "3k");
    sheet.leave_macro();
    let written = Macro {
        name: "edited scope".to_owned(),
        circuit: sheet.document().clone(),
        ..Macro::default()
    };
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../.temp");
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join(format!("macro-scope-round-trip-{}.tsm", std::process::id()));
    write(&path, &written).unwrap();
    let loaded = read(&path).unwrap();
    assert_eq!(loaded.circuit.parts(), written.circuit.parts());
    assert_eq!(loaded.circuit.wires(), written.circuit.wires());
    std::fs::remove_file(path).unwrap();
}

#[test]
fn a_macro_read_back_has_nothing_to_save_and_nothing_picked_out() {
    let path = a_path("clean");
    let mut what = a_macro();
    // Whatever was going on when it was written is not part of it.
    assert!(what.circuit.is_modified());
    what.circuit = what.circuit.clone();
    write(&path, &what).unwrap();

    let read_back = read(&path).unwrap();
    assert!(!read_back.circuit.is_modified());
    assert!(!read_back.circuit.has_selection());

    let _ = std::fs::remove_file(&path);
}

#[test]
fn a_file_the_port_did_not_write_is_refused_rather_than_misread() {
    let path = a_path("foreign");
    std::fs::write(&path, "bytes from the original's own format").unwrap();
    assert_eq!(read(&path), Err(Error::NotAMacro));

    std::fs::write(&path, r#"{"format":"something else","version":1}"#).unwrap();
    assert_eq!(read(&path), Err(Error::NotAMacro));

    let _ = std::fs::remove_file(&path);
}

#[test]
fn a_macro_from_a_later_version_is_refused_by_name() {
    let path = a_path("later");
    std::fs::write(&path, r#"{"format":"TIARA macro","version":99}"#).unwrap();
    assert_eq!(read(&path), Err(Error::FromALaterVersion(99)));

    let _ = std::fs::remove_file(&path);
}

#[test]
fn a_file_that_is_not_there_says_so_in_the_systems_own_words() {
    let path = a_path("missing");
    let _ = std::fs::remove_file(&path);
    assert!(matches!(read(&path), Err(Error::Io(_))));
}

#[test]
fn a_name_without_an_extension_gets_the_macro_one() {
    assert_eq!(
        with_extension(Path::new("divider")),
        PathBuf::from(format!("divider.{EXTENSION}"))
    );
    assert_eq!(
        with_extension(Path::new("divider.old")),
        PathBuf::from("divider.old")
    );
}

#[test]
fn a_macro_of_nothing_still_writes_and_reads() {
    let path = a_path("empty");
    write(&path, &Macro::default()).unwrap();

    let read_back = read(&path).unwrap();
    assert!(read_back.name.is_empty());
    assert!(read_back.circuit.is_empty());

    let _ = std::fs::remove_file(&path);
}

#[test]
fn native_classes_survive_scoped_and_nested_macro_export_without_source_bytes() {
    use tiara_circuit::schematic_document::Pin;
    let mut child = Sheet::default();
    let inner = child.place_pinned("R", Point::new(2, 3), vec![Pin::new("1", Point::new(0, 0))]);
    let mut json = serde_json::to_value(child.project_document()).unwrap();
    json["native_classes"] = serde_json::json!([[inner, 0x7fff]]);
    let child = Sheet::holding(serde_json::from_value(json).unwrap());
    let mut sheet = Sheet::default();
    let outer = sheet.place_pinned(
        "Renamed",
        Point::new(8, 9),
        vec![Pin::new("1", Point::new(0, 0))],
    );
    let mut json = serde_json::to_value(sheet.project_document()).unwrap();
    json["native_classes"] = serde_json::json!([[outer, 0x20a]]);
    let mut sheet = Sheet::holding(serde_json::from_value(json).unwrap());
    assert!(sheet.set_macro_body(outer, child.project_document()));
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!(
        "../../../.temp/native-class-export-{}.tsm",
        std::process::id()
    ));
    let what = Macro {
        circuit: sheet.project_document(),
        ..Macro::default()
    };
    write(&path, &what).unwrap();
    let loaded = read(&path).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    std::fs::remove_file(path).unwrap();
    assert_eq!(loaded.circuit.native_component_class(outer), Some(0x20a));
    assert_eq!(
        loaded
            .circuit
            .macro_body(outer)
            .unwrap()
            .native_component_class(inner),
        Some(0x7fff)
    );
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&text).unwrap()["version"],
        4
    );
    assert!(!text.contains("native_source") && !text.contains("native_ids"));
    assert!(loaded.circuit.same_contents(&what.circuit));
}

#[test]
fn ports_map_a_minimal_legacy_draft_and_reject_lossy_envelopes() -> Result<(), Error> {
    use crate::{Export, Import, Tsm};
    let model = Tsm.import(br#"{"format":"TIARA macro","version":1,"name":"A","circuit":{}}"#)?;
    assert_eq!(model.name, "A");
    assert_eq!(model.label, "");
    let mut encoded = Vec::new();
    Tsm.export(&model, &mut encoded)?;
    assert_eq!(Tsm.import(&encoded)?, model);
    for input in [
        r#"{"format":"TIARA macro","version":1,"circuit":{},"unknown":1}"#,
        r#"{"format":"TIARA macro","version":1,"circuit":{"parts":[],"parts":[]}}"#,
        r#"{"format":"TIARA macro","version":1}"#,
        r#"{"format":"TIARA macro","version":0,"circuit":{}}"#,
        r#"{"format":"Other","version":1,"circuit":{}}"#,
    ] {
        assert_eq!(Tsm.import(input.as_bytes()), Err(Error::NotAMacro));
    }
    Ok(())
}

#[test]
fn nested_native_tolerance_requires_version_thirteen_and_matching_passive()
-> Result<(), Box<dyn std::error::Error>> {
    use crate::{Export, Import, Tsm};
    let mut inner = Sheet::default();
    let resistor = inner.place("R", Point::new(0, 0));
    let mut data = serde_json::to_value(inner.project_document())?;
    data["native_classes"] = serde_json::json!([[resistor, 0x020a]]);
    data["parts"][0]["tolerancePercent"] = serde_json::json!(0.05);
    let mut sheet = Sheet::default();
    let id = sheet.place("Macro", Point::new(10, 5));
    assert!(sheet.set_macro_body(id, serde_json::from_value(data.clone())?));
    let mut bytes = Vec::new();
    Tsm.export(
        &Macro {
            circuit: sheet.project_document(),
            ..Macro::default()
        },
        &mut bytes,
    )?;
    let reloaded = Tsm.import(&bytes)?;
    let r = &reloaded
        .circuit
        .macro_body(id)
        .ok_or("missing sheet")?
        .parts()[0];
    assert_eq!(r.native_tolerance_percent(), Some(0.05));
    let mut json: serde_json::Value = serde_json::from_slice(&bytes)?;
    assert_eq!(json["version"], 13);
    json["version"] = 12.into();
    assert!(Tsm.import(&serde_json::to_vec(&json)?).is_err());
    json["version"] = 13.into();
    json["circuit"] = data;
    assert!(Tsm.import(&serde_json::to_vec(&json)?).is_ok());
    json["circuit"]["native_classes"] = serde_json::json!([[resistor, 0x020b]]);
    assert!(Tsm.import(&serde_json::to_vec(&json)?).is_err());
    json["circuit"]["native_classes"] = serde_json::json!([[resistor, 0x020a]]);
    for invalid in [0.0, -0.5, 1.0e45] {
        json["circuit"]["parts"][0]["tolerancePercent"] = serde_json::json!(invalid);
        assert!(Tsm.import(&serde_json::to_vec(&json)?).is_err());
    }
    Ok(())
}
