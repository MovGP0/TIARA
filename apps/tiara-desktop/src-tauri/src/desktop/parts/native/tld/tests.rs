use super::visit;
use tiara_format_kicad_symbol::Symbols;
use tiara_format_ports::Import;
use tiara_parts::Component;

fn drawing() -> Result<Component, String> {
    let source = br#"(kicad_symbol_lib(version 20241209)(symbol "Pair"
        (property "Value" "DDB default")(property "Reference" "U")
        (symbol "Pair_1_1" (pin input line (at -5 0 0) (length 2) (name "In") (number "1"))
            (pin output line (at 5 0 180) (length 2) (name "Out") (number "2")))))"#;
    Symbols
        .import(source)
        .map_err(|why| why.to_string())?
        .pop()
        .ok_or_else(|| "Missing drawing".into())
}

#[test]
fn catalogue_uses_physical_geometry_and_maps_named_terminals_in_model_order() -> Result<(), String>
{
    let source = b"M\xfcller\r\n; comment\r\nSUBCKT X OUT IN Parts.DdB:Pair [Amplifier|Audio] alt ; compact\r\n";
    let symbol = drawing()?;
    let mut parts = Vec::new();
    visit(
        source,
        &mut |library, device| {
            assert_eq!((library, device), ("Parts", "Pair"));
            Ok(Some(symbol.clone()))
        },
        &mut |part| {
            parts.push(part);
            Ok(())
        },
    )?;
    assert_eq!(parts.len(), 1);
    let part = &parts[0];
    assert_eq!(part.pins, symbol.pins);
    assert_eq!(part.artwork, symbol.artwork);
    assert_eq!(part.body_styles, symbol.body_styles);
    assert_eq!(part.name, "X");
    assert_eq!(part.field("Manufacturer"), "Müller");
    assert_eq!(part.field("Reference"), "U");
    assert_eq!(part.field("Value"), "X");
    assert_eq!(part.fields.iter().filter(|f| f.name == "Value").count(), 1);
    assert_eq!(part.field("TINA.Kind"), "SUBCKT");
    assert_eq!(part.field("TINA.Symbol"), "Parts.DdB:Pair");
    assert_eq!(part.field("TINA.Line"), "3");
    assert_eq!(part.field("TINA.Category"), "Amplifier|Audio");
    assert_eq!(part.field("TINA.Suffix"), "alt");
    assert_eq!(part.field("TINA.Comment"), "compact");
    assert_eq!(part.field("TINA.Pins"), "OUT IN");
    let simulation = part.simulation.as_ref().ok_or("Missing subcircuit")?;
    assert_eq!(simulation.device, "SUBCKT");
    assert_eq!(simulation.model, "X");
    assert_eq!(simulation.pins, "2=OUT 1=IN");
    Ok(())
}

#[test]
fn numbered_drawn_and_unknown_devices_remain_distinct_without_inventing_pins() -> Result<(), String>
{
    let input = "製造元\nMODEL Part 42 [A]\nMODEL Part <NPN> [B]\nVHDLMACRO part DSP:Unit [C]\nTSMMACRO U Unknown pinout [-]\n";
    let bytes = std::iter::once(0xfeff)
        .chain(input.encode_utf16())
        .flat_map(u16::to_be_bytes)
        .collect::<Vec<_>>();
    let mut keys = Vec::new();
    let mut parts = Vec::new();
    visit(
        &bytes,
        &mut |library, device| {
            keys.push(format!("{library}:{device}"));
            Ok(None)
        },
        &mut |part| {
            parts.push(part);
            Ok(())
        },
    )?;
    assert_eq!(keys, ["DEVICES:42", "TinaICs:<NPN>", "DSP:Unit"]);
    assert_eq!(parts.len(), 4);
    assert_eq!(parts[0].name, "Part");
    assert_eq!(parts[1].name, "Part [line 3]");
    assert_eq!(parts[2].name, "part [line 4]");
    assert_eq!(parts[1].field("Sim.Name"), "Part");
    assert_eq!(parts[2].field("TINA.Model"), "part");
    assert_eq!(parts[3].field("TINA.Symbol"), "Unknown pinout");
    for part in parts {
        assert_eq!(part.field("Manufacturer"), "製造元");
        assert!(!part.field("TINA.Unavailable").is_empty());
        assert!(part.pins.is_empty());
        assert!(part.body_styles.is_empty());
    }
    Ok(())
}

#[test]
fn mismatched_or_repeated_model_labels_never_get_positional_assignments() -> Result<(), String> {
    let source = b"Maker\nSUBCKT X A B Parts:Pair [A]\nSUBCKT Y In in Parts:Pair [B]\n";
    let mut count = 0;
    visit(source, &mut |_, _| drawing().map(Some), &mut |part| {
        count += 1;
        assert_eq!(part.pins.len(), 2);
        assert!(part.field("Sim.Pins").is_empty());
        assert!(!part.field("TINA.PinMapping").is_empty());
        Ok(())
    })?;
    assert_eq!(count, 2);
    Ok(())
}

#[test]
fn catalogue_cannot_make_a_pinless_drawing_placeable() -> Result<(), String> {
    let source = b"Maker\nSUBCKT X In Out Parts:Pair [A]\n";
    visit(
        source,
        &mut |_, _| {
            let mut part = drawing()?;
            part.pins.clear();
            Ok(Some(part))
        },
        &mut |part| {
            assert!(part.pins.is_empty());
            assert!(part.body_styles.is_empty());
            assert!(part.field("TINA.Unavailable").contains("no terminals"));
            assert_eq!(part.field("TINA.Pins"), "In Out");
            Ok(())
        },
    )
}

#[test]
fn invalid_or_oversized_catalogues_and_callback_errors_are_reported() {
    let invalid = |bytes: &[u8]| visit(bytes, &mut |_, _| Ok(None), &mut |_| Ok(())).is_err();
    assert!(invalid(b"Maker\nLOCKED token"));
    assert!(invalid(b"Maker\nMODEL MissingReference [D]"));
    assert!(invalid(b"\xff\xfe\x41"));
    assert!(invalid(
        format!("Maker\nSUBCKT P {}42 [D]", "pin ".repeat(4097)).as_bytes()
    ));
    assert!(invalid(
        format!("Maker\nMODEL P 42 [D];{}", "x".repeat(65_536)).as_bytes()
    ));
    let source = b"Maker\nMODEL P 42 [D]";
    let resolution = visit(source, &mut |_, _| Err("Lookup failed".into()), &mut |_| {
        Ok(())
    });
    assert_eq!(resolution, Err("Lookup failed".into()));
    let storage = visit(source, &mut |_, _| Ok(None), &mut |_| {
        Err("Write failed".into())
    });
    assert_eq!(storage, Err("Write failed".into()));
}
