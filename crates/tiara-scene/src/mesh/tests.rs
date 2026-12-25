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
        "Shape {geometry Box {}} Shape {geometry IndexedLineSet {}}",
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
fn mechanical_parts_preserve_materials_and_all_indexed_triangles() -> io::Result<()> {
    for (part, shapes, triangles) in [("washer", 4, 16 * 4 * 2), ("key", 8, 2 * 4 + 6 * 2)] {
        let path =
            std::path::Path::new(env!("TIARA_TEST_FIXTURES")).join(format!("PCB/{part}.wrl"));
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
            assert_eq!(s.material.diffuse, [0.25, 0.75, 0.5]);
            check_winding(s);
            assert!(
                s.normals
                    .iter()
                    .all(|n| (DVec3::from_array(*n).length() - 1.).abs() < 1e-8)
            );
        }
    }
    Ok(())
}

#[test]
fn an_array_of_indexed_washers_preserves_each_instance() -> io::Result<()> {
    use std::fmt::Write as _;
    let path = std::path::Path::new(env!("TIARA_TEST_FIXTURES")).join("PCB/washer.wrl");
    let source = std::fs::read_to_string(path)?;
    let mut body = format!("DEF washer Group {{ children [\n{source}\n] }}\n");
    for slot in 1..32 {
        writeln!(
            body,
            "Transform {{ translation {} 0 0 children [ USE washer ] }}",
            12 * slot
        )
        .map_err(io::Error::other)?;
    }
    let mesh = map(&body, MeshMapper::Metres)?;
    assert_eq!(mesh.surfaces.len(), 32 * 4);
    for (slot, washer) in (0..32).zip(mesh.surfaces.as_chunks::<4>().0) {
        let center = 12_000.0 * f64::from(slot);
        for surface in washer {
            assert_eq!(surface.triangles.len(), 16 * 2);
            assert_eq!(surface.material.diffuse, [0.25, 0.75, 0.5]);
            assert!(
                surface
                    .positions
                    .iter()
                    .all(|p| (p[0] - center).abs() <= 5000.)
            );
            check_winding(surface);
        }
    }
    Ok(())
}

fn check_winding(surface: &Surface) {
    for &triangle in &surface.triangles {
        let [a, b, c] = triangle.map(|index| DVec3::from_array(surface.positions[index as usize]));
        let front = (b - a).cross(c - a);
        for index in triangle {
            let normal = DVec3::from_array(surface.normals[index as usize]);
            assert!((normal.length() - 1.).abs() < 1e-10);
            assert!(
                front.dot(normal) > 0.,
                "triangle {triangle:?} is reversed or degenerate"
            );
        }
    }
}

#[test]
fn round_primitives_face_outwards_with_separate_cap_normals() -> io::Result<()> {
    let mesh = map(
        r"Shape { geometry Cylinder {radius 2 height 6} }
        Shape { geometry Cone { bottomRadius 2 height 6 } }
        Shape { geometry Sphere { radius 2 } }",
        MeshMapper::Metres,
    )?;
    assert_eq!(mesh.surfaces.len(), 3);
    for (i, s) in mesh.surfaces.iter().enumerate() {
        check_winding(s);
        assert!(s.solid);
        for (&point, &normal) in s.positions.iter().zip(&s.normals) {
            let p = DVec3::from_array(point);
            let n = DVec3::from_array(normal);
            if i == 2 {
                assert!(p.abs_diff_eq(2000. * n, 1e-8));
                continue;
            }
            assert!((p.y.abs() - 3000.).abs() < 1e-8);
            if n.y.abs() > 0.999 {
                assert!(n.y * p.y > 0.);
                assert!(i == 0 || p.y < 0.);
            } else if i == 0 {
                assert!(n.y.abs() < 1e-8);
                assert!((n.dot(p) - 2000.).abs() < 1e-8);
            } else {
                assert!((n.y - 1. / 10.0_f64.sqrt()).abs() < 1e-8);
            }
        }
    }
    Ok(())
}

#[test]
fn caps_can_be_selected_independently_and_invisible_shapes_are_skipped() -> io::Result<()> {
    let mesh = map(
        r"Shape { geometry Cylinder { side FALSE top FALSE } }
        Shape { geometry Cylinder { side FALSE bottom FALSE } }
        Shape { geometry Cone { bottom FALSE side FALSE } }
        Shape { geometry Cone { bottom FALSE } }
        Shape { geometry Cylinder { bottom FALSE top FALSE } }",
        MeshMapper::KiCadVrml,
    )?;
    assert_eq!(mesh.surfaces.len(), 4);
    for (s, y) in mesh.surfaces[..2].iter().zip([-1., 1.]) {
        assert!(s.normals.iter().all(|n| (n[1] - y).abs() < 1e-8));
        assert!(
            s.positions
                .iter()
                .all(|p| f64::mul_add(y, -2.54, p[1]).abs() < 1e-8)
        );
        check_winding(s);
    }
    assert!(
        mesh.surfaces[2]
            .normals
            .iter()
            .all(|n| n[1] > 0. && n[1] < 1.)
    );
    assert!(mesh.surfaces[3].normals.iter().all(|n| n[1].abs() < 1e-8));
    Ok(())
}

#[test]
fn invalid_dimensions_and_excessive_shared_spheres_fail_explicitly() {
    for kind in [
        "Sphere {radius -1}",
        "Cylinder {height 0}",
        "Cone {bottomRadius 0}",
    ] {
        let src = format!("Shape {{geometry {kind}}}");
        assert!(map(&src, MeshMapper::Metres).is_err());
    }
    let src = format!(
        "DEF part Shape {{ geometry Sphere {{}} }} {}",
        "USE part ".repeat(700)
    );
    assert!(map(&src, MeshMapper::Metres).is_err_and(|e| e.to_string().contains("geometry limit")));
}

