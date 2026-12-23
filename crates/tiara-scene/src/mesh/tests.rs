use super::*;
use crate::x3d::vrml97::Parser;

fn map(body: &str, mapper: MeshMapper) -> io::Result<Mesh> {
    let source = format!("#VRML V2.0 utf8\n{body}");
    let scene = Parser::new(&source, "")
        .parse()
        .map_err(|why| io::Error::other(why.to_string()))?;
    mapper.to_model(&scene)
}

#[test]
fn shared_shapes_apply_pivots_switches_and_legacy_units() -> io::Result<()> {
    let source = r"DEF part Shape { geometry Box {size 2 2 2} }
        Transform { translation 3 0 0 center 1 0 0 rotation 0 0 1 1.5707963267948966 children [USE part] }
        Switch { whichChoice 1 choice [Inline {url []} USE part] }";
    let mesh = map(source, MeshMapper::KiCadVrml)?;
    assert_eq!(mesh.surfaces.len(), 3);
    assert_eq!(mesh.surfaces[0].triangles.len(), 12);
    let point = |i: usize| DVec3::from_array(mesh.surfaces[i].positions[0]);
    assert!(point(0).abs_diff_eq(DVec3::splat(-2.54), 1e-6));
    assert!(point(1).abs_diff_eq(DVec3::new(5., -2., -1.) * 2.54, 1e-5));
    assert_eq!(point(2), point(0));
    let scaled = map(
        "Transform { scale 0.5 0.5 0.5 children [Shape {geometry Box {}}] }",
        MeshMapper::KiCadVrml,
    )?;
    assert_eq!(scaled.surfaces[0].positions[0], [-0.5; 3]);
    Ok(())
}

#[test]
fn indexed_quad_converts_meters_winding_and_normals() -> io::Result<()> {
    let mesh = map(
        r"Shape { appearance Appearance {material Material {diffuseColor 1 0 0 transparency 0.25}}
        geometry IndexedFaceSet {coord Coordinate {point [0 0 0,1 0 0,1 1 0,0 1 0]}
        coordIndex [0 1 2 3] ccw FALSE solid FALSE
        normal Normal {vector [0 0 -1]} normalPerVertex FALSE}}",
        MeshMapper::Metres,
    )?;
    let surface = &mesh.surfaces[0];
    assert!(!surface.solid);
    assert_eq!(surface.triangles, [[0, 2, 1], [0, 3, 2]]);
    assert_eq!(surface.positions[2], [1000., 1000., 0.]);
    assert_eq!(surface.normals, vec![[0., 0., -1.]; 4]);
    assert_eq!(surface.material.diffuse, [1., 0., 0.]);
    assert!((surface.material.opacity - 0.75).abs() < 1e-8);
    Ok(())
}

#[test]
fn refuses_partial_or_excessive_geometry() {
    for source in [
        "Inline {url [\"missing.wrl\"]}",
        "Shape {geometry Box {}} Shape {geometry Sphere {}}",
        "Shape {geometry IndexedFaceSet {coord Coordinate {point [0 0 0,1 0 0,0 1 0]} coordIndex [0 1 3]}}",
    ] {
        assert!(map(source, MeshMapper::Metres).is_err());
    }
    let mut scene = String::from("DEF a0 Group {}\n");
    for i in 0..16 {
        use std::fmt::Write as _;
        assert!(
            writeln!(
                scene,
                "DEF a{} Group {{children [USE a{i} USE a{i}]}}",
                i + 1
            )
            .is_ok()
        );
    }
    assert!(map(&scene, MeshMapper::Metres).is_err_and(|e| e.to_string().contains("instances")));
}

#[test]
fn usb_enclosures_preserve_materials_and_all_indexed_triangles() -> io::Result<()> {
    for (side, shapes, triangles) in [("top", 120, 1368), ("bottom", 125, 1550)] {
        let path = std::path::Path::new(env!("TIARA_EXAMPLES"))
            .join(format!("PCB/USB dongle/enclosure12704_{side}.WRL"));
        let src = std::fs::read_to_string(path)?;
        let scene = Parser::new(&src, "")
            .parse()
            .map_err(|e| io::Error::other(e.to_string()))?;
        let mesh = MeshMapper::KiCadVrml.to_model(&scene)?;
        assert_eq!(mesh.surfaces.len(), shapes);
        assert_eq!(
            mesh.surfaces
                .iter()
                .map(|s| s.triangles.len())
                .sum::<usize>(),
            triangles
        );
        for s in &mesh.surfaces {
            assert!(!s.solid);
            assert!((s.material.diffuse[0] - 0.479).abs() < 1e-6);
            assert!(
                s.normals
                    .iter()
                    .all(|n| (DVec3::from_array(*n).length() - 1.).abs() < 1e-8)
            );
        }
    }
    Ok(())
}
