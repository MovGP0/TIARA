use std::io;
use tiara_format_ports::{Export, Import};
use tiara_format_vrml::{Placements, Scene, Value, Vrml};

fn faces(scene: &Scene) -> Vec<Vec<i32>> {
    scene
        .nodes
        .iter()
        .flat_map(|node| &node.fields)
        .filter_map(|f| match &f.value {
            Value::MFInt32(v) if f.name == "coordIndex" => Some(v.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn paired_mechanical_models() -> io::Result<()> {
    let mut count = 0;
    for entry in walkdir::WalkDir::new(env!("TIARA_TEST_FIXTURES")) {
        let entry = entry?;
        let path = entry.path();
        if path
            .extension()
            .is_none_or(|s| !s.eq_ignore_ascii_case("wrl"))
        {
            continue;
        }
        let source = Vrml.import(&std::fs::read(path)?)?;
        let mut bytes = Vec::new();
        Vrml.export(&source, &mut bytes)?;
        assert!(bytes.starts_with(b"#VRML V2.0 utf8\n"));
        let scene = Vrml.import(&bytes)?;
        assert!(!faces(&source).is_empty());
        assert_eq!(faces(&source), faces(&scene));
        assert_eq!(source.nodes.len(), scene.nodes.len());
        let points = |s: &Scene| {
            s.nodes
                .iter()
                .flat_map(|node| &node.fields)
                .filter_map(|f| match &f.value {
                    Value::MFVec3f(v) if f.name == "point" => Some(v.clone()),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(points(&source), points(&scene));
        count += 1;
    }
    assert!(count >= 2);
    Ok(())
}

#[test]
fn preserve_named_instances_and_escaped_strings() -> io::Result<()> {
    let source=Vrml.import(b"#VRML V2.0 utf8\n# comment\nDEF part Transform {children [ Inline {url [\"a # [{.wrl\"]} ]}\nUSE part")?;
    let mut bytes = Vec::new();
    Vrml.export(&source, &mut bytes)?;
    let scene = Vrml.import(&bytes)?;
    assert_eq!(scene.contexts[0].root_nodes, vec![Some(0), Some(0)]);
    Ok(())
}

#[test]
fn malformed_scene_and_broken_mesh_are_rejected() {
    for input in [
        "Transform {",
        "UnknownType {}",
        "Shape {geometry IndexedFaceSet {coord Coordinate {point [0 0 0,1 0 0,0 1 0]} coordIndex [0 1 3 -1]}}",
        "USE missing",
    ] {
        assert!(
            Vrml.import(format!("#VRML V2.0 utf8\n{input}").as_bytes())
                .is_err(),
            "{input}"
        );
    }
}
#[test]
fn placement_units_angles_and_hidden_choice() -> io::Result<()> {
    use tiara_format_ports::{ExportMapper, ImportMapper};
    use tiara_parts::Model3d;
    let mut m = Model3d {
        path: "P&A \"package\".wrl".into(),
        offset_mm: [12., -100., 31.],
        scale: [1.5, 2., 0.4],
        rotation_deg: [12., 25., -35.],
        opacity: 1.,
        visible: false,
    };
    let scene = Placements.to_record(std::slice::from_ref(&m))?;
    let mut bytes = Vec::new();
    Vrml.export(&scene, &mut bytes)?;
    let scene = Vrml.import(&bytes)?;
    let models = Placements.to_model(&scene)?;
    assert_eq!(models.len(), 1);
    let read = &models[0];
    assert_eq!(read.path, m.path);
    assert!(!read.visible);
    for (a, b) in [
        (read.offset_mm, m.offset_mm),
        (read.scale, m.scale),
        (read.rotation_deg, m.rotation_deg),
    ] {
        for (x, y) in a.into_iter().zip(b) {
            assert!((x - y).abs() < 0.0001, "{x} vs {y}");
        }
    }
    m.opacity = 0.25;
    assert!(Placements.to_record(&[m]).is_err());
    Ok(())
}
