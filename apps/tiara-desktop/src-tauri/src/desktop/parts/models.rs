//! Map a single local model to a small, format-independent inspection result.
//! The browser supplies indices only. Inline, texture and document references
//! inside the selected model are never followed.
use super::{Asset, Catalogue, files};
use crate::desktop::library_files::read;
use serde::Serialize;
use std::path::{Path, PathBuf};
use tiara_format_ports::{Import, ImportMapper};
use tiara_format_step::{Exchange, Step};
use tiara_format_vrml::Vrml;
use tiara_format_x3d::X3d;
use tiara_parts::{Model3d, mesh::Mesh};
use tiara_scene::{MeshMapper, NodeId, Scene, Value};

pub(super) const MAX_BYTES: usize = 32 * 1024 * 1024;
type Reader = fn(&[u8]) -> std::io::Result<Counts>;
type Counts = Vec<(&'static str, usize)>;

#[derive(Debug, Serialize)]
pub struct Inspection {
    pub(super) format: &'static str,
    pub(super) bytes: usize,
    pub(super) counts: Counts,
}

impl Catalogue {
    pub(super) fn model(&self, footprint: usize, model: usize) -> Result<&Model3d, String> {
        let item = self.item(footprint)?;
        let Asset::Footprint(package) = &item.asset else {
            return Err("Select a footprint.".into());
        };
        package
            .models
            .get(model)
            .ok_or_else(|| "Select a model on this footprint.".into())
    }

    pub(super) fn model_path(&self, footprint: usize, model: usize) -> Result<PathBuf, String> {
        let reference = self.model(footprint, model)?;
        files::resolve(
            &self.item(footprint)?.root,
            &reference.path,
            &self.variables,
        )
    }
}

fn extension(path: &Path) -> String {
    path.extension()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase()
}

pub(super) fn preview(path: &Path, placement: &Model3d) -> Result<Mesh, String> {
    let ext = extension(path);
    let mesh = if tiara_format_step::FORMAT.extensions.contains(&ext.as_str()) {
        Step.import(&read(path, MAX_BYTES)?)
            .and_then(|file| tiara_format_step::MeshMapper.to_model(&file))
    } else if tiara_format_vrml::FORMAT.extensions.contains(&ext.as_str()) {
        Vrml.import(&read(path, MAX_BYTES)?)
            .and_then(|scene| MeshMapper::KiCadVrml.to_model(&scene))
    } else if tiara_format_x3d::FORMAT.extensions.contains(&ext.as_str()) {
        X3d.import(&read(path, MAX_BYTES)?)
            .and_then(|scene| MeshMapper::Metres.to_model(&scene))
    } else {
        return Err("Geometry preview supports STEP, VRML and X3D files.".into());
    };
    mesh.and_then(|mesh| placement.place_mesh(mesh))
        .map_err(|why| {
            format!(
                "Preview unavailable. {}",
                why.to_string().chars().take(240).collect::<String>()
            )
        })
}

pub(super) fn inspect(path: &Path) -> Result<Inspection, String> {
    let ext = extension(path);
    let (format, decode): (&str, Reader) =
        if tiara_format_step::FORMAT.extensions.contains(&ext.as_str()) {
            ("STEP", |data| {
                Step.import(data).map(|file| step_counts(&file))
            })
        } else if tiara_format_vrml::FORMAT.extensions.contains(&ext.as_str()) {
            ("VRML", |data| scene_counts(&Vrml.import(data)?))
        } else if tiara_format_x3d::FORMAT.extensions.contains(&ext.as_str()) {
            ("X3D", |data| scene_counts(&X3d.import(data)?))
        } else {
            return Err("Select a STEP, VRML or X3D model.".into());
        };
    let data = read(path, MAX_BYTES)?;
    let counts = decode(&data).map_err(|why| {
        format!(
            "{format} inspection failed. {}",
            why.to_string().chars().take(240).collect::<String>()
        )
    })?;
    Ok(Inspection {
        format,
        bytes: data.len(),
        counts,
    })
}

fn step_counts(file: &Exchange) -> Counts {
    let mut entities = 0;
    let mut points = 0;
    let mut faces = 0;
    let mut solids = 0;
    let mut assemblies = 0;
    let mut triangulated = 0;
    for entity in file.sections.iter().flat_map(|s| &s.entities) {
        entities += 1;
        for record in &entity.records {
            match record.name.as_str() {
                "CARTESIAN_POINT" => points += 1,
                "ADVANCED_FACE" => faces += 1,
                "MANIFOLD_SOLID_BREP" => solids += 1,
                "NEXT_ASSEMBLY_USAGE_OCCURRENCE" => assemblies += 1,
                "TRIANGULATED_FACE_SET" => triangulated += 1,
                _ => {}
            }
        }
    }
    vec![
        ("Data sections", file.sections.len()),
        ("Entities", entities),
        ("Assembly occurrences", assemblies),
        ("Manifold solid B-reps", solids),
        ("Advanced faces", faces),
        ("Triangulated face sets", triangulated),
        ("Cartesian points", points),
    ]
}

// Count stored nodes, not expanded instances. Repeated USEs and shared
// coordinates must not inflate the amount of geometry in the model.
fn scene_counts(scene: &Scene) -> std::io::Result<Counts> {
    let (
        mut shapes,
        mut materials,
        mut transforms,
        mut faces,
        mut points,
        mut inline,
        mut textures,
    ) = (0, 0, 0, 0, 0, 0, 0);
    for (index, node) in scene.nodes.iter().enumerate() {
        let id = NodeId::try_from(index).map_err(std::io::Error::other)?;
        match scene.type_name(id).as_str() {
            "Shape" => shapes += 1,
            "Transform" => transforms += 1,
            "Material" | "TwoSidedMaterial" | "PhysicalMaterial" => materials += 1,
            "Inline" => inline += 1,
            "ImageTexture" => textures += 1,
            "IndexedFaceSet" => {
                for field in &node.fields {
                    if field.name == "coordIndex"
                        && let Value::MFInt32(indices) = &field.value
                    {
                        faces += indices
                            .split(|&v| v == -1)
                            .filter(|face| !face.is_empty())
                            .count();
                    }
                }
            }
            "Coordinate" | "CoordinateDouble" => {
                for field in &node.fields {
                    if field.name == "point" {
                        points += match &field.value {
                            Value::MFVec3f(v) => v.len() / 3,
                            Value::MFVec3d(v) => v.len() / 3,
                            _ => 0,
                        };
                    }
                }
            }
            _ => {}
        }
    }
    Ok(vec![
        ("Distinct nodes", scene.nodes.len()),
        ("Shapes", shapes),
        ("Transforms", transforms),
        ("Materials", materials),
        ("Indexed faces", faces),
        ("Coordinate points", points),
        ("Inline nodes", inline),
        ("Image textures", textures),
    ])
}
