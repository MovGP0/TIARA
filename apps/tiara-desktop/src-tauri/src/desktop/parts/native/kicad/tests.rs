use super::{encode, symbol_name};
use std::collections::BTreeSet;
use tiara_format_kicad_symbol::Symbols;
use tiara_format_ports::Import;
use tiara_parts::{Component, Field};

fn read(bytes: &[u8]) -> Result<Component, String> {
    Symbols
        .import(bytes)
        .map_err(|why| why.to_string())?
        .pop()
        .ok_or_else(|| "Missing symbol".into())
}

fn fixture() -> Result<Component, String> {
    read(br#"(kicad_symbol_lib(version 20241209)(generator "TIARA")
(symbol "Pair"
    (pin_numbers(hide yes))(pin_names(offset 0)(hide yes))
    (property "Reference" "U")
    (property "Value" "Pair")
    (property "TINA Label" "U")
    (property "TINA.Kind" "SUBCKT")
    (property "TINA.Model" "Pair")
    (property "TINA.Symbol" "ICs:Pair")
    (property "TINA.Comment" "a \"quoted\" \\ path\nsecond line")
    (property "Sim.Device" "SUBCKT")
    (property "Sim.Name" "Pair")
    (property "Sim.Pins" "1=in 2=out")
    (symbol "Pair_1_1"
        (rectangle(start -1.27 1.27)(end 1.27 -1.27)(stroke(width 0.1)(type solid)(color 5 10 15 1))(fill(type color)(color 100 200 255 1)))
        (circle(center 0 0)(radius 0.5)(stroke(width 0.000001)(type solid))(fill(type background)))
        (polyline(pts(xy -2.54 0)(xy 2.54 0))(stroke(width 0.1)(type solid))(fill(type none)))
        (arc(start -1 0)(mid 0 1)(end 1 0)(stroke(width 0.1)(type solid))(fill(type none)))
        (bezier(pts(xy 0 0)(xy 0.5 0)(xy 1 -0.5)(xy 1 -1))(stroke(width 0.1)(type solid))(fill(type none)))
        (text "Q" (at -0.5 0.5 0)(effects(font(face "Arial")(size 1 1)(bold yes)(italic yes)(color 0 0 0 1))(justify left top)))
        (pin unspecified line(at -2.54 0 0)(length 0)(name "in"(effects(font(size 0 0))))(number "1"(effects(font(size 0 0)))))
        (pin unspecified line(at 2.54 0 180)(length 0)(name "out"(effects(font(size 0 0))))(number "2"(effects(font(size 0 0)))))
)))"#)
}

fn library(record: &str) -> String {
    format!("(kicad_symbol_lib(version 20241209)(generator \"TIARA\")\n{record}\n)")
}

#[test]
fn electrical_data_properties_and_graphics_round_trip() -> Result<(), String> {
    let mut part = fixture()?;
    part.fields.push(Field {
        name: "Manufacturer".into(),
        value: "Test µΩ".into(),
    });
    let mut warnings = BTreeSet::new();
    let record = encode(&part, &mut warnings)?;
    assert_eq!(read(library(&record).as_bytes())?, part);
    assert!(
        warnings
            .iter()
            .any(|message| message.contains("pad numbers"))
    );
    assert!(
        warnings
            .iter()
            .any(|message| message.contains("not embedded"))
    );
    let original = warnings.clone();
    encode(&part, &mut warnings)?;
    assert_eq!(warnings, original);
    Ok(())
}

#[test]
fn reserved_names_are_distinct_and_partial_artwork_is_reported() -> Result<(), String> {
    let mut part = fixture()?;
    part.name = "<PNP>".into();
    part.fields.push(Field {
        name: "TINA Preview".into(),
        value: "Missing native geometry.".into(),
    });
    let mut warnings = BTreeSet::new();
    let copy = read(library(&encode(&part, &mut warnings)?).as_bytes())?;
    assert_eq!(copy.field("TINA.OriginalName"), "<PNP>");
    assert_eq!(copy.field("TINA.Symbol"), "ICs:Pair");
    assert_ne!(copy.name, part.name);
    assert_ne!(symbol_name(&copy.name), copy.name);
    assert!(warnings.iter().any(|w| w.contains("missing")));
    assert!(warnings.iter().any(|w| w.contains("TINA.OriginalName")));
    Ok(())
}

#[test]
fn refused_electrical_changes_name_the_failing_symbol() -> Result<(), String> {
    let part = fixture()?;
    let refused = |changed: Component| {
        assert!(encode(&changed, &mut BTreeSet::new()).is_err_and(|e| e.contains("Pair")));
    };
    let mut missing = part.clone();
    missing.fields.push(Field {
        name: "TINA.Unavailable".into(),
        value: "Missing DDB".into(),
    });
    refused(missing);
    let mut duplicate = part.clone();
    duplicate.pins[1].number = "1".into();
    refused(duplicate);
    let mut injection = part.clone();
    injection.pins[0].electrical = "input)(invalid".into();
    refused(injection);
    let mut bonded = part;
    bonded.bonds = vec![vec!["1".into(), "2".into()]];
    refused(bonded);
    Ok(())
}

#[test]
fn kicad_can_render_a_converted_catalogue_device() -> Result<(), String> {
    let Some(cli) = std::env::var_os("TIARA_TEST_KICAD_CLI") else {
        return Ok(());
    };
    let part = fixture()?;
    let source = library(&encode(&part, &mut BTreeSet::new())?);
    let temp = tempfile::tempdir().map_err(|why| why.to_string())?;
    let file = temp.path().join("Catalogue.kicad_sym");
    std::fs::write(&file, source).map_err(|why| why.to_string())?;
    let output = std::process::Command::new(cli)
        .args(["sym", "export", "svg", "--symbol", "Pair", "--output"])
        .arg(temp.path())
        .arg(&file)
        .output()
        .map_err(|why| why.to_string())?;
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        std::fs::read_dir(temp.path())
            .map_err(|why| why.to_string())?
            .flatten()
            .any(|entry| entry.path().extension().is_some_and(|ext| ext == "svg"))
    );
    Ok(())
}
