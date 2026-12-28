use super::*;
use crate::{Entry, Fpl};
use tiara_format_ports::{Export, Import};

fn face(layer: &str, shape: &str, size: [f64; 2]) -> CopperFace {
    CopperFace {
        layer: layer.into(),
        shape: shape.into(),
        size_mm: size,
        offset_mm: [0.; 2],
        corner_radius_mm: None,
    }
}

fn axial() -> Package {
    let outer = [1.4732; 2];
    let pad = |number: &str, x| Land {
        number: number.into(),
        at_mm: [x, 0.],
        drill_mm: Some(0.9398),
        layers: vec![
            face("F.Cu", "circle", outer),
            face("In1.Cu", "circle", [1.9812; 2]),
            face("B.Cu", "circle", outer),
            face("F.Mask", "circle", outer),
            face("B.Mask", "circle", outer),
        ],
    };
    Package {
        name: "Axial".into(),
        description: "Two terminals, 400 mil apart".into(),
        pads: vec![pad("1", -5.08), pad("2", 5.08)],
    }
}

fn bytes(lib: &Library) -> Result<Vec<u8>> {
    let mut buffer = vec![];
    Fpl.export(lib, &mut buffer)?;
    Ok(buffer)
}

#[test]
fn round_trip_shared_bore_and_different_inner_diameter() -> Result<()> {
    let mut lib = new_library("Ω Components")?;
    assert!(groups(&lib)?.is_empty());
    append(&mut lib, "Résistances", &axial())?;
    let encoded = bytes(&lib)?;
    let saved = Fpl.import(&encoded)?;
    assert_eq!(saved.name, "Ω Components");
    assert_eq!(groups(&saved)?, ["Résistances"]);
    let items = saved.footprints()?;
    assert_eq!(items.len(), 1);
    let item = &items[0];
    assert_eq!(item.entry.categories, "Résistances\r\n");
    assert_eq!(item.description, "Two terminals, 400 mil apart");
    let model = Mapper.to_model(item)?;
    assert_eq!(model.pads.len(), 2);
    for (index, (id, x)) in [("1", -200.), ("2", 200.)].into_iter().enumerate() {
        let stack = item.pads[index].stack();
        let layers = stack
            .layers
            .iter()
            .map(|l| l.name.as_str())
            .collect::<Vec<_>>();
        assert_eq!(
            layers,
            [
                "TOP", "IN1", "BOTTOM", "SMTOP", "SMBOTTOM", "DRILLD", "DRILLT"
            ]
        );
        assert!(
            stack
                .layers
                .iter()
                .all(|l| (l.hole_radius_mil - 18.5).abs() < 1e-5)
        );
        let pad = &model.pads[index];
        assert_eq!(pad.number, id);
        assert_eq!(pad.position_mm, [x * 0.0254, 0.]);
        assert_eq!(pad.drill_mm, Some([37. * 0.0254; 2]));
        assert_eq!(pad.copper_faces.len(), 3);
        for (face, size) in pad.copper_faces.iter().zip([58., 78., 58.]) {
            assert_eq!(face.size_mm, [size * 0.0254; 2]);
        }
    }
    Ok(())
}

#[test]
fn append_preserves_unknown_metadata_and_all_prior_records_byte_for_byte() -> Result<()> {
    let mut lib = new_library("Parts")?;
    append(&mut lib, "First", &axial())?;
    lib.preamble = 0x1234;
    lib.flags = 0x9876;
    lib.version.data.extend([9, 8, 7]);
    lib.library.data.extend([1, 2, 3]);
    lib.replace_entry(
        b"TFootPrint",
        0,
        &Entry {
            name: "Existing".into(),
            categories: "First\r\nOther\nFirst\r\n".into(),
        },
    )?;
    lib.records
        .insert(1, record("Extra", 77, vec![0x99, 0, 0xff]));
    let before = bytes(&lib)?;
    let mut imported = Fpl.import(&before)?;
    assert_eq!(groups(&imported)?, ["First", "Other"]);

    let smd = Package {
        name: "Logic".into(),
        description: String::new(),
        pads: (0..8)
            .map(|i| Land {
                number: format!("P{}", i + 1),
                at_mm: [f64::from(i) * 2.54, 2.54],
                drill_mm: None,
                layers: ["B.Cu", "B.Mask", "B.Paste"]
                    .map(|layer| face(layer, "rect", [1.27, 2.54]))
                    .to_vec(),
            })
            .collect(),
    };
    append(&mut imported, "Other", &smd)?;
    append(&mut imported, "New", &axial())?;
    let after = bytes(&imported)?;
    let end_size = 1 + b"[END_OF_FILE]".len() + 2 + 4;
    assert!(after.starts_with(&before[..before.len() - end_size]));
    assert!(after.ends_with(&before[before.len() - end_size..]));
    let reopened = Fpl.import(&after)?;
    assert_eq!(groups(&reopened)?, ["First", "Other", "New"]);
    let items = reopened.footprints()?;
    let second = Mapper.to_model(&items[1])?;
    assert_eq!(second.name, "Logic");
    assert_eq!(second.pads.len(), 8);
    for (index, pad) in second.pads.iter().enumerate() {
        assert_eq!(pad.number, format!("P{}", index + 1));
        assert_eq!(pad.layers, ["B.Cu", "B.Mask", "B.Paste"]);
        assert_eq!(pad.size_mm, [50. * 0.0254, 100. * 0.0254]);
        assert!(pad.drill_mm.is_none());
    }
    Ok(())
}

#[test]
fn bad_input_and_late_errors_never_modify_the_original() -> Result<()> {
    let mut original = new_library("Parts")?;
    append(&mut original, "Existing group", &axial())?;
    let mut lib = original.clone();
    let mut item = axial();
    "AXIAL".clone_into(&mut item.name);
    assert!(append(&mut lib, "Other", &item).is_err());
    "New".clone_into(&mut item.name);
    for group in ["", " ", "two\nnames", "zero\0", &"G".repeat(256)] {
        assert!(append(&mut lib, group, &item).is_err());
    }
    let reject = |p: &mut Land, case| match case {
        0 => "1".clone_into(&mut p.number),
        1 => p.at_mm[0] = f64::NAN,
        2 => p.layers[1].size_mm = [0.05; 2],
        3 => p.layers[0].offset_mm[0] = 1.,
        4 => "oval".clone_into(&mut p.layers[1].shape),
        5 => "Unsupported".clone_into(&mut p.layers[0].layer),
        6 => p.layers.push(p.layers[0].clone()),
        7 => p.at_mm = [-5.08, 0.],
        // At this magnitude the nearest f32 is farther than 0.001 mil.
        _ => p.at_mm[0] = 75_000.003 * 0.0254,
    };
    for case in 0..9 {
        let mut bad = item.clone();
        reject(&mut bad.pads[1], case);
        assert!(append(&mut lib, "Group", &bad).is_err(), "case {case}");
        assert_eq!(lib, original);
    }
    lib.records.pop();
    let truncated = lib.clone();
    assert!(append(&mut lib, "Group", &item).is_err());
    assert_eq!(lib, truncated);
    Ok(())
}
