use std::io;
use tiara_format_ports::{Export, Import};
use tiara_format_vrml::Vrml;
use tiara_format_x3d::{Document, Placements, Scene, Value, X3d};

#[test]
fn shared_nodes_and_unknown_records() -> io::Result<()> {
    let source=br#"<X3D version="3.3" profile="Immersive"><head><meta name="author" content="A &amp; B"/></head><Scene>
    <Group><Shape DEF="box"><Box size="1 2 3"/></Shape><Shape USE="box"/></Group></Scene></X3D>"#;
    let scene = X3d.import(source)?;
    let mut bytes = Vec::new();
    X3d.export(&scene, &mut bytes)?;
    let copy = X3d.import(&bytes)?;
    assert_eq!(copy.meta, scene.meta);
    assert_eq!(copy.nodes.len(), 3);
    assert!(std::str::from_utf8(&bytes).is_ok_and(|s| s.contains("USE=\"box\"")));
    let future=br#"<X3D version="3.3" profile="Immersive"><Scene><FutureNode color="blue"/></Scene></X3D>"#;
    let raw = Document::decode(future)?;
    assert_eq!(Document::decode(&raw.encode()?)?, raw);
    assert!(X3d.import(future).is_err());
    Ok(())
}

#[test]
fn refuse_invalid_scene_data() {
    for content in [
        r#"<Shape USE="missing"/>"#,
        r#"<Box size="1 2"/>"#,
        r#"<Box size="1 2 3 error"/>"#,
        r#"<Box size="1 2 NaN"/>"#,
        "<Transform>",
    ] {
        assert!(
            X3d.import(
                format!(r#"<X3D version="3.3" profile="Immersive"><Scene>{content}</Scene></X3D>"#)
                    .as_bytes()
            )
            .is_err()
        );
    }
}

fn mesh(scene: &Scene) -> (Vec<f32>, Vec<i32>) {
    let mut points = vec![];
    let mut faces = vec![];
    for f in scene.nodes.iter().flat_map(|node| &node.fields) {
        match &f.value {
            Value::MFVec3f(v) if f.name == "point" => points.extend(v),
            Value::MFInt32(v) if f.name == "coordIndex" => faces.extend(v),
            _ => {}
        }
    }
    (points, faces)
}

#[test]
fn mechanical_geometry_survives_xml_translation() -> io::Result<()> {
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
        X3d.export(&source, &mut bytes)?;
        let scene = X3d.import(&bytes)?;
        let (points, indices) = mesh(&scene);
        assert!(!points.is_empty() && !indices.is_empty());
        assert_eq!((points, indices), mesh(&source));
        assert_eq!(scene.nodes.len(), source.nodes.len());
        count += 1;
    }
    assert!(count >= 2);
    Ok(())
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
    X3d.export(&scene, &mut bytes)?;
    let scene = X3d.import(&bytes)?;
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
