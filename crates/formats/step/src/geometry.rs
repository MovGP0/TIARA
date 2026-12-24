//! Convert Part 21 solids to right-handed millimetre preview geometry.
//! Keep kernel types out of the parts library and retain the original exchange
//! for inspection and export, including models outside the preview subset.
mod check;
mod shell;

use crate::{Exchange, invalid};
use golf_core::{
    mesh::{Tolerance, UvSource, mesh_local},
    part::{Assembly, BodyInstance},
};
use golf_step::StepData;
use std::io;
use tiara_format_ports::ImportMapper;
use tiara_parts::mesh::{Material, Mesh, Surface};

pub struct MeshMapper;

impl ImportMapper<Exchange, Mesh> for MeshMapper {
    type Error = io::Error;

    fn to_model(&self, source: &Exchange) -> io::Result<Mesh> {
        source.validate()?;
        let mut data = StepData::default();
        data.header.clone_from(&source.header);
        for entity in source.sections.iter().flat_map(|s| &s.entities) {
            if data.entities().len() >= 200_000 {
                return Err(invalid("STEP entity limit exceeded"));
            }
            data.insert(entity.clone());
        }
        let faces = check::model(&data)?;
        let read = golf_step_io::read_data(
            &data,
            &golf_step_io::ReadOptions {
                max_length: 100_000.0,
                ..Default::default()
            },
        )
        .map_err(io::Error::other)?;
        if let Some(warning) = read.warnings.first() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                warning.to_string(),
            ));
        }
        if read.report.faces_skipped != 0 || read.report.faces != faces {
            return Err(invalid("Incomplete STEP solid import"));
        }
        let instances = read.assembly.body_instances();
        if instances.is_empty() || instances.len() > 512 {
            return Err(invalid("Empty or excessive STEP solid instance count"));
        }
        let mut remaining = 100_000;
        let surfaces = instances
            .iter()
            .map(|instance| surface(&read.assembly, instance, &mut remaining))
            .collect::<io::Result<_>>()?;
        Ok(Mesh {
            surfaces,
            visible: true,
        })
    }
}

fn surface(
    assembly: &Assembly,
    instance: &BodyInstance,
    remaining: &mut usize,
) -> io::Result<Surface> {
    let leaf = assembly
        .placed_body(instance.key)
        .map_err(io::Error::other)?;
    let part = assembly
        .part(leaf.part)
        .ok_or_else(|| invalid("Missing STEP part"))?;
    // Sample shared edges in part space once per solid. Lowering the same
    // positions onto adjacent surfaces keeps curved trim boundaries joined.
    let body = mesh_local(
        part,
        leaf.owner,
        &Tolerance::new(0.03, 0.35),
        UvSource::Lower,
    )
    .map_err(io::Error::other)?;
    let mesh = &body.mesh;
    *remaining = remaining
        .checked_sub(mesh.triangles.len())
        .ok_or_else(|| invalid("STEP triangle limit exceeded"))?;
    let volume = mesh.signed_volume();
    if !body.failed.is_empty()
        || !body.over_tolerance.is_empty()
        || !body.not_joined.is_empty()
        || !body.issues.is_empty()
        || !mesh.open_edges().is_empty()
        || !volume.is_finite()
        || volume <= 0.0
    {
        return Err(invalid(
            "Cannot tessellate a closed STEP solid within preview tolerance",
        ));
    }
    let pose = instance.world_from_body.raw();
    let mut surface = Surface {
        positions: Vec::new(),
        normals: Vec::new(),
        colors: Vec::new(),
        triangles: Vec::new(),
        solid: true,
        material: Material {
            diffuse: [0.7, 0.74, 0.8],
            specular: [0.2; 3],
            emissive: [0.; 3],
            shininess: 0.3,
            opacity: 1.0,
        },
    };
    let mut painted = false;
    for t in &mesh.triangles {
        let color = assembly
            .instance_face_colour(instance, t.face)
            .map_err(io::Error::other)?;
        painted |= color.is_some();
        let rgba = color.map_or([0.7, 0.74, 0.8, 1.], |c| {
            [c.red, c.green, c.blue, c.alpha.unwrap_or(1.)]
        });
        let first = u32::try_from(surface.positions.len()).map_err(io::Error::other)?;
        // Split corners at seams so a sharp crease or a change of finish
        // does not inherit the neighbouring face's normal or colour.
        for (index, normal) in t.vertices.into_iter().zip(t.normals) {
            let point = pose.rotation * mesh.positions[index as usize] + pose.translation;
            let normal = pose.rotation * normal;
            if !point.is_finite() || !normal.is_finite() || normal.length_squared() == 0.0 {
                return Err(invalid("Invalid STEP triangle geometry"));
            }
            surface.positions.push(point.to_array());
            surface.normals.push(normal.to_array());
            surface.colors.push(rgba);
        }
        surface.triangles.push([first, first + 1, first + 2]);
    }
    if !painted {
        surface.colors.clear();
    }
    Ok(surface)
}
