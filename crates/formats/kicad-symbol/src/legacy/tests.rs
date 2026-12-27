use super::*;
use crate::{Symbols, dcm::Dcm};
use tiara_parts::drawing::{Fill, Geometry, PowerScope};

const LIB: &str = r#"﻿EESchema-LIBRARY Version 2.4
#encoding utf-8
DEF Pair U 0 40 N Y 2 L N
F0 "U" -50 150 50 H V C CNN
F1 "Pair" 0 -150 50 V V L TIB
F2 "Device:SO" 0 0 25 H I C CNN
F3 "~" 0 0 25 H I C CNN
F4 "text \"quoted\" C:\path" 0 0 25 H I C CNN "Vendor"
ALIAS Variant
$FPLIST
 SO*
 DIP*
$ENDFPLIST
DRAW
S -100 100 100 -100 0 1 10 f
A 0 0 100 -900 900 0 1 10 N 0 -100 0 100
C 0 0 50 0 2 0 F
P 3 0 2 0 -100 0 0 0 0 100 N
B 4 0 2 0 -100 0 0 0 0 100 100 100 N
T 900 0 100 40 0 1 1 "Q'' Test" Italic 1 R T
T 0 0 0 40 0 1 2 Unquoted~text Normal 0 C C
X ~RST 1 -200 50 100 R 25 40 1 1 I IC
X B 2 200 0 100 L 25 40 2 1 O V
X A 1 -200 50 100 R 25 40 1 2 I CL
X B 2 200 0 100 L 25 40 2 2 O
X VSS 3 0 -200 100 U 25 40 0 0 W N
X VCC 4 0 200 100 D 25 40 0 0 W N
ENDDRAW
ENDDEF
#End Library
"#;

fn field<'a>(part: &'a Component, key: &str) -> Option<&'a str> {
    part.fields
        .iter()
        .find(|f| f.name == key)
        .map(|f| f.value.as_str())
}

