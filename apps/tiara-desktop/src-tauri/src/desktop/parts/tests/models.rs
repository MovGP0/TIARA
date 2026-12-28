use super::{Catalogue, Fixture, files};
use crate::desktop::parts::models::{Inspection, MAX_BYTES, ModelPath::Local, inspect, preview};

fn count(summary: &Inspection, key: &str) -> Option<usize> {
    summary
        .counts
        .iter()
        .find(|(k, _)| *k == key)
        .map(|(_, n)| *n)
}

fn step(records: &str) -> String {
    format!(
        "ISO-10303-21;HEADER;FILE_DESCRIPTION(('test'),'2;1');FILE_NAME('a','',(''),(''),'','','');FILE_SCHEMA(('TEST'));ENDSEC;DATA;{records}ENDSEC;END-ISO-10303-21;"
    )
}

// Optional public KiCad 10 libraries. Never bundle the third-party model.
#[test]
fn installed_resistor_footprint_resolves_its_matching_step_body() -> Result<(), String> {
    let Some(share) = std::env::var_os("TIARA_TEST_KICAD10_SHARE") else {
        return Ok(());
    };
    // Match the native directory picker's canonical root on Windows.
    let share = std::path::PathBuf::from(share)
        .canonicalize()
        .map_err(|why| why.to_string())?;
    let path = share.join("footprints/Resistor_SMD.pretty/R_0603_1608Metric.kicad_mod");
    let mut db = Catalogue::default();
    db.variables
        .insert("KICAD10_3DMODEL_DIR".into(), share.join("3dmodels"));
    let id = db.add(files::load(&path, None)?)?;
    let super::Asset::Footprint(part) = &db.item(id)?.asset else {
        return Err("Missing resistor footprint".into());
    };
    let [one, two] = part.pads.as_slice() else {
        return Err("Expected two terminals.".into());
    };
    assert_eq!(one.number, "1");
    assert_eq!(two.number, "2");
    assert!(one.position_mm[0] < 0. && two.position_mm[0] > 0.);
    db.item(id)?
        .footprint_source
        .as_ref()
        .ok_or("Missing drawing")?
        .geometry()?;
    let model = db.model_path(id, 0)?;
    let info = inspect(&model)?;
    assert_eq!(info.format, "STEP");
    assert!(count(&info, "Cartesian points").is_some_and(|n| n > 0));
    let mesh = preview(&model, db.model(id, 0)?)?;
    assert!(mesh.surfaces.iter().any(|s| !s.triangles.is_empty()));
    Ok(())
}

#[test]
fn inspect_by_footprint_and_model_index_only() -> Result<(), String> {
    let f = Fixture::new()?;
    let mut db = Catalogue::default();
    let part = db.add(files::load(&f.0.join("chips.kicad_sym"), None)?)?;
    let fp = db.add(files::load(&f.0.join("Sockets.pretty"), None)?)?;
    assert!(db.model_path(fp, 0).is_err());
    db.variables.insert("MODELS".into(), f.0.clone());
    assert!(db.model_path(fp, 0).is_err());
    let source =
        step("#1=CARTESIAN_POINT('',(0.,0.,0.));#2=(LENGTH_UNIT()SI_UNIT(.MILLI.,.METRE.));");
    f.write("body.step", &source)?;
    let summary = inspect(&db.model_path(fp, 0)?)?;
    assert_eq!(summary.format, "STEP");
    assert_eq!(summary.bytes, source.len());
    assert_eq!(count(&summary, "Entities"), Some(2));
    assert_eq!(count(&summary, "Cartesian points"), Some(1));
    assert!(preview(&db.model_path(fp, 0)?, db.model(fp, 0)?).is_err());
    assert!(db.model_path(part, 0).is_err());
    assert!(db.model_path(fp, 1).is_err());
    assert!(db.model_path(999, 0).is_err());
    Ok(())
}

