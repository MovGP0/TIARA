use super::{Item, Mount, Result, Shape, Spec, footprint};
use crate::{Footprints, edit};
use tiara_format_ports::Import;
use tiara_kicad_sexpr::parse;

fn specimen(items: Vec<Item>) -> Spec {
    Spec {
        name: "R_Axial".into(),
        origin: [11.0, 4.0],
        items,
    }
}

fn hole(number: &str, x: f64) -> Item {
    Item::Pad {
        number: number.into(),
        mount: Mount::ThroughHole,
        shape: Shape::Circle,
        at: [x, 4.0],
        size: [1.6; 2],
        rotation: 0.0,
        drill: Some([0.8; 2]),
        inner_size: None,
        mask: true,
        paste: false,
    }
}

fn label(text: &str) -> Item {
    Item::Text {
        at: [11.0, 7.0],
        rotation: 90.0,
        size: 1.0,
        width: 0.15,
        text: text.into(),
        layers: vec!["F.SilkS".into(), "B.Fab".into()],
    }
}

#[test]
fn empty_preview_then_axial_resistor_uses_selected_origin() -> Result<()> {
    let mut spec = specimen(Vec::new());
    assert_eq!(spec.filename()?, "R_Axial.kicad_mod");
    let empty = footprint(&spec)?;
    assert!(Footprints.import(empty.as_bytes())?.pads.is_empty());
    assert!(!empty.contains("(attr "));
    spec.items = vec![
        hole("1", 5.92),
        hole("2", 16.08),
        Item::Rect {
            start: [8.0, 3.0],
            end: [14.0, 5.0],
            width: 0.15,
            layers: vec!["F.SilkS".into(), "F.Fab".into()],
        },
        Item::Line {
            start: [7.0, 4.0],
            end: [8.0, 4.0],
            width: 0.2,
            layers: vec!["F.Fab".into()],
        },
    ];
    let source = footprint(&spec)?;
    let part = Footprints.import(source.as_bytes())?;
    assert_eq!(part.pads.len(), 2);
    for (pad, (number, x)) in part.pads.iter().zip([("1", -5.08), ("2", 5.08)]) {
        assert_eq!(pad.number, number);
        assert_eq!(pad.position_mm, [x, 0.0]);
        assert_eq!(pad.size_mm, [1.6; 2]);
        assert_eq!(pad.drill_mm, Some([0.8; 2]));
        assert_eq!(pad.layers, ["*.Cu", "*.Mask"]);
    }
    let root = parse(source.as_bytes(), "footprint")?;
    assert_eq!(root.value("attr"), Some("through_hole"));
    assert_eq!(root.children("fp_rect").count(), 2);
    assert_eq!(root.need("fp_line")?.need("start")?.at(1), Some("-4"));
    // Authored records also pass the existing editor's immutable identity checks.
    let moved = edit::recenter(&source, -5.08, 0.0).map_err(std::io::Error::other)?;
    let part = Footprints.import(moved.as_bytes())?;
    assert_eq!(part.pads[0].position_mm, [0.0, 0.0]);
    assert_eq!(part.pads[1].position_mm, [10.16, 0.0]);
    Ok(())
}

#[test]
fn back_copper_and_plated_slots_keep_layers_and_one_shared_bore() -> Result<()> {
    let mut spec = specimen(vec![
        Item::Pad {
            number: "A1".into(),
            mount: Mount::Back,
            shape: Shape::Oval,
            at: [14.0, 5.0],
            size: [2.0, 1.0],
            rotation: -30.0,
            drill: None,
            inner_size: None,
            mask: false,
            paste: true,
        },
        Item::Pad {
            number: "B2".into(),
            mount: Mount::Front,
            shape: Shape::Rect,
            at: [9.0, 5.0],
            size: [1.0; 2],
            rotation: 0.0,
            drill: None,
            inner_size: None,
            mask: true,
            paste: false,
        },
    ]);
    let surface = footprint(&spec)?;
    let part = Footprints.import(surface.as_bytes())?;
    assert!(surface.contains("(attr smd)"));
    assert_eq!(part.pads[0].layers, ["B.Cu", "B.Paste"]);
    assert_eq!(part.pads[1].layers, ["F.Cu", "F.Mask"]);
    assert!((part.pads[0].angle + 30.0).abs() < 1e-8);
    spec.items.push(Item::Pad {
        number: "C3".into(),
        mount: Mount::ThroughHole,
        shape: Shape::Roundrect,
        at: [11.0, 9.0],
        size: [1.5, 2.0],
        rotation: 90.0,
        drill: Some([0.7, 1.1]),
        inner_size: Some([2.0, 2.5]),
        mask: true,
        paste: false,
    });
    let mixed = footprint(&spec)?;
    let part = Footprints.import(mixed.as_bytes())?;
    assert_eq!(part.pads.len(), 3);
    assert_eq!(part.pads[2].drill_mm, Some([0.7, 1.1]));
    assert_eq!(mixed.matches("(drill ").count(), 1);
    assert_eq!(mixed.matches("(roundrect_rratio 0.25)").count(), 3);
    assert!(mixed.contains("(layer \"Inner\" (shape roundrect) (size 2 2.5)"));
    assert!(mixed.contains("(attr through_hole)"));
    Ok(())
}

