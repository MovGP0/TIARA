//! Project static `Web3D` geometry into component-local millimetres. The scene
//! remains intact for export. Never chase Inline, texture or script URLs.
use crate::{Node, NodeId, Scene, Value, field, invalid, lookup, validate};
use glam::{DAffine3, DQuat, DVec3};
use std::io;
use tiara_format_ports::ImportMapper;
use tiara_parts::mesh::{Material, Mesh, Surface};

mod faces;
mod primitives;
#[cfg(test)]
mod tests;
mod triangulate;

/// Select the length convention at the call site. A standalone `Web3D`
/// scene uses metres. A VRML part in a `KiCad` library uses legacy units.
#[derive(Clone, Copy)]
pub enum MeshMapper {
    Metres,
    KiCadVrml,
}

impl ImportMapper<Scene, Mesh> for MeshMapper {
    type Error = io::Error;
    fn to_model(&self, scene: &Scene) -> io::Result<Mesh> {
        validate(scene)?;
        let mut builder = Builder {
            scene,
            surfaces: vec![],
            remaining_visits: 32_768,
            remaining_vertices: 300_000,
            polygon_work: 8_000_000,
        };
        let mut factor = match self {
            Self::Metres => 1000.,
            Self::KiCadVrml => 2.54,
        };
        for id in scene.contexts[0].root_nodes.iter().flatten() {
            // The KiCad reader disables legacy conversion on encountering
            // a non-unit root scale, including for subsequent roots.
            if matches!(self, Self::KiCadVrml)
                && scene.type_name(*id) == "Transform"
                && (vector(lookup(scene, *id)?, "scale")? - DVec3::ONE)
                    .abs()
                    .max_element()
                    > 0.001
            {
                factor = 1.;
            }
            builder.visit(*id, DAffine3::from_scale(DVec3::splat(factor)), 0)?;
        }
        if builder.surfaces.is_empty() {
            return Err(invalid("No visible model geometry."));
        }
        Ok(Mesh {
            surfaces: builder.surfaces,
            visible: true,
        })
    }
}

fn vector(node: &Node, name: &str) -> io::Result<DVec3> {
    match field(node, name)? {
        Value::SFVec3f(v) => Ok(v.to_array().into()),
        _ => Err(invalid("Invalid transform vector.")),
    }
}
fn rotation(node: &Node, name: &str) -> io::Result<DQuat> {
    let Value::SFRotation(r) = field(node, name)? else {
        return Err(invalid("Invalid model rotation."));
    };
    let q = r.quaternion();
    Ok(DQuat::from_xyzw(q.x, q.y, q.z, q.w))
}
fn transform(node: &Node) -> io::Result<DAffine3> {
    let center = vector(node, "center")?;
    let axes = rotation(node, "scaleOrientation")?;
    let scale = vector(node, "scale")?;
    if scale.min_element() <= 0. {
        return Err(invalid("Expected positive Web3D scale."));
    }
    // Web3D Transform order is T C R SR S SR^-1 C^-1.
    Ok(DAffine3::from_scale_rotation_translation(
        scale,
        rotation(node, "rotation")? * axes,
        vector(node, "translation")? + center,
    ) * DAffine3::from_quat(axes.conjugate())
        * DAffine3::from_translation(-center))
}
fn child(node: &Node, name: &str) -> io::Result<Option<NodeId>> {
    match field(node, name)? {
        Value::SFNode(id) => Ok(*id),
        _ => Err(invalid("Invalid shape child.")),
    }
}
fn scalar(node: &Node, name: &str) -> io::Result<f64> {
    match field(node, name)? {
        Value::SFFloat(x) => Ok(*x),
        _ => Err(invalid("Invalid scalar field.")),
    }
}
fn material(scene: &Scene, shape: &Node) -> io::Result<Material> {
    let default = Material {
        diffuse: [0.8; 3],
        specular: [0.; 3],
        emissive: [0.; 3],
        shininess: 0.2,
        opacity: 1.,
    };
    let Some(appearance) = child(shape, "appearance")? else {
        return Ok(default);
    };
    let node = lookup(scene, appearance)?;
    if child(node, "texture")?.is_some() {
        return Err(invalid("Textured models are not supported in preview."));
    }
    let Some(id) = child(node, "material")? else {
        return Ok(default);
    };
    if scene.type_name(id) != "Material" {
        return Err(invalid("Unsupported Web3D material."));
    }
    let node = lookup(scene, id)?;
    let color = |name| match field(node, name)? {
        Value::SFColor(v) => Ok([v.r(), v.g(), v.b()]),
        _ => Err(invalid("Invalid material colour.")),
    };
    Ok(Material {
        diffuse: color("diffuseColor")?,
        specular: color("specularColor")?,
        emissive: color("emissiveColor")?,
        shininess: scalar(node, "shininess")?,
        opacity: 1. - scalar(node, "transparency")?,
    })
}

