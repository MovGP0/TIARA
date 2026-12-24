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
