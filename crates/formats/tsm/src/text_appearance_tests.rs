use super::{Error, Macro, Tsm, decode};
use serde_json::{Value, json};
use tiara_circuit::schematic_document::{Point, Sheet, TextAppearance, TextBorder};
use tiara_format_ports::Export;
use tiara_text::equation_text::TextFormat;

type Checked<T = ()> = Result<T, Box<dyn std::error::Error>>;

fn encoded(sheet: &Sheet) -> Checked<Value> {
    let mut bytes = Vec::new();
    Tsm.export(
        &Macro {
            circuit: sheet.project_document(),
            ..Macro::default()
        },
        &mut bytes,
    )?;
    Ok(serde_json::from_slice(&bytes)?)
}

#[test]
fn text_appearance_draft_round_trip_and_clear_with_no_extra_undo() -> Checked {
    let mut sheet = Sheet::default();
    let at = Point::new(1, -2);
    let id = sheet.write_text("Old".into(), at);
    let original = encoded(&sheet)?;
    assert_eq!(original["version"], 1);
    let mut style = TextAppearance::native_default();
    style.popup = true;
    style
        .properties
        .as_mut()
        .ok_or("Missing defaults")?
        .font_family = "宋体".into();
    assert_eq!(encoded(&sheet)?, original);
    sheet.replace_styled_text(id, "New".into(), TextFormat::Plain, style.clone())?;
    let saved = encoded(&sheet)?;
    assert_eq!(saved["version"], 41);
    let stored = &saved["circuit"]["notes"][0]["appearance"];
    assert_eq!(stored["popup"], true);
    assert_eq!(stored["border"], "solid");
    assert_eq!(stored["background"], 0x00ff_ffff);
    assert_eq!(stored["properties"]["fontFamily"], "宋体");
    let file = decode(&serde_json::to_vec(&saved)?)?;
    assert_eq!(file.circuit.notes()[0].text_appearance(), style);
    sheet.undo();
    assert_eq!(encoded(&sheet)?, original);
    sheet.redo();
    assert_eq!(encoded(&sheet)?, saved);

    let mut loaded = Sheet::holding(file.circuit);
    style.border = TextBorder::None;
    style.background = None;
    loaded.replace_styled_text(id, "New".into(), TextFormat::Plain, style.clone())?;
    let transparent = encoded(&loaded)?;
    assert_eq!(
        transparent["circuit"]["notes"][0]["appearance"]["background"],
        Value::Null
    );
    let file = decode(&serde_json::to_vec(&transparent)?)?;
    assert_eq!(file.circuit.notes()[0].text_appearance(), style);
    loaded.replace_styled_text(id, "New".into(), TextFormat::Plain, style)?;
    loaded.undo();
    assert!(!loaded.can_undo());
    assert_eq!(encoded(&loaded)?, saved);
    loaded.replace_styled_text(
        id,
        "Old".into(),
        TextFormat::Plain,
        TextAppearance::default(),
    )?;
    assert_eq!(encoded(&loaded)?, original);
    Ok(())
}

#[test]
fn text_appearance_nested_macro_and_paste_keep_version_and_properties() -> Checked {
    let mut body = Sheet::default();
    let style = TextAppearance {
        popup: true,
        ..TextAppearance::default()
    };
    body.write_styled_text(
        r"\f(a,b)".into(),
        Point::new(-1, 2),
        TextFormat::Tina,
        false,
        style.clone(),
    )?;
    body.copy_selection();
    body.paste_selection_checked(Point::new(6, 0))?;
    assert_eq!(body.document().notes().len(), 2);
    let mut sheet = Sheet::default();
    let host = sheet.place("U", Point::new(3, 0));
    sheet.set_macro_body(host, body.document().clone());
    let saved = encoded(&sheet)?;
    assert_eq!(saved["version"], 41);
    let file = decode(&serde_json::to_vec(&saved)?)?;
    let restored = file.circuit.macro_body(host).ok_or("Missing macro body")?;
    assert_eq!(restored.notes(), body.document().notes());
    assert_eq!(restored.notes()[1].text_appearance(), style);
    Ok(())
}

#[test]
fn text_appearance_draft_keeps_dotted_and_solid_with_opaque_black() -> Checked {
    let mut sheet = Sheet::default();
    let id = sheet.write_text("Annotation".into(), Point::default());
    for border in [TextBorder::Dotted, TextBorder::Solid, TextBorder::None] {
        let style = TextAppearance {
            border,
            background: Some(0),
            ..TextAppearance::default()
        };
        sheet.replace_styled_text(id, "Annotation".into(), TextFormat::Plain, style.clone())?;
        let saved = encoded(&sheet)?;
        let restored = decode(&serde_json::to_vec(&saved)?)?;
        assert_eq!(restored.circuit.notes()[0].text_appearance(), style);
        assert_eq!(saved["circuit"]["notes"][0]["appearance"]["background"], 0);
    }
    Ok(())
}

#[test]
fn text_appearance_refuses_bad_versions_and_corrupt_metadata() -> Checked {
    let mut sheet = Sheet::default();
    sheet.write_styled_text(
        "Text".into(),
        Point::default(),
        TextFormat::Plain,
        false,
        TextAppearance::native_default(),
    )?;
    let saved = encoded(&sheet)?;
    for (field, invalid) in [
        ("/version", json!(40)),
        ("/circuit/notes/0/kind", json!("Input")),
        ("/circuit/notes/0/appearance/background", json!(0x0100_0000)),
        ("/circuit/notes/0/appearance/border", json!("unknown")),
        ("/circuit/notes/0/appearance/properties/ratios/0", json!(0)),
        ("/circuit/notes/0/appearance/properties/fontSize", json!(0)),
        (
            "/circuit/notes/0/appearance/properties/fontStyle",
            json!(16),
        ),
    ] {
        let mut bad = saved.clone();
        *bad.pointer_mut(field).ok_or("Invalid fixture path")? = invalid;
        assert_eq!(
            decode(&serde_json::to_vec(&bad)?),
            Err(Error::NotAMacro),
            "{field}"
        );
    }
    Ok(())
}
