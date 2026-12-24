use std::io;
use tiara_format_ports::{Import, ImportMapper};
use tiara_format_x3d::X3d;
use tiara_scene::MeshMapper;

#[test]
fn primitives_preserve_two_sided_surfaces_and_cap_flags() -> io::Result<()> {
    let source = br#"<X3D version="3.3" profile="Immersive"><Scene>
        <Shape><Box solid="false"/></Shape>
        <Shape><Sphere solid="false" radius="0.003"/></Shape>
        <Shape><Cone solid="false" side="false"/></Shape>
        <Shape><Cylinder solid="false" side="false" bottom="false"/></Shape>
    </Scene></X3D>"#;
    let mesh = MeshMapper::Metres.to_model(&X3d.import(source)?)?;
    assert_eq!(mesh.surfaces.len(), 4);
    assert!(mesh.surfaces.iter().all(|s| !s.solid));
    assert!(
        mesh.surfaces[1]
            .positions
            .iter()
            .all(|p| (p[0].hypot(p[1]).hypot(p[2]) - 3.).abs() < 1e-6)
    );
    assert!(
        mesh.surfaces[2]
            .positions
            .iter()
            .all(|p| (p[1] + 1000.).abs() < 1e-8)
    );
    assert!(
        mesh.surfaces[3]
            .positions
            .iter()
            .all(|p| (p[1] - 1000.).abs() < 1e-8)
    );
    Ok(())
}

#[test]
fn a_concave_face_after_a_triangle_keeps_local_indices() -> io::Result<()> {
    let source = br#"<X3D version="3.3" profile="Immersive"><Scene>
        <Shape><IndexedFaceSet convex="false" coordIndex="0 1 2 -1 3 4 5 6 7">
            <Coordinate point="0 0 0 1 0 0 0 1 0 0 0 1 4 0 1 4 4 1 2 1 1 0 4 1"/>
        </IndexedFaceSet></Shape>
    </Scene></X3D>"#;
    let mesh = MeshMapper::Metres.to_model(&X3d.import(source)?)?;
    let face = &mesh.surfaces[0];
    assert_eq!(face.triangles.len(), 4);
    assert_eq!(face.triangles[0], [0, 1, 2]);
    assert!(
        face.triangles[1..]
            .iter()
            .flatten()
            .all(|i| (3..8).contains(i))
    );
    Ok(())
}

#[test]
fn rgba_replaces_material_opacity_and_placement_still_modulates_it() -> io::Result<()> {
    let source = br#"<X3D version="3.3" profile="Immersive"><Scene><Shape>
        <Appearance><Material transparency="1"/></Appearance>
        <IndexedFaceSet coordIndex="0 1 2">
            <Coordinate point="0 0 0 1 0 0 0 1 0"/>
            <ColorRGBA color="1 0 0 0.25 0 1 0 0.5 0 0 1 1"/>
        </IndexedFaceSet>
    </Shape></Scene></X3D>"#;
    let mesh = MeshMapper::Metres.to_model(&X3d.import(source)?)?;
    assert!((mesh.surfaces[0].material.opacity - 1.).abs() < 1e-8);
    let model = tiara_parts::Model3d {
        path: "body.x3d".into(),
        scale: [1.; 3],
        offset_mm: [0.; 3],
        rotation_deg: [0.; 3],
        opacity: 0.5,
        visible: true,
    };
    let placed = model.place_mesh(mesh)?;
    let surface = &placed.surfaces[0];
    assert!((surface.material.opacity - 0.5).abs() < 1e-8);
    assert_eq!(
        surface.colors,
        [[1., 0., 0., 0.25], [0., 1., 0., 0.5], [0., 0., 1., 1.]]
    );
    Ok(())
}
