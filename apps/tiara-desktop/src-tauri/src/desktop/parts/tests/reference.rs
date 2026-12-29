use super::super::reference::iec_prefix;
use super::{Asset, Catalogue, Fixture, files, placement};
use tiara_circuit::schematic_document::Point;

#[test]
fn iec_reference_uses_the_selected_style_only_for_new_placements() -> Result<(), String> {
    let f = Fixture::new()?;
    f.write(
        "references.kicad_sym",
        r#"(kicad_symbol_lib(version 20251024)
        (symbol "DVI-D_Dual_Link"(body_styles "Original" "Alternate" "IEC 60617")
          (property "Reference" "J")
          (property "Value" "Video")
          (symbol "DVI-D_Dual_Link_1_0"
            (pin passive line(at -5.08 0 0)(length 2.54)(name "D")(number "1")))))"#,
    )?;
    let items = files::load(&f.0.join("references.kicad_sym"), None)?;
    let item = &items[0];
    let detail = Catalogue::default().detail_item(item);
    assert_eq!(detail.iec_reference, Some("XGA"));
    let mut editor = crate::Editor::default();
    for (x, style, expected) in [
        (10, 3, "XGA1"),
        (20, 2, "J1"),
        (30, 3, "XGA2"),
        (40, 1, "J2"),
    ] {
        let placed = editor.place_model(&placement(item, 1, style)?, Point::new(x, 10))?;
        assert_eq!(placed.parts.last().ok_or("missing part")?.label, expected);
    }
    let path = f.0.join("references.tsm");
    editor.save(&path)?;
    let opened = crate::Editor::default().open(&path)?;
    assert_eq!(
        opened
            .parts
            .iter()
            .map(|p| p.label.as_str())
            .collect::<Vec<_>>(),
        ["XGA1", "J1", "XGA2", "J2"]
    );
    let Asset::Symbol(mut symbol) = detail.asset else {
        return Err("missing symbol".into());
    };
    assert_eq!(symbol.field("Reference"), "J");
    for (name, expected) in [
        ("DE9_Socket_MountingHoles", Some("X")),
        ("Connector D-sub 9 Female NoGND [alt]", Some("X")),
        ("DE15_Pins_HighDensity", Some("XGA")),
        ("RJ45", Some("XGA")),
        ("LEMO_ECG.2B.542.CLN [alt]", Some("XZA")),
        ("SFP", Some("XZA")),
        ("SFP+", Some("XZA")),
        ("AFBR-1624Z", Some("TFD")),
        ("AFBR-2624Z", Some("TFD")),
        ("Unknown", None),
    ] {
        name.clone_into(&mut symbol.name);
        assert_eq!(iec_prefix(&symbol), expected);
    }
    "DE9_Socket".clone_into(&mut symbol.name);
    for (source, expected) in [("J?", Some("X")), ("J3", None), ("CUSTOM", None)] {
        let field = symbol
            .fields
            .iter_mut()
            .find(|f| f.name == "Reference")
            .ok_or("missing reference")?;
        source.clone_into(&mut field.value);
        assert_eq!(iec_prefix(&symbol), expected);
    }
    Ok(())
}

#[test]
fn iec_reference_table_has_unique_symbols_and_valid_codes() -> Result<(), String> {
    let mut names = std::collections::BTreeSet::new();
    for line in include_str!("../iec-connectors.tsv").lines() {
        let (prefix, name) = line.split_once('\t').ok_or("missing column")?;
        assert!(matches!(prefix, "X" | "XGA" | "XZA" | "TFD"));
        assert!(!name.trim().is_empty() && names.insert(name), "{name}");
    }
    Ok(())
}
