use super::*;
use tiara_circuit::schematic_document::Point;
use tiara_parts::drawing::Geometry;

#[test]
fn styled_text_keeps_font_dimensions_markup_and_strokes_on_wired_drafts() -> Result<(), String> {
    let f = Fixture::new()?;
    f.write(
        "Meter.kicad_sym",
        include_str!(concat!(
            env!("TIARA_TEST_FIXTURES"),
            "/KiCadEdit/Meter.kicad_sym"
        )),
    )?;
    let path = f.0.join("Meter.kicad_sym");
    let store = Store::new(f.0.join("db"));
    let id = store.import(&path, None)?;
    let symbol = store.item(id)?;
    let Asset::Symbol(component) = &symbol.asset else {
        return Err("Expected schematic symbol".into());
    };
    let text = component
        .artwork
        .graphics
        .iter()
        .filter_map(|g| match &g.geometry {
            Geometry::Text { label } => Some(label),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(text.len(), 3);
    assert_eq!(text[0].size_nm, [2_000_000, 1_000_000]);
    assert_eq!(text[1].size_nm, [1_000_000, 2_000_000]);
    assert_eq!(text[1].thickness_nm, Some(120_000));
    assert!(text[2].bold && text[2].italic);
    assert_eq!(text[2].value, "~{ENA}_{i}^{2}");
    let mut editor = crate::Editor::default();
    let state = editor.place_model(&placement(&symbol, 1, 1)?, Point::new(40, 40))?;
    let pin = state.parts[0].pin_places()[0].1;
    let wired = editor.edit(crate::Edit::Wire {
        from: pin,
        to: Point::new(pin.x - 4, pin.y),
    })?;
    let saved = f.0.join("Meter.tsm");
    editor.save(&saved)?;
    fs::remove_file(path).map_err(|why| why.to_string())?;
    let reopened = crate::Editor::default().open(&saved)?;
    assert_eq!(reopened.symbols, wired.symbols);
    assert_eq!(reopened.parts, wired.parts);
    assert_eq!(reopened.wires, wired.wires);
    let drawing = serde_json::to_value(&reopened.symbols[0]).map_err(|why| why.to_string())?;
    let graphics = &drawing["primitives"][0]["drawing"]["artwork"]["graphics"];
    assert_eq!(graphics[1]["geometry"]["label"]["thickness_nm"], 120_000);
    assert_eq!(graphics[3]["geometry"]["label"]["value"], "~{ENA}_{i}^{2}");
    Ok(())
}