#[test]
fn annotations_clear_ink_and_quoted_text_cannot_introduce_geometry() -> Result<()> {
    let text = r#"Ω\" (pad "7" smd rect) ;"#;
    let spec = specimen(vec![
        label(text),
        Item::Circle {
            center: [11.0, -2.0],
            end: [12.0, -2.0],
            width: 0.4,
            layers: vec!["B.CrtYd".into()],
        },
        Item::Arc {
            start: [10.0, 4.0],
            mid: [11.0, 3.0],
            end: [12.0, 4.0],
            width: 0.1,
            layers: vec!["F.CrtYd".into()],
        },
    ]);
    let source = footprint(&spec)?;
    let root = parse(source.as_bytes(), "footprint")?;
    assert_eq!(root.children("pad").count(), 0);
    assert_eq!(root.children("fp_text").count(), 2);
    for item in root.children("fp_text") {
        assert_eq!(item.at(2), Some(text));
        let mirrored = item.need("effects")?.value("justify") == Some("mirror");
        assert_eq!(mirrored, item.value("layer") == Some("B.Fab"));
    }
    let labels = root
        .children("property")
        .map(|node| node.need("at")?.number(2))
        .collect::<Result<Vec<_>>>()?;
    assert!(labels[0] < -7.2);
    assert!(labels[1] > 15.0);
    let shifted = edit::recenter(&source, 1.0, 1.0).map_err(std::io::Error::other)?;
    assert!(shifted.contains("(fp_arc (start -2 -1) (mid -1 -2) (end 0 -1)"));
    Ok(())
}

#[test]
fn duplicate_names_and_invalid_layer_or_text_rejected() {
    for number in ["", "a2", "A2", "x y", "1\"", "μ", "0/1"] {
        let spec = specimen(vec![hole("A2", 0.0), hole(number, 5.0)]);
        assert!(footprint(&spec).is_err(), "{number}");
    }
    let mut spec = specimen(Vec::new());
    spec.name = "../escape".into();
    assert!(footprint(&spec).is_err() && spec.filename().is_err());
    for text in ["", "   ", "A\nB", &"a".repeat(257)] {
        assert!(footprint(&specimen(vec![label(text)])).is_err());
    }
    let mut item = label("Display");
    for names in [
        vec![],
        vec!["F.SilkS", "F.SilkS"],
        vec!["F.Cu"],
        vec!["B.Fab\") (net 1"],
    ] {
        if let Item::Text { layers, .. } = &mut item {
            *layers = names.into_iter().map(str::to_owned).collect();
        }
        assert!(footprint(&specimen(vec![item.clone()])).is_err());
    }
    assert!(footprint(&specimen(vec![label("Two sides"); 2049])).is_err());
}

#[test]
fn rejects_mismatched_drill_and_stack_even_after_rounding() {
    for (mount, drill, inner_size, paste) in [
        (Mount::Front, Some([1.0; 2]), None, false),
        (Mount::Back, None, Some([1.0; 2]), false),
        (Mount::ThroughHole, None, None, false),
        (Mount::ThroughHole, Some([1.0; 2]), None, true),
        (Mount::ThroughHole, Some([0.0, 1.0]), None, false),
        (Mount::ThroughHole, Some([1.0, 1.599_999_9]), None, false),
        (Mount::ThroughHole, Some([1.0; 2]), Some([1.1, 1.2]), false),
        (Mount::ThroughHole, Some([1.0; 2]), Some([1.0; 2]), false),
    ] {
        let item = Item::Pad {
            number: "A".into(),
            mount,
            shape: Shape::Circle,
            at: [0.0; 2],
            size: [1.6; 2],
            rotation: 0.0,
            drill,
            inner_size,
            mask: true,
            paste,
        };
        assert!(footprint(&specimen(vec![item])).is_err());
    }
}

#[test]
fn degenerate_shapes_and_invalid_dimensions_fail_before_writing() {
    let layers = vec!["F.SilkS".into()];
    for item in [
        Item::Rect {
            start: [0.0; 2],
            end: [0.0, 2.0],
            width: 0.1,
            layers: layers.clone(),
        },
        Item::Line {
            start: [1.0; 2],
            end: [1.0, 1.000_000_1],
            width: 0.1,
            layers: layers.clone(),
        },
        Item::Circle {
            center: [0.0; 2],
            end: [0.0; 2],
            width: 1.0,
            layers: layers.clone(),
        },
        Item::Arc {
            start: [0.0; 2],
            mid: [1.0; 2],
            end: [2.0; 2],
            width: 1.0,
            layers: layers.clone(),
        },
        Item::Arc {
            start: [11.0, 4.0],
            mid: [900.42, 755.3],
            end: [900.42, 755.3],
            width: 1.0,
            layers,
        },
        hole("1", f64::NAN),
        hole("1", f64::INFINITY),
        hole("1", -999.9),
    ] {
        assert!(footprint(&specimen(vec![item])).is_err());
    }
    let mut spec = specimen(Vec::new());
    spec.origin[1] = f64::NAN;
    assert!(footprint(&spec).is_err());
}
