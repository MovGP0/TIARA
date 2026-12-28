//! Inspect a selected local or footprint-embedded model without extracting it.
//! The browser supplies indices only. Inline, texture and document references
//! inside the selected model are never followed.
use super::{Asset, Catalogue, files};
use crate::desktop::library_files::read;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tiara_format_kicad_embedded::{Resource, is_embedded};
use tiara_format_ports::{Import, ImportMapper};
use tiara_format_skp::Skp;
use tiara_format_step::{Exchange, Step};
use tiara_format_stl::Stl;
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

    pub(super) fn model_path(&self, footprint: usize, model: usize) -> Result<ModelPath, String> {
        let reference = &self.model(footprint, model)?.path;
        self.resolve_model(footprint, &self.item(footprint)?.resources, reference)
    }

    pub(super) fn resolve_model(
        &self,
        footprint: usize,
        files: &Arc<[Resource]>,
        reference: &str,
    ) -> Result<ModelPath, String> {
        if is_embedded(reference) {
            let index = super::resources::find(files, reference, "model")?;
            Ok(ModelPath::Embedded(Arc::clone(files), index))
        } else {
            files::resolve(&self.item(footprint)?.root, reference, &self.variables)
                .map(ModelPath::Local)
        }
    }
}

/// Keep the selected footprint's resource table alive across the worker handoff.
/// An embedded name is only used to select a decoder, never to open a file.
pub(super) enum ModelPath {
    Local(PathBuf),
    Embedded(Arc<[Resource]>, usize),
}

impl ModelPath {
    fn extension(&self) -> String {
        let path = match self {
            Self::Local(path) => path.as_path(),
            Self::Embedded(resources, index) => Path::new(&resources[*index].name),
        };
        path.extension()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase()
    }

    fn read(&self) -> Result<Vec<u8>, String> {
        match self {
            Self::Local(path) => read(path, MAX_BYTES),
            Self::Embedded(resources, index) => {
                let resource = &resources[*index];
                let data = resource.decode().map_err(|why| {
                    format!("Cannot decode embedded model “{}”. {why}", resource.name)
                })?;
                if data.len() > MAX_BYTES {
                    return Err(format!(
                        "Embedded model “{}” exceeds the {} MiB limit.",
                        resource.name,
                        MAX_BYTES / (1024 * 1024)
                    ));
                }
                Ok(data)
            }
        }
    }
}

pub(super) const EXTENSIONS: &[&str] = &["step", "stp", "wrl", "vrml", "x3d", "skp", "stl"];

pub(super) fn mesh(ext: &str, data: &[u8]) -> std::io::Result<Mesh> {
    match ext {
        "step" | "stp" => tiara_format_step::MeshMapper.to_model(&Step.import(data)?),
        "wrl" | "vrml" => MeshMapper::KiCadVrml.to_model(&Vrml.import(data)?),
        "x3d" => MeshMapper::Metres.to_model(&X3d.import(data)?),
        "skp" => tiara_format_skp::MeshMapper.to_model(&Skp.import(data)?),
        "stl" => tiara_format_stl::MeshMapper.to_model(&Stl.import(data)?),
        _ => Err(std::io::Error::other("Unsupported 3D model format.")),
    }
}

fn mesh_counts(mesh: &Mesh) -> Counts {
    vec![
        ("Surfaces", mesh.surfaces.len()),
        (
            "Vertices",
            mesh.surfaces.iter().map(|s| s.positions.len()).sum(),
        ),
        (
            "Triangles",
            mesh.surfaces.iter().map(|s| s.triangles.len()).sum(),
        ),
    ]
}

pub(super) fn preview(path: &ModelPath, placement: &Model3d) -> Result<Mesh, String> {
    let ext = path.extension();
    if !EXTENSIONS.contains(&ext.as_str()) {
        return Err("Select a STEP, VRML, X3D, STL or SketchUp model.".into());
    }
    mesh(&ext, &path.read()?)
        .and_then(|mesh| placement.place_mesh(mesh))
        .map_err(|why| {
            format!(
                "Preview unavailable. {}",
                why.to_string().chars().take(240).collect::<String>()
            )
        })
}

pub(super) fn inspect(path: &ModelPath) -> Result<Inspection, String> {
    let ext = path.extension();
    let (format, decode): (&str, Reader) =
        if tiara_format_step::FORMAT.extensions.contains(&ext.as_str()) {
            ("STEP", |data| {
                Step.import(data).map(|file| step_counts(&file))
            })
        } else if tiara_format_vrml::FORMAT.extensions.contains(&ext.as_str()) {
            ("VRML", |data| scene_counts(&Vrml.import(data)?))
        } else if tiara_format_x3d::FORMAT.extensions.contains(&ext.as_str()) {
            ("X3D", |data| scene_counts(&X3d.import(data)?))
        } else if ext == "stl" {
            ("STL", |data| Ok(mesh_counts(&mesh("stl", data)?)))
        } else if ext == "skp" {
            ("SketchUp", |data| Ok(mesh_counts(&mesh("skp", data)?)))
        } else {
            return Err("Select a STEP, VRML, X3D, STL or SketchUp model.".into());
        };
    let data = path.read()?;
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
