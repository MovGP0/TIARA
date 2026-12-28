//! Manual construction of an axial part. All drawing coordinates are
//! absolute until the selected origin is subtracted at export.
use std::fs;
use std::process::Command;
use tiara_format_kicad_footprint::{
    Footprints,
    author::{Item, Mount, Shape, Spec, footprint},
    edit::{self, Change},
    geometry,
};
use tiara_format_ports::Import;
use tiara_kicad_sexpr::{Node, parse};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn axial() -> Spec {
    let mil = 0.0254;
    let terminal = |number: &str, x| Item::Pad {
        number: number.into(),
        mount: Mount::ThroughHole,
        shape: Shape::Circle,
        at: [x, 7.0],
        rotation: 0.0,
        size: [58.0 * mil; 2],
        drill: Some([37.0 * mil; 2]),
        inner_size: Some([78.0 * mil; 2]),
        mask: true,
        paste: false,
    };
    Spec {
        name: "Axial".into(),
        origin: [15.08, 7.0],
        items: vec![
            terminal("1", 10.0),
            terminal("2", 20.16),
            Item::Rect {
                start: [12.08, 6.0],
                end: [18.08, 8.0],
                width: 0.12,
                layers: vec!["F.Fab".into(), "F.SilkS".into()],
            },
            Item::Line {
                start: [10.0, 7.0],
                end: [12.08, 7.0],
                width: 0.1,
                layers: vec!["F.Fab".into()],
            },
            Item::Line {
                start: [18.08, 7.0],
                end: [20.16, 7.0],
                width: 0.1,
                layers: vec!["F.Fab".into()],
            },
            Item::Arc {
                start: [13.08, 6.0],
                mid: [14.08, 7.0],
                end: [15.08, 6.0],
                width: 0.15,
                layers: vec!["B.Fab".into()],
            },
            Item::Text {
                at: [15.08, 7.0],
                rotation: 0.0,
                size: 0.8,
                width: 0.1,
                text: "AX".into(),
                layers: vec!["F.Fab".into()],
            },
        ],
    }
}

fn artwork(root: &Node) -> Result<()> {
    let mut layers = root
        .children("fp_rect")
        .map(|n| n.value("layer"))
        .collect::<Vec<_>>();
    layers.sort_unstable();
    assert_eq!(layers, [Some("F.Fab"), Some("F.SilkS")]);
    for body in root.children("fp_rect") {
        assert!((body.need("start")?.number(1)? + 3.0).abs() < 1e-8);
        assert!((body.need("end")?.number(2)? - 1.0).abs() < 1e-8);
        assert!((body.need("stroke")?.need("width")?.number(1)? - 0.12).abs() < 1e-8);
    }
    assert_eq!(
        root.children("fp_line")
            .filter(|n| n.value("layer") == Some("F.Fab"))
            .count(),
        2
    );
    let arc = root.need("fp_arc")?;
    assert_eq!(arc.value("layer"), Some("B.Fab"));
    assert!((arc.need("mid")?.number(1)? + 1.0).abs() < 1e-8);
    let text = root
        .children("fp_text")
        .find(|n| n.at(2) == Some("AX"))
        .ok_or("Missing user text")?;
    assert_eq!(text.value("layer"), Some("F.Fab"));
    assert!(text.need("at")?.number(1)?.abs() < 1e-8);
    Ok(())
}

fn verify(source: &str) -> Result<Node> {
    let root = parse(source.as_bytes(), "footprint")?;
    geometry::geometry(&root)?;
    artwork(&root)?;
    let package = Footprints.import(source.as_bytes())?;
    assert_eq!(package.name, "Axial");
    assert_eq!(package.pads.len(), 2);
    for (number, position) in [("1", -5.08), ("2", 5.08)] {
        let pad = package
            .pads
            .iter()
            .find(|p| p.number == number)
            .ok_or("Missing pad")?;
        assert_eq!(pad.position_mm, [position, 0.0]);
        assert_eq!(pad.kind, "thru_hole");
        assert_eq!(pad.layers, ["*.Cu", "*.Mask"]);
        assert_eq!(pad.drill_mm, Some([0.9398; 2]));
        assert_eq!(pad.size_mm, [1.4732; 2]);
        assert!(pad.has_shape_overrides);
        assert_eq!(pad.copper_faces.len(), 3);
        for (face, (layer, diameter)) in
            pad.copper_faces
                .iter()
                .zip([("F.Cu", 1.4732), ("Inner.Cu", 1.9812), ("B.Cu", 1.4732)])
        {
            assert_eq!(face.layer, layer);
            assert_eq!(face.shape, "circle");
            assert_eq!(face.size_mm, [diameter; 2]);
            assert_eq!(face.offset_mm, [0.0; 2]);
        }
    }
    assert!(root.children("pad").all(|p| p.child("net").is_none()));
    Ok(root)
}