#[test]
fn roundtrip_alias_metadata_and_drawings_through_modern_parser() -> Result<()> {
    let docs = Dcm
        .import(
            br#"EESchema-DOCLIB Version 2.0
$CMP Variant
D Alias ") (symbol "not a symbol"
F alias.pdf
$ENDCMP
$CMP Pair
D Dual
K gate logic
F base.pdf
$ENDCMP
#End Doc Library
"#,
        )
        .map_err(|e| e.to_string())?;
    let input = LIB.replace('\n', "\r\n");
    let mut parts = Vec::new();
    let mut body = String::new();
    visit(
        std::io::BufReader::with_capacity(3, input.as_bytes()),
        &docs,
        &mut |part, text, version| {
            assert_eq!(version, VERSION);
            assert_eq!(Symbols::definition_name(text)?, part.name);
            body.push_str(text);
            parts.push(part);
            Ok(())
        },
    )?;
    let source = format!("(kicad_symbol_lib (version {VERSION}) {body})");
    assert_eq!(
        Symbols
            .import(source.as_bytes())
            .map_err(|e| e.to_string())?,
        parts
    );
    let [base, alias] = parts.as_slice() else {
        return Err("expected two symbols".into());
    };
    assert_eq!(alias.name, "Variant");
    assert!(body.contains("(extends \"Pair\")"));
    assert!(body.contains("(at 0.0000 -3.8100 90)"));
    assert_eq!(base.pins, alias.pins);
    assert_eq!(base.artwork, alias.artwork);
    assert_eq!(field(base, "Reference"), Some("U"));
    assert_eq!(field(base, "Value"), Some("Pair"));
    assert_eq!(field(base, "Footprint"), Some("Device:SO"));
    assert_eq!(field(base, "Description"), Some("Dual"));
    assert_eq!(field(base, "Datasheet"), Some("base.pdf"));
    assert_eq!(field(alias, "Vendor"), Some(r#"text "quoted" C:\path"#));
    assert_eq!(field(alias, "Value"), Some("Variant"));
    assert_eq!(
        field(alias, "Description"),
        Some("Alias \") (symbol \"not a symbol\"")
    );
    assert_eq!(field(alias, "Datasheet"), Some("alias.pdf"));
    assert_eq!(field(alias, "ki_keywords"), Some("gate logic"));
    assert_eq!(field(alias, "ki_fp_filters"), Some("SO* DIP*"));
    assert_eq!(field(alias, "ki_locked"), Some(""));
    assert_eq!(base.body_styles, ["Standard", "Alternate"]);
    assert!(!base.artwork.show_numbers && base.artwork.show_names);
    assert_eq!(base.artwork.name_offset_nm, 1_016_000);
    assert_eq!(base.pins.len(), 6);
    let pin = base
        .pins
        .iter()
        .find(|p| p.name == "~{RST}")
        .ok_or("missing overbar pin")?;
    assert_eq!(pin.position_nm, [-5_080_000, 1_270_000]);
    assert_eq!(pin.length_nm, 2_540_000);
    assert_eq!(pin.angle, 0);
    assert_eq!(pin.shape, "inverted_clock");
    assert_eq!((pin.unit, pin.style), (1, 1));
    assert_eq!((pin.name_size_nm, pin.number_size_nm), (1_016_000, 635_000));
    let g = &base.artwork.graphics;
    assert_eq!(g.len(), 7);
    assert_eq!(g[0].fill, Fill::Background);
    assert_eq!(g[0].stroke.width_nm, 254_000);
    assert_eq!(
        g[1].geometry,
        Geometry::Arc {
            start: [0, -2_540_000],
            mid: [-2_540_000, 0],
            end: [0, 2_540_000]
        }
    );
    assert_eq!(g[2].fill, Fill::Outline);
    assert!(matches!(g[3].geometry, Geometry::Polyline { .. }));
    assert!(matches!(g[4].geometry, Geometry::Bezier { .. }));
    let Geometry::Text { label } = &g[5].geometry else {
        return Err("expected text".into());
    };
    assert_eq!(label.value, "Q\" Test");
    assert!(label.bold && label.italic);
    assert_eq!(label.angle, 900);
    assert_eq!(label.justify, ["right", "top"]);
    assert!(matches!(&g[6].geometry,Geometry::Text{label} if label.value=="Unquoted text"));
    Ok(())
}

#[test]
fn power_symbol_and_older_implicit_arc_endpoints() -> Result<()> {
    let input = b"EESchema-LIB Version 2.3 SYMBOL
DEF ~VSS #PWR 0 0 N N 1 F P
DRAW
A 0 0 100 -900 900 0 1 0
X VSS 1 0 0 0 U 50 50 1 1 W N
ENDDRAW
ENDDEF";
    visit(&input[..], &Documentation::default(), &mut |part, _, _| {
        assert_eq!(part.name, "VSS");
        assert_eq!(part.power, Some(PowerScope::Global));
        assert!(part.on_board && part.include_in_bom);
        assert!(part.pins[0].hidden);
        assert_eq!(part.pins[0].electrical, "power_in");
        assert_eq!(part.pins[0].angle, 90);
        assert_eq!(
            part.artwork.graphics[0].geometry,
            Geometry::Arc {
                start: [0, -2_540_000],
                mid: [-2_540_000, 0],
                end: [0, 2_540_000]
            }
        );
        Ok(())
    })
}

#[test]
fn legacy_names_and_overbars_are_converted_once() -> std::io::Result<()> {
    let source = LIB
        .replace("DEF Pair", "DEF A{slash}B{dblquote}C")
        .replace("X ~RST 1", "X ~{RESET} 1");
    let parts = LegacySymbols::default().import(source.as_bytes())?;
    assert_eq!(parts[0].name, "A/B\"C");
    assert!(parts[1].pins.iter().any(|p| p.name == "~{RESET}"));
    assert_eq!(fields::overbar("(~Q) A~~B"), "(~{Q}) A~B");
    Ok(())
}

#[test]
fn refuse_spice_malformed_and_oversized_input() {
    let read = |input: &str| {
        visit(
            input.as_bytes(),
            &Documentation::default(),
            &mut |_, _, _| Ok(()),
        )
    };
    assert!(read(".SUBCKT X a b\n.ENDS\n").is_err_and(|e| e.contains("SPICE")));
    for (old, new) in [
        ("Version 2.4", "Version 3.0"),
        ("ALIAS Variant", "ALIAS Pair"),
        ("F0 \"U\"", "F0 \"unfinished"),
        ("F4", "F3"),
        ("ENDDEF", ""),
        ("ENDDRAW", ""),
        ("I IC", "I LZ"),
        ("I IC", "? IC"),
        ("X B 2", "X B [2,3]"),
        ("U 25", "? 25"),
        ("P 3", "P 99999999999"),
        ("B 4", "B 3"),
        ("T 900", "Z 900"),
        ("2 2 O", "3 2 O"),
        ("-200 50", "-999999 50"),
        ("$ENDFPLIST", ""),
        ("Version 2.4", "Version 2.4\0"),
    ] {
        assert!(read(&LIB.replace(old, new)).is_err(), "{old} -> {new}");
    }
    assert!(read(&LIB.replace("Variant", &"x".repeat(MAX_LINE))).is_err());
}

#[test]
fn legacy_bytes_match_cli_geometry_and_alias_metadata() -> std::io::Result<()> {
    let bytes = include_bytes!("../../../../../tests/fixtures/KiCadLegacy/Logic.lib");
    let docs = Dcm.import(include_bytes!(
        "../../../../../tests/fixtures/KiCadLegacy/Logic.dcm"
    ))?;
    let plain = LegacySymbols::default().import(bytes)?;
    let parts = LegacySymbols::new(&docs).import(bytes)?;
    assert_eq!(parts.len(), 2);
    assert_eq!(plain[0].artwork, parts[0].artwork);
    assert_eq!(field(&plain[0], "Datasheet"), Some(""));
    for (part, name, keywords) in [
        (&parts[0], "DualBuffer", "buffer push-pull"),
        (&parts[1], "DualAlt", "alternate alias-923"),
    ] {
        assert_eq!(part.name, name);
        assert_eq!(field(part, "ki_keywords"), Some(keywords));
        assert_eq!(field(part, "ki_fp_filters"), Some("Demo*"));
        assert_eq!(part.pins.len(), 4);
        assert_eq!(part.pins[3].position_nm, [5_080_000, 0]);
        assert_eq!(part.pins[3].angle, 180);
        assert_eq!(part.pins[3].unit, 2);
        assert_eq!(part.artwork.graphics[0].stroke.pattern, "solid");
    }
    visit(&bytes[..], &docs, &mut |_, text, _| {
        assert!(text.contains("(property \"ki_fp_filters\" \"Demo*\""));
        Ok(())
    })
    .map_err(std::io::Error::other)
}

#[test]
fn failure_stops_before_reading_the_next_definition() {
    let source=b"EESchema-LIBRARY Version 2.4\nDEF First U 0 0 N N 1 F N\nDRAW\nENDDRAW\nENDDEF\nbad second\n";
    let mut bytes = &source[..];
    let result = visit(&mut bytes, &Documentation::default(), &mut |_, _, _| {
        Err("cancelled".into())
    });
    assert!(result.is_err_and(|e| e.contains("cancelled")));
    assert_eq!(bytes, b"bad second\n");
}