#[test]
fn scene_counts_shared_geometry_once_and_leaves_inline_unopened() -> Result<(), String> {
    let f = Fixture::new()?;
    f.write("Sockets.pretty/DIP.kicad_mod",r#"(footprint "DIP" (layer "F.Cu")
        (model "body.WRL") (model "case.x3d") (model "../body.step") (model "https://example.invalid/body.step"))"#)?;
    f.write(
        "Sockets.pretty/body.WRL",
        r#"#VRML V2.0 utf8
        DEF P Shape {
            appearance Appearance { material Material {} }
            geometry IndexedFaceSet {
                coord Coordinate { point [0 0 0,1 0 0,1 1 0,0 1 0] }
                coordIndex [0 1 2 -1, 0 2 3]
            }
        }
        Transform { children [USE P] }
        Inline {url ["missing.wrl"]}
    "#,
    )?;
    f.write(
        "Sockets.pretty/case.x3d",
        r#"<X3D version="3.3" profile="Immersive"><Scene>
        <Group><Shape DEF="box"><Box size="1 2 3"/></Shape><Shape USE="box"/></Group>
    </Scene></X3D>"#,
    )?;
    f.write("body.step", &step("#1=POINT();"))?;
    let mut db = Catalogue::default();
    let fp = db.add(files::load(&f.0.join("Sockets.pretty"), None)?)?;
    let vrml = inspect(&db.model_path(fp, 0)?)?;
    assert_eq!(vrml.format, "VRML");
    for (name, expected) in [
        ("Shapes", 1),
        ("Transforms", 1),
        ("Inline nodes", 1),
        ("Coordinate points", 4),
        ("Indexed faces", 2),
        ("Materials", 1),
    ] {
        assert_eq!(count(&vrml, name), Some(expected), "{name}");
    }
    let x3d = inspect(&db.model_path(fp, 1)?)?;
    assert_eq!(x3d.format, "X3D");
    assert_eq!(count(&x3d, "Distinct nodes"), Some(3));
    assert_eq!(count(&x3d, "Shapes"), Some(1));
    let mesh = preview(&db.model_path(fp, 1)?, db.model(fp, 1)?)?;
    assert_eq!(mesh.surfaces.len(), 2);
    assert_eq!(mesh.surfaces[0].positions[0], [-500., -1000., -1500.]);
    assert!(preview(&db.model_path(fp, 0)?, db.model(fp, 0)?).is_err_and(|e| e.contains("Inline")));
    assert!(db.model_path(fp, 2).is_err());
    assert!(db.model_path(fp, 3).is_err());
    Ok(())
}

#[test]
fn stp_preview_applies_footprint_placement_after_assembly_units() -> Result<(), String> {
    let f = Fixture::new()?;
    f.write(
        "Sockets.pretty/DIP.kicad_mod",
        r#"(footprint "DIP" (layer "F.Cu")
        (model "body.StP" (opacity 0.5) (offset (xyz 5 1 4)) (rotate (xyz 0 0 90))))"#,
    )?;
    let source =
        include_str!("../../../../../../../crates/formats/step/tests/fixtures/two-instances.step");
    f.write("Sockets.pretty/body.StP", source)?;
    let mut db = Catalogue::default();
    let fp = db.add(files::load(&f.0.join("Sockets.pretty"), None)?)?;
    let mesh = preview(&db.model_path(fp, 0)?, db.model(fp, 0)?)?;
    assert_eq!(mesh.surfaces.len(), 2);
    // First assembly occurrence maps (2,3,5) to (17,2,5). KiCad then
    // rotates by -90 degrees around Z and adds the footprint offset.
    assert!(mesh.surfaces.iter().any(|s| {
        s.positions.iter().any(|[x, y, z]| {
            (x - 7.).abs() < 1e-8 && (y + 16.).abs() < 1e-8 && (z - 9.).abs() < 1e-8
        })
    }));
    assert!(
        mesh.surfaces
            .iter()
            .all(|s| (s.material.opacity - 0.5).abs() < 1e-8)
    );
    Ok(())
}

#[test]
fn vrml_placement_keeps_orientation_units_opacity_and_visibility() -> Result<(), String> {
    let f = Fixture::new()?;
    f.write("Sockets.pretty/DIP.kicad_mod",r#"(footprint "DIP" (layer "F.Cu")
        (model "body.wrl" (hide yes) (opacity 0.5) (offset (xyz 5 1 4)) (scale (xyz 2 1 1)) (rotate (xyz 0 0 90))))"#)?;
    f.write("Sockets.pretty/body.wrl",r"#VRML V2.0 utf8
        Shape { appearance Appearance {material Material {transparency 0.25}}
        geometry IndexedFaceSet {coord Coordinate {point [1 0 0,0 1 0,0 0 0]} coordIndex [0 1 2 -1]}}")?;
    let mut db = Catalogue::default();
    let fp = db.add(files::load(&f.0.join("Sockets.pretty"), None)?)?;
    let mesh = preview(&db.model_path(fp, 0)?, db.model(fp, 0)?)?;
    assert!(!mesh.visible);
    let shape = &mesh.surfaces[0];
    assert!((shape.material.opacity - 0.375).abs() < 1e-8);
    let [x, y, z] = shape.positions[0];
    assert!(
        (x - 5.).abs() < 1e-8
            && (y - 2.0_f64.mul_add(-2.54, 1.)).abs() < 1e-8
            && (z - 4.).abs() < 1e-8
    );
    Ok(())
}

#[test]
fn malformed_unsupported_and_oversized_models_are_diagnosed() -> Result<(), String> {
    let f = Fixture::new()?;
    for (file, contents, format) in [
        ("bad.STP", step("#1=POINT(#2);"), "STEP"),
        ("bad.vrml", "no header".into(), "VRML"),
        ("bad.x3d", "<X3D>".into(), "X3D"),
    ] {
        f.write(file, &contents)?;
        assert!(inspect(&Local(f.0.join(file))).is_err_and(|e| e.starts_with(format)));
    }
    assert!(inspect(&Local(f.0.join("chips.kicad_sym"))).is_err());
    let path = f.0.join("big.stp");
    std::fs::File::create(&path)
        .and_then(|file| file.set_len(MAX_BYTES as u64 + 1))
        .map_err(|why| why.to_string())?;
    assert!(inspect(&Local(path)).is_err_and(|why| why.contains("exceeds")));
    Ok(())
}

// A zstd-compressed, checksummed unit cube. Its local namesake is deliberately invalid.
const BOX_MODEL: &str = r#"(footprint "DIP" (layer "F.Cu")
    (model "kicad-embed://Box.wrl" (offset (xyz 5 1 4)) (opacity 0.5))
    (embedded_files (file (name "Box.wrl") (type model)
      (data |KLUv/SA2sQEAI1ZSTUwgVjIuMCB1dGY4ClNoYXBlIHsgZ2VvbWV0cnkgQm94IHsgc2l6ZSAxIDEgMSB9IH0K|)
      (checksum "56849F06B47A1773E520378305064F6B"))))"#;