#[test]
fn manual_resistor_preserves_all_copper_and_round_trips_as_protected_source() -> Result<()> {
    let mut spec = axial();
    let source = footprint(&spec)?;
    verify(&source)?;
    let pads = edit::records(&source, false)?
        .into_iter()
        .filter(|r| r.tag == "pad")
        .collect::<Vec<_>>();
    assert_eq!(pads.len(), 2);
    let attempts = [
        Change {
            index: Some(pads[0].index),
            text: pads[1].text.clone(),
        },
        Change {
            index: Some(pads[0].index),
            text: String::new(),
        },
        Change {
            index: None,
            text: pads[0].text.clone(),
        },
    ];
    for change in attempts {
        assert!(edit::apply(&source, false, &[change]).is_err());
    }
    if let Item::Pad { number, .. } = &mut spec.items[1] {
        "1".clone_into(number);
    }
    assert!(footprint(&spec).is_err());
    Ok(())
}

#[test]
fn roundrect_faces_and_fine_positions_are_independent() -> Result<()> {
    let mut spec = axial();
    if let Item::Pad {
        at,
        shape,
        inner_size,
        ..
    } = &mut spec.items[0]
    {
        *shape = Shape::Roundrect;
        *inner_size = Some([2.0, 1.5]);
        *at = [10.000_001, 6.999_999];
    }
    let source = footprint(&spec)?;
    let package = Footprints.import(source.as_bytes())?;
    let pad = &package.pads[0];
    assert_eq!(pad.position_mm, [-5.079_999, -0.000_001]);
    let faces = &pad.copper_faces;
    assert_eq!(faces.len(), 3);
    assert_eq!(faces[0].corner_radius_mm, Some(1.4732 / 4.0));
    assert_eq!(faces[1].corner_radius_mm, Some(1.5 / 4.0));
    assert_eq!(faces[2].corner_radius_mm, faces[0].corner_radius_mm);
    Ok(())
}

#[test]
fn installed_kicad_retains_axial_stack_and_assigns_distinct_pad_ids() -> Result<()> {
    let Some(cli) = std::env::var_os("TIARA_TEST_KICAD_CLI") else {
        return Ok(());
    };
    let dir = std::env::temp_dir().join(format!("tiara-author-{}", std::process::id()));
    fs::create_dir(&dir)?;
    let result = (|| -> Result<String> {
        let input = dir.join("Input.pretty");
        let output = dir.join("Saved.pretty");
        fs::create_dir(&input)?;
        let spec = axial();
        fs::write(input.join(spec.filename()?), footprint(&spec)?)?;
        let status = Command::new(cli)
            .args(["fp", "upgrade", "--force", "--output"])
            .arg(&output)
            .arg(&input)
            .output()?;
        if !status.status.success() {
            return Err(format!(
                "KiCad footprint upgrade failed: {} {}",
                String::from_utf8_lossy(&status.stdout),
                String::from_utf8_lossy(&status.stderr)
            )
            .into());
        }
        Ok(fs::read_to_string(output.join(spec.filename()?))?)
    })();
    fs::remove_dir_all(&dir)?;
    let saved = result?;
    let root = verify(&saved)?;
    let identities = |doc: &Node| {
        doc.children("pad")
            .map(|p| {
                (
                    p.at(1).map(str::to_owned),
                    p.value("uuid").map(str::to_owned),
                )
            })
            .collect::<Vec<_>>()
    };
    let ids = identities(&root);
    assert_eq!(ids.len(), 2);
    assert!(
        ids.iter()
            .all(|(_, id)| id.as_ref().is_some_and(|s| !s.is_empty()))
    );
    assert_ne!(ids[0].1, ids[1].1);
    let shifted = edit::recenter(&saved, -5.08, 0.0)?;
    let moved = parse(shifted.as_bytes(), "footprint")?;
    assert_eq!(identities(&moved), ids);
    for (before, after) in root.children("pad").zip(moved.children("pad")) {
        assert_eq!(before.child("padstack"), after.child("padstack"));
    }
    Ok(())
}