struct Builder<'a> {
    scene: &'a Scene,
    surfaces: Vec<Surface>,
    remaining_visits: usize,
    remaining_vertices: usize,
    polygon_work: usize,
}
impl Builder<'_> {
    fn visit(&mut self, id: NodeId, mut world: DAffine3, depth: u8) -> io::Result<()> {
        if depth > 64 || self.remaining_visits == 0 {
            return Err(invalid("Too many model instances or levels."));
        }
        self.remaining_visits -= 1;
        let scene = self.scene;
        let node = lookup(scene, id)?;
        let kind = scene.type_name(id);
        match kind.as_str() {
            "WorldInfo" | "Background" | "NavigationInfo" | "Viewpoint" | "DirectionalLight"
            | "PointLight" | "SpotLight" => {}
            "Transform" | "Group" | "Switch" => {
                if kind == "Transform" {
                    world *= transform(node)?;
                }
                let Value::MFNode(children) =
                    field(node, "children").or_else(|_| field(node, "choice"))?
                else {
                    return Err(invalid("Invalid model children."));
                };
                if kind == "Switch" {
                    let Value::SFInt32(choice) = field(node, "whichChoice")? else {
                        return Err(invalid("Invalid switch."));
                    };
                    if let Ok(index) = usize::try_from(*choice)
                        && let Some(Some(chosen)) = children.get(index)
                    {
                        self.visit(*chosen, world, depth + 1)?;
                    }
                } else {
                    if children.len() > self.remaining_visits {
                        return Err(invalid("Too many model instances or levels."));
                    }
                    self.remaining_visits -= children.iter().filter(|id| id.is_none()).count();
                    for &c in children.iter().flatten() {
                        self.visit(c, world, depth + 1)?;
                    }
                }
            }
            "Shape" => {
                let Some(geometry) = child(node, "geometry")? else {
                    return Ok(());
                };
                if self.surfaces.len() >= 4096 {
                    return Err(invalid("Too many surfaces for preview."));
                }
                let geometry_type = scene.type_name(geometry);
                let geo = lookup(scene, geometry)?;
                let material = material(scene, node)?;
                let surface = match geometry_type.as_str() {
                    "IndexedFaceSet" => faces::indexed(
                        scene,
                        geo,
                        material,
                        &mut self.remaining_vertices,
                        &mut self.polygon_work,
                    )?,
                    "Cylinder" | "Cone" | "Sphere" => {
                        let Some(shape) = primitives::curved(
                            &geometry_type,
                            geo,
                            material,
                            &mut self.remaining_vertices,
                        )?
                        else {
                            return Ok(());
                        };
                        shape
                    }
                    "Box" => faces::box_surface(
                        vector(geo, "size")?,
                        faces::boolean(geo, "solid")?,
                        material,
                        &mut self.remaining_vertices,
                    )?,
                    _ => {
                        return Err(io::Error::other(format!(
                            "Unsupported geometry: {geometry_type}"
                        )));
                    }
                };
                self.surfaces.push(surface.transformed(world)?);
            }
            _ => return Err(io::Error::other(format!("Unsupported model node: {kind}"))),
        }
        Ok(())
    }
}
