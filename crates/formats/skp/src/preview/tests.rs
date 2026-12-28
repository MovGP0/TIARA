use super::*;
use crate::{Container, FaceOptions, Shell, VffCreateOptions, create_vff};
use openskp::{DefinitionOptions, Instance, InstanceOptions, SkpBuilder};

fn rectangle(container: Container) -> Result<Document> {
    Shell {
        container,
        faces: vec![vec![[0., 0., 0.], [2., 0., 0.], [2., 1., 0.], [0., 1., 0.]]],
    }
    .build()
}

#[test]
fn native_inches_are_independent_of_display_units() -> Result<()> {
    for container in [Container::Modern, Container::Classic] {
        let mut doc = rectangle(container)?;
        doc.model.units = Some("millimeters".to_owned());
        let mesh = MeshMapper.to_model(&doc)?;
        let surface = &mesh.surfaces[0];
        assert_eq!(surface.triangles.len(), 2);
        assert!(surface.positions.contains(&[50.8, 25.4, 0.0]));
    }
    Ok(())
}

fn signed_area(surface: &Surface) -> f64 {
    surface
        .triangles
        .iter()
        .map(|tri| {
            let [a, b, c] = tri.map(|index| DVec3::from_array(surface.positions[index as usize]));
            (b - a).cross(c - a).z / 2.0
        })
        .sum()
}

#[test]
fn hole_is_open_and_painted_face_retains_its_colour() -> Result<()> {
    let mut builder = create_vff(VffCreateOptions::default()).map_err(io::Error::other)?;
    let paint = builder
        .add_material("Copper", &[255, 0, 0], None, &[])
        .map_err(io::Error::other)?;
    let options = FaceOptions {
        material: Some(paint),
        holes: vec![vec![[1., 1., 0.], [2., 1., 0.], [2., 2., 0.], [1., 2., 0.]]],
        ..FaceOptions::default()
    };
    builder
        .add_face(
            &[[0., 0., 0.], [4., 0., 0.], [4., 3., 0.], [0., 3., 0.]],
            &options,
        )
        .map_err(io::Error::other)?;
    let doc = Document::modern(builder)?;
    let mesh = MeshMapper.to_model(&doc)?;
    let surface = &mesh.surfaces[0];
    assert_eq!(surface.material.diffuse, [1., 0., 0.]);
    assert!((signed_area(surface).abs() / 25.4_f64.powi(2) - 11.0).abs() < 1e-8);
    for tri in &surface.triangles {
        let [a, b, c] = tri.map(|index| DVec3::from_array(surface.positions[index as usize]));
        let inside = DVec3::new(1.3, 1.4, 0.) * 25.4;
        let signs = [(a, b), (b, c), (c, a)].map(|(p, q)| (q - p).cross(inside - p).z);
        assert!(signs.iter().any(|&v| v < 0.) && signs.iter().any(|&v| v > 0.));
    }
    Ok(())
}

fn nested() -> Result<Document> {
    let mut doc = rectangle(Container::Classic)?;
    let mut part = std::mem::take(doc.model.root_mut());
    part.id = 1;
    for face in part.faces.values_mut() {
        face.normal = Some([0., 0., 1.]);
    }
    doc.model.definitions.insert(1, part);
    // Rotate 90 degrees, translate (3,0,1), then scale the entire result by 2.
    let child = Instance {
        ref_idx: Some(1),
        matrix: vec![0., -1., 0., 1., 0., 0., 0., 0., 1., 3., 0., 1., 2.],
        ..Instance::default()
    };
    doc.model.definitions.insert(
        2,
        Definition {
            id: 2,
            instances: vec![child],
            ..Definition::default()
        },
    );
    doc.model.root_mut().instances.push(Instance {
        ref_idx: Some(2),
        matrix: vec![-1., 0., 0., 0., 1., 0., 0., 0., 1., 10., 2., 0., 1.],
        ..Instance::default()
    });
    Ok(doc)
}

#[test]
fn authored_component_is_placed_once_per_visible_instance() -> Result<()> {
    let mut builder = SkpBuilder::new();
    let handle = {
        let mut part = builder
            .add_component_definition("Fin", &DefinitionOptions::default())
            .map_err(io::Error::other)?;
        part.add_face(
            &[[0., 0., 0.], [1., 0., 0.], [0., 0., 1.]],
            &FaceOptions::default(),
        )
        .map_err(io::Error::other)?;
        part.close().map_err(io::Error::other)?
    };
    for (x, hidden) in [(0., false), (1., true), (2., false)] {
        let placement = InstanceOptions {
            translation: [x, 0., 1.],
            hidden,
            ..InstanceOptions::default()
        };
        builder
            .add_instance(handle, &placement)
            .map_err(io::Error::other)?;
    }
    let doc = Document::classic(&mut builder)?;
    let mesh = MeshMapper.to_model(&doc)?;
    let surface = &mesh.surfaces[0];
    assert_eq!(surface.triangles.len(), 2);
    assert!(surface.positions.contains(&[0., 0., 50.8]));
    assert!(surface.positions.contains(&[50.8, 0., 50.8]));
    Ok(())
}

#[test]
fn nested_scale_rotation_reflection_and_repeated_instances() -> Result<()> {
    let mut doc = nested()?;
    let root = doc.model.root_mut();
    let repeated = root.instances[0].clone();
    root.instances.push(Instance {
        hidden: true,
        ..repeated.clone()
    });
    root.instances.push(repeated);
    let mesh = MeshMapper.to_model(&doc)?;
    let surface = &mesh.surfaces[0];
    assert_eq!(surface.triangles.len(), 4);
    assert!((signed_area(surface) / 25.4_f64.powi(2) - 16.).abs() < 1e-8);
    for corner in [[4., 2., 2.], [6., 6., 2.]] {
        let expected = DVec3::from_array(corner) * 25.4;
        assert!(
            surface
                .positions
                .iter()
                .any(|&p| DVec3::from_array(p).distance(expected) < 1e-8)
        );
    }
    Ok(())
}

#[test]
fn cycles_singular_placements_and_missing_geometry_are_errors() -> Result<()> {
    let mut doc = nested()?;
    let cycle = doc.model.root().instances[0].clone();
    doc.model
        .definitions
        .get_mut(&2)
        .ok_or_else(|| invalid("Missing test definition"))?
        .instances
        .push(cycle);
    assert!(MeshMapper.to_model(&doc).is_err());
    for scale in [0., f64::INFINITY, 1e9] {
        let mut doc = nested()?;
        doc.model.root_mut().instances[0].matrix[12] = scale;
        assert!(MeshMapper.to_model(&doc).is_err());
    }
    let mut broken = rectangle(Container::Modern)?;
    broken.model.root_mut().edges.clear();
    assert!(MeshMapper.to_model(&broken).is_err());
    Ok(())
}

#[test]
fn oversized_vff_entry_is_rejected_before_decompression() -> Result<()> {
    let mut bytes = openskp::zip::write_zip(&[("model.dat", b"test")]);
    check_archive(&bytes)?;
    let directory = bytes
        .windows(4)
        .position(|w| w == b"PK\x01\x02")
        .ok_or_else(|| invalid("Missing ZIP directory"))?;
    bytes[directory + 24..directory + 28].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(check_archive(&bytes).is_err());
    Ok(())
}
