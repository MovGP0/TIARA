use super::{Footprint, Pad, Result, convert};
use crate::{
    Fpl, Mapper,
    author::{append, groups, new_library},
};
use tiara_format_ports::{Export, Import, ImportMapper};
use tiara_parts::{CopperFace, Field};

const MIL: f64 = 0.0254;

fn footprint(pads: Vec<Pad>) -> Footprint {
    Footprint {
        name: "Package".into(),
        layer: "F.Cu".into(),
        description: "Synthetic".into(),
        tags: String::new(),
        pads,
        models: Vec::new(),
        fields: vec![Field {
            name: "Reference".into(),
            value: "REF**".into(),
        }],
    }
}

fn round(number: &str, x: f64) -> Pad {
    Pad {
        number: number.into(),
        kind: "thru_hole".into(),
        shape: "circle".into(),
        position_mm: [x * MIL, 0.0],
        angle: 0.0,
        size_mm: [58.0 * MIL; 2],
        drill_mm: Some([37.0 * MIL; 2]),
        offset_mm: [0.0; 2],
        corner_radius_mm: None,
        has_shape_overrides: false,
        copper_faces: Vec::new(),
        layers: vec!["*.Cu".into(), "*.Mask".into()],
    }
}

fn stacked(number: &str, x: f64) -> Pad {
    let mut pad = round(number, x);
    pad.has_shape_overrides = true;
    for (layer, diameter) in [("F.Cu", 58.0), ("Inner.Cu", 78.0), ("B.Cu", 58.0)] {
        pad.copper_faces.push(CopperFace {
            layer: layer.into(),
            shape: "circle".into(),
            corner_radius_mm: None,
            size_mm: [diameter * MIL; 2],
            offset_mm: [0.0; 2],
        });
    }
    pad
}

fn reopen(source: &Footprint) -> Result<Footprint> {
    let (mapped, _) = convert(source)?;
    let mut library = new_library("Synthetic")?;
    append(&mut library, "Examples", &mapped)?;
    let mut bytes = Vec::new();
    Fpl.export(&library, &mut bytes)?;
    let parsed = Fpl.import(&bytes)?;
    assert_eq!(groups(&parsed)?, ["Examples"]);
    Mapper.to_model(&parsed.footprints()?[0])
}

#[test]
fn resistor_has_two_bores_and_three_copper_faces_per_terminal() -> Result<()> {
    let source = footprint(vec![stacked("1", -200.0), stacked("2", 200.0)]);
    let (_, warnings) = convert(&source)?;
    for token in ["inner layer", "Mask", "text fields", "0.001 mil"] {
        assert_eq!(warnings.iter().filter(|w| w.contains(token)).count(), 1);
    }
    let package = reopen(&source)?;
    assert_eq!(package.name, source.name);
    assert_eq!(package.description, source.description);
    assert_eq!(package.pads.len(), 2);
    for (pad, original) in package.pads.iter().zip(source.pads) {
        assert_eq!(pad.number, original.number);
        assert_eq!(pad.position_mm, original.position_mm);
        assert_eq!(pad.drill_mm, Some([37.0 * MIL; 2]));
        assert_eq!(pad.layers, ["F.Cu", "In1.Cu", "B.Cu", "F.Mask", "B.Mask"]);
        assert_eq!(pad.copper_faces.len(), 3);
        for (face, (name, diameter)) in
            pad.copper_faces
                .iter()
                .zip([("F.Cu", 58.0), ("In1.Cu", 78.0), ("B.Cu", 58.0)])
        {
            assert_eq!(face.layer, name);
            assert_eq!(face.size_mm, [diameter * MIL; 2]);
        }
    }
    Ok(())
}