#[test]
fn embedded_model_is_scoped_and_decodes_after_catalogue_release() -> Result<(), String> {
    let f = Fixture::new()?;
    f.write("Sockets.pretty/DIP.kicad_mod", BOX_MODEL)?;
    f.write("Sockets.pretty/Box.wrl", "Leave this file alone")?;
    f.write(
        "Sockets.pretty/Other.kicad_mod",
        r#"(footprint "Other" (layer "F.Cu")
        (model "kicad-embed://Box.wrl")
        (model "kicad-embed://../Box.wrl")
        (model "kicad-embed:///Box.wrl"))"#,
    )?;
    let mut db = Catalogue::default();
    db.add(files::load(&f.0.join("Sockets.pretty"), None)?)?;
    let owner = db.footprint("Sockets:DIP")?;
    let other = db.footprint("Sockets:Other")?;
    // Neither the file on disk nor the other footprint is a fallback.
    assert!(
        db.model_path(other, 0)
            .is_err_and(|e| e.contains("Box.wrl"))
    );
    assert!(db.model_path(other, 1).is_err());
    assert!(db.model_path(other, 2).is_err());
    let source = db.model_path(owner, 0)?;
    let placement = db.model(owner, 0)?.clone();
    drop(db);
    let summary = inspect(&source)?;
    assert_eq!(summary.format, "VRML");
    assert_eq!(
        summary.bytes,
        "#VRML V2.0 utf8\nShape { geometry Box { size 1 1 1 } }\n".len()
    );
    assert_eq!(count(&summary, "Shapes"), Some(1));
    let mesh = preview(&source, &placement)?;
    assert_eq!(mesh.surfaces.len(), 1);
    let surface = &mesh.surfaces[0];
    assert_eq!(surface.triangles.len(), 12);
    assert!((surface.material.opacity - 0.5).abs() < 1e-8);
    let [x, y, z] = surface.positions[0];
    let half = 2.54 * 0.5;
    assert!((x - (5.0 - half)).abs() < 1e-8);
    assert!((y - (1.0 - half)).abs() < 1e-8);
    assert!((z - (4.0 - half)).abs() < 1e-8);
    let original = std::fs::read_to_string(f.0.join("Sockets.pretty/Box.wrl"))
        .map_err(|why| why.to_string())?;
    assert_eq!(original, "Leave this file alone");
    Ok(())
}

#[test]
fn embedded_model_requires_matching_kind_and_valid_payload() -> Result<(), String> {
    let f = Fixture::new()?;
    let file = "Sockets.pretty/DIP.kicad_mod";
    f.write(file, &BOX_MODEL.replace("(type model)", "(type datasheet)"))?;
    let mut db = Catalogue::default();
    let fp = db.add(files::load(&f.0.join(file), None)?)?;
    assert!(db.model_path(fp, 0).is_err());

    f.write(file, &BOX_MODEL.replace("56849F06", "06849F06"))?;
    let mut db = Catalogue::default();
    let fp = db.add(files::load(&f.0.join(file), None)?)?;
    let source = db.model_path(fp, 0)?;
    assert!(inspect(&source).is_err_and(|e| e.contains("Box.wrl")));
    assert!(preview(&source, db.model(fp, 0)?).is_err_and(|e| e.contains("Box.wrl")));
    Ok(())
}

#[test]
fn paired_models_have_one_vrml_shape_per_step_face() -> Result<(), String> {
    let path = std::path::Path::new(env!("TIARA_TEST_FIXTURES")).join("PCB");
    for part in ["key", "washer"] {
        let model = path.join(part);
        let step = inspect(&Local(model.with_extension("step")))?;
        let wrl = inspect(&Local(model.with_extension("wrl")))?;
        // These two exports have one Shape for every ADVANCED_FACE. Check
        // against the authored declarations as well as against each other.
        let text =
            std::fs::read_to_string(model.with_extension("wrl")).map_err(|e| e.to_string())?;
        let expected = text.matches("Shape {").count();
        assert!(expected > 0);
        assert_eq!(count(&step, "Advanced faces"), Some(expected));
        assert_eq!(count(&wrl, "Shapes"), Some(expected));
        assert!(count(&wrl, "Indexed faces").is_some_and(|faces| faces >= expected));
    }
    Ok(())
}