#[test]
fn recessed_outline_keeps_the_opening_and_each_corner_normal() -> io::Result<()> {
    // A vertical 4 x 4 face with a 2 x 3 notch in the top edge.
    let mesh = map(
        r"Shape { geometry IndexedFaceSet { convex FALSE ccw FALSE
        coord Coordinate {point [2 0 0,2 4 0,2 4 4,2 3 4,2 3 1,2 1 1,2 1 4,2 0 4]}
        coordIndex [7 6 5 4 3 2 1 0 -1]
        normal Normal {vector [1 0 0, 1 1 0]}
        normalIndex [0 0 0 0 1 0 0 0 -1] } }",
        MeshMapper::Metres,
    )?;
    let face = &mesh.surfaces[0];
    assert_eq!(face.triangles.len(), 6);
    check_winding(face);
    assert_eq!(face.positions[4], [2000., 3000., 4000.]);
    assert!(
        DVec3::from_array(face.normals[4]).abs_diff_eq(DVec3::new(1., 1., 0.).normalize(), 1e-8)
    );
    let mut twice_area = 0.;
    let mut covered = [false; 8];
    for &triangle in &face.triangles {
        let [a, b, c] = triangle.map(|id| {
            covered[id as usize] = true;
            DVec3::from_array(face.positions[id as usize]) / 1000.
        });
        twice_area += (b - a).cross(c - a).x;
        // An edge joining the two uprights above the notch would seal it.
        for (u, v) in [(a, b), (b, c), (c, a)] {
            let midpoint = (u + v) * 0.5;
            assert!(midpoint.z <= 1. || midpoint.y <= 1. || midpoint.y >= 3.);
        }
    }
    assert!(covered.into_iter().all(|v| v));
    assert!((twice_area / 2. - (16. - 6.)).abs() < 1e-8);
    Ok(())
}

#[test]
fn ambiguous_polygons_are_rejected_even_with_a_convex_hint() {
    for coordinates in [
        "0 0 0, 4 0 0, 4 4 0, 0 4 1",
        "0 0 0, 4 0 0, 4 4 0, 2 0 0",
        "0 0 0, 4 0 0, 4 0 0, 0 4 0",
        "0 0 0, 4 3 0, 0 3 0, 3 0 0",
        "0 3 0, 2 -3 0, -3 1 0, 3 1 0, -2 -3 0",
    ] {
        let indices = if coordinates.matches(',').count() == 4 {
            "0 1 2 3 4"
        } else {
            "0 1 2 3"
        };
        let src = format!(
            "Shape {{geometry IndexedFaceSet {{coord Coordinate {{point [{coordinates}]}} coordIndex [{indices}]}}}}"
        );
        assert!(map(&src, MeshMapper::Metres).is_err(), "{coordinates}");
    }
}

#[test]
fn collinear_vertices_are_retained_and_the_budget_is_shared() -> io::Result<()> {
    let points = [
        [0., 0., 0.],
        [1., 0., 1.],
        [2., 0., 2.],
        [2., 2., 2.],
        [0., 2., 0.],
    ];
    let mut triangles = Vec::new();
    let mut work = 40;
    triangulate::append(&points, true, 9, &mut triangles, &mut work)?;
    assert_eq!(triangles.len(), 3);
    for id in 9..14 {
        assert!(triangles.iter().any(|t| t.contains(&id)));
    }
    assert!(triangulate::append(&points, true, 0, &mut triangles, &mut work).is_err());
    Ok(())
}

#[test]
fn shared_points_can_have_different_face_and_vertex_colours() -> io::Result<()> {
    let red = [1., 0., 0., 1.];
    let green = [0., 1., 0., 1.];
    let blue = [0., 0., 1., 1.];
    let yellow = [1., 1., 0., 1.];
    for (fields, want) in [
        ("colorPerVertex FALSE", [red, red, red, green, green, green]),
        (
            "colorPerVertex FALSE colorIndex [2 3]",
            [blue, blue, blue, yellow, yellow, yellow],
        ),
        ("", [red, green, blue, red, blue, yellow]),
        (
            "colorIndex [2 2 3 -1 0 1 3]",
            [blue, blue, yellow, red, green, yellow],
        ),
    ] {
        let src=format!("Shape {{appearance Appearance {{material Material {{transparency 0.25}}}}
            geometry IndexedFaceSet {{ coord Coordinate {{point [0 0 0,1 0 0,1 1 0,0 1 0]}}
            coordIndex [0 1 2 -1 0 2 3] color Color {{color [1 0 0,0 1 0,0 0 1,1 1 0]}} {fields} }} }}");
        let mesh = map(&src, MeshMapper::Metres)?;
        let surface = &mesh.surfaces[0];
        assert_eq!(surface.colors, want);
        assert!((surface.material.opacity - 0.75).abs() < 1e-8);
    }
    Ok(())
}

#[test]
fn invalid_colour_references_fail_instead_of_falling_back_to_material() {
    for fields in [
        "colorIndex [0 0 -1 0]",
        "colorIndex [0 0]",
        "colorIndex [0 1 0 -1]",
        "colorPerVertex FALSE colorIndex [-1]",
    ] {
        let src = format!(
            "Shape {{geometry IndexedFaceSet {{coord Coordinate {{point [0 0 0,1 0 0,0 1 0]}}
            coordIndex [0 1 2 -1] color Color {{color [1 0 0]}} {fields} }} }}"
        );
        assert!(map(&src, MeshMapper::Metres).is_err(), "{fields}");
    }
}