#[test]
fn dip_uses_two_rows_and_preserves_a_rotated_offset_rectangle() -> Result<()> {
    let mut pins = Vec::new();
    for index in 0..8 {
        let mut pad = round(
            &(index + 1).to_string(),
            if index < 4 { -150.0 } else { 150.0 },
        );
        pad.position_mm[1] = f64::from(if index < 4 {
            index * 100 - 150
        } else {
            550 - index * 100
        }) * MIL;
        pins.push(pad);
    }
    "rect".clone_into(&mut pins[0].shape);
    pins[0].size_mm = [80.0 * MIL, 60.0 * MIL];
    pins[0].offset_mm = [5.0 * MIL, 2.0 * MIL];
    pins[0].angle = 90.0;
    let dip = footprint(pins);
    let restored = reopen(&dip)?;
    assert_eq!(restored.pads.len(), 8);
    for (actual, expected) in restored.pads.iter().zip(dip.pads) {
        assert_eq!(actual.number, expected.number);
        assert_eq!(actual.position_mm, expected.position_mm);
        assert_eq!(actual.drill_mm, expected.drill_mm);
    }
    assert_eq!(restored.pads[0].size_mm, [60.0 * MIL, 80.0 * MIL]);
    assert_eq!(restored.pads[0].offset_mm, [2.0 * MIL, -5.0 * MIL]);
    Ok(())
}

fn surface(number: &str, side: &str) -> Pad {
    Pad {
        kind: "smd".into(),
        shape: "rect".into(),
        drill_mm: None,
        size_mm: [100.0 * MIL, 50.0 * MIL],
        layers: vec![format!("{side}.Cu"), format!("{side}.Paste")],
        ..round(number, 1000.0)
    }
}

#[test]
fn surface_sides_are_separate_and_precision_cannot_join_pads() -> Result<()> {
    let first = surface("A1", "F");
    let source = footprint(vec![first.clone(), surface("B2", "B")]);
    let (_, warnings) = convert(&source)?;
    assert!(warnings.iter().any(|message| message.contains("Paste")));
    let package = reopen(&source)?;
    assert_eq!(package.pads[1].layers, ["B.Cu", "B.Paste"]);
    assert!(package.pads[1].drill_mm.is_none());
    let mut next = surface("A2", "F");
    // 1 nm separates the edges in the source. Both X coordinates
    // become exactly 1050 mil when stored separately in binary32.
    next.position_mm[0] = 1100.0_f64.mul_add(MIL, 0.000_001);
    let rounded = footprint(vec![first, next]);
    assert!(convert(&rounded).is_err_and(|e| e.to_string().contains("after rounding")));
    let inner = footprint(vec![stacked("1", 0.0), stacked("2", 70.0)]);
    assert!(convert(&inner).is_err_and(|e| e.to_string().contains("In1.Cu")));
    Ok(())
}

#[test]
fn rejects_aliases_and_partial_or_conflicting_stack_data() {
    let pad = stacked("A1", 0.0);
    let conflict = footprint(vec![pad.clone(), round("a1", 200.0)]);
    assert!(convert(&conflict).is_err_and(|e| e.to_string().contains("Duplicate pad number")));
    let mut wrong_front = pad.clone();
    wrong_front.copper_faces[0].size_mm = [1.0; 2];
    let mut unknown_layer = pad.clone();
    "In2.Cu".clone_into(&mut unknown_layer.copper_faces[1].layer);
    let mut missing = pad.clone();
    missing.copper_faces.pop();
    let mut breakout = pad.clone();
    breakout.copper_faces[1].offset_mm = [22.0 * MIL, 0.0];
    let mut repeated = pad;
    repeated.layers.push("F.Cu".into());
    for bad in [wrong_front, unknown_layer, missing, breakout, repeated] {
        assert!(convert(&footprint(vec![bad])).is_err());
    }
}

#[test]
fn rejects_unsupported_copper_instead_of_drawing_envelopes() {
    let smd = surface("5", "F");
    let hole = round("6", 0.0);
    for pad in [
        Pad {
            shape: "oval".into(),
            ..smd.clone()
        },
        Pad {
            shape: "roundrect".into(),
            corner_radius_mm: Some(0.25),
            ..smd.clone()
        },
        Pad {
            angle: 45.0,
            ..smd.clone()
        },
        Pad {
            angle: f64::NAN,
            ..smd.clone()
        },
        Pad {
            layers: vec!["F.Cu".into(), "B.Mask".into()],
            ..smd
        },
        Pad {
            drill_mm: Some([1.0, 0.5]),
            ..hole.clone()
        },
        Pad {
            kind: "np_thru_hole".into(),
            ..hole.clone()
        },
        Pad {
            shape: "custom".into(),
            ..hole.clone()
        },
        Pad {
            has_shape_overrides: true,
            ..hole.clone()
        },
        Pad {
            offset_mm: [1.0, 0.0],
            ..hole
        },
    ] {
        assert!(convert(&footprint(vec![pad])).is_err());
    }
}
