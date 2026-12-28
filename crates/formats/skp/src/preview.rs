//! Flatten only visible faces of placed components. Native distances are
//! inches, irrespective of display units. Do not fetch external textures.
use super::Document;
use glam::{DAffine3, DMat3, DVec3};
use openskp::{Definition, EntityId, SkpModel, zip::ZipArchive};
use std::collections::{BTreeMap, BTreeSet, btree_map::Entry};
use std::io::{self, Result};
use tiara_format_ports::ImportMapper;
use tiara_parts::mesh::{Material, Mesh, Surface};

mod polygon;
#[cfg(test)]
mod tests;

pub struct MeshMapper;

fn invalid(reason: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, reason)
}

// The VFF reader searches for the first local ZIP header in this window.
// Inspect declared sizes before it inflates model.dat or any auxiliary file.
pub fn check_archive(bytes: &[u8]) -> Result<()> {
    let Some(offset) = bytes.windows(4).take(4096).position(|w| w == b"PK\x03\x04") else {
        return Ok(()); // Classic files have no VFF archive.
    };
    let archive = ZipArchive::new(&bytes[offset..]).map_err(io::Error::other)?;
    if archive.len() > 4096 {
        return Err(invalid("Too many SketchUp archive members"));
    }
    let mut remaining = 64_u64 * 1024 * 1024;
    for index in 0..archive.len() {
        let index = u32::try_from(index).map_err(io::Error::other)?;
        let item = archive.stat(index).map_err(io::Error::other)?;
        remaining = remaining
            .checked_sub(item.uncomp_size)
            .ok_or_else(|| invalid("SketchUp archive expands beyond 64 MiB"))?;
    }
    Ok(())
}

impl ImportMapper<Document, Mesh> for MeshMapper {
    type Error = io::Error;

    fn to_model(&self, source: &Document) -> Result<Mesh> {
        let model = source.model();
        let hidden = model.layers.iter().filter(|l| l.hidden);
        let mut scene = Scene {
            model,
            hidden_names: hidden.clone().map(|l| l.name.as_str()).collect(),
            hidden_ids: hidden.filter_map(|l| l.id).collect(),
            path: BTreeSet::new(),
            surfaces: BTreeMap::new(),
            instances: 4096,
            faces: 120_000,
            triangles: 100_000,
            work: 12_000_000,
        };
        scene.visit(model.root(), DAffine3::from_scale(DVec3::splat(25.4)), None)?;
        if scene.surfaces.is_empty() {
            return Err(invalid("No visible SketchUp faces"));
        }
        Ok(Mesh {
            visible: true,
            surfaces: scene.surfaces.into_values().collect(),
        })
    }
}

struct Scene<'a> {
    model: &'a SkpModel,
    hidden_names: BTreeSet<&'a str>,
    hidden_ids: BTreeSet<EntityId>,
    path: BTreeSet<EntityId>,
    surfaces: BTreeMap<Option<EntityId>, Surface>,
    instances: usize,
    faces: usize,
    triangles: usize,
    work: usize,
}

impl Scene<'_> {
    fn visit(&mut self, def: &Definition, pose: DAffine3, paint: Option<EntityId>) -> Result<()> {
        let det = pose.matrix3.determinant();
        if !pose.is_finite() || !det.is_finite() || det == 0.0 {
            return Err(invalid("Singular or nonfinite SketchUp transform"));
        }
        self.instances = self
            .instances
            .checked_sub(def.instances.len())
            .ok_or_else(|| invalid("SketchUp instance limit exceeded"))?;
        self.faces = self
            .faces
            .checked_sub(def.faces.len())
            .ok_or_else(|| invalid("SketchUp face limit exceeded"))?;
        for face in def.faces.values() {
            if face.hidden
                || self.hidden_names.contains(face.layer.as_str())
                || face
                    .layer_id
                    .is_some_and(|id| self.hidden_ids.contains(&id))
            {
                continue;
            }
            let key = face.material_id.or(paint);
            let count = self.surfaces.len();
            let target = match self.surfaces.entry(key) {
                Entry::Occupied(entry) => entry.into_mut(),
                Entry::Vacant(entry) if count < 512 => entry.insert(surface(self.model, key)?),
                Entry::Vacant(_) => return Err(invalid("SketchUp material limit exceeded")),
            };
            polygon::append(def, face, pose, target, &mut self.triangles, &mut self.work)?;
        }
        for item in &def.instances {
            if item.hidden || self.hidden_names.contains(item.layer.as_str()) {
                continue;
            }
            let id = item
                .ref_idx
                .ok_or_else(|| invalid("Unresolved SketchUp instance"))?;
            let child = self
                .model
                .definitions
                .get(&id)
                .ok_or_else(|| invalid("Missing SketchUp component definition"))?;
            if self.path.len() >= 32 || !self.path.insert(id) {
                return Err(invalid("Cyclic or deeply nested SketchUp definitions"));
            }
            self.visit(
                child,
                pose * placement(&item.matrix)?,
                item.material_id.or(paint),
            )?;
            self.path.remove(&id);
        }
        Ok(())
    }
}

fn placement(values: &[f64]) -> Result<DAffine3> {
    if values.is_empty() {
        return Ok(DAffine3::IDENTITY);
    }
    let matrix: &[f64; 13] = values
        .try_into()
        .map_err(|_| invalid("Malformed SketchUp transform"))?;
    // The affine part is row-major. The thirteenth value is 1/w, which
    // scales the translation as well as the linear part.
    let linear = DMat3::from_cols_slice(matrix).transpose();
    let translation = DVec3::from_slice(&matrix[9..]);
    Ok(DAffine3::from_mat3_translation(
        linear * matrix[12],
        translation * matrix[12],
    ))
}

fn surface(model: &SkpModel, key: Option<EntityId>) -> Result<Surface> {
    let (rgb, opacity) = if let Some(id) = key {
        let material = model
            .material_by_id(id)
            .ok_or_else(|| invalid("Missing SketchUp material"))?;
        let [r, g, b, alpha] = material.color;
        ([r, g, b], f64::from(alpha) / 255.0 * material.transparency)
    } else {
        (model.face_front_color.unwrap_or([190, 195, 205]), 1.0)
    };
    if !(0.0..=1.0).contains(&opacity) {
        return Err(invalid("Invalid SketchUp opacity"));
    }
    Ok(Surface {
        positions: Vec::new(),
        triangles: Vec::new(),
        normals: Vec::new(),
        colors: Vec::new(),
        solid: false,
        material: Material {
            diffuse: rgb.map(|c| f64::from(c) / 255.0),
            specular: [0.2; 3],
            emissive: [0.; 3],
            shininess: 0.3,
            opacity,
        },
    })
}
