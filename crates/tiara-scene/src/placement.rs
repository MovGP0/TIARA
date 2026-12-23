use super::{NodeId, Scene, Value, field, invalid, lookup, validate};
use std::io;
use tiara_format_ports::{ExportMapper, ImportMapper};
use tiara_parts::Model3d;
use x3d::vrml97::fields::math::{Rotation4, Vector3};

/// Inline component placements. XYZ Euler angles in degrees are converted
/// to an axis-angle in radians. A disabled Switch hides an entire placement.
pub struct Placements;

fn create(scene: &mut Scene, name: &str) -> io::Result<NodeId> {
    scene
        .create_node(0, name)
        .ok_or_else(|| invalid("Unsupported placement node"))
}

fn assign(scene: &mut Scene, id: NodeId, name: &str, value: Value) -> io::Result<()> {
    let key = scene
        .get_field(id, name)
        .ok_or_else(|| invalid("Unsupported placement field"))?;
    let item = scene.field_mut(id, key);
    item.value = value;
    item.modified = true;
    Ok(())
}

fn place(scene: &mut Scene, model: &Model3d) -> io::Result<NodeId> {
    if model.path.is_empty()
        || model.path.chars().any(char::is_control)
        || model.opacity.to_bits() != 1.0_f64.to_bits()
    {
        return Err(invalid(
            "Inline requires a path and cannot override opacity",
        ));
    }
    if model.scale.iter().any(|&v| v <= 0.) || !model.rotation_deg.iter().all(|n| n.is_finite()) {
        return Err(invalid("Invalid model placement"));
    }
    let leaf = create(scene, "Inline")?;
    assign(
        scene,
        leaf,
        "url",
        Value::MFString(vec![model.path.clone()]),
    )?;
    let id = create(scene, "Transform")?;
    let [x, y, z] = model.offset_mm.map(|v| v / 1000.);
    assign(
        scene,
        id,
        "translation",
        Value::SFVec3f(Vector3::new(x, y, z)),
    )?;
    let [x, y, z] = model.scale;
    assign(scene, id, "scale", Value::SFVec3f(Vector3::new(x, y, z)))?;
    let [x, y, z] = model.rotation_deg.map(f64::to_radians);
    let mut r = Rotation4::default();
    r.set_euler(x, y, z);
    assign(scene, id, "rotation", Value::SFRotation(r))?;
    assign(scene, id, "children", Value::MFNode(vec![Some(leaf)]))?;
    if model.visible {
        return Ok(id);
    }
    let switch = create(scene, "Switch")?;
    assign(scene, switch, "whichChoice", Value::SFInt32(-1))?;
    assign(scene, switch, "children", Value::MFNode(vec![Some(id)]))?;
    Ok(switch)
}

impl ExportMapper<[Model3d], Scene> for Placements {
    type Error = io::Error;
    fn to_record(&self, models: &[Model3d]) -> io::Result<Scene> {
        let mut scene = Scene::new("");
        scene.profile = Some("Full".into());
        for model in models {
            let root = place(&mut scene, model)?;
            scene.contexts[0].root_nodes.push(Some(root));
        }
        validate(&scene)?;
        Ok(scene)
    }
}

fn euler(rotation: &Rotation4) -> [f64; 3] {
    let q = rotation.quaternion();
    let diagonal = |a: f64, b: f64| (-2.0_f64).mul_add(a.mul_add(a, b * b), 1.);
    let sin_y = (2. * q.w.mul_add(q.y, q.x * q.z)).clamp(-1., 1.);
    let (roll, yaw) = if sin_y.abs() > 1. - 1e-12 {
        // At gimbal lock, choose the equivalent orientation with Z = 0.
        (
            (2. * q.w.mul_add(q.x, q.y * q.z)).atan2(diagonal(q.x, q.z)),
            0.,
        )
    } else {
        (
            (2. * q.w.mul_add(q.x, -q.y * q.z)).atan2(diagonal(q.x, q.y)),
            (2. * q.w.mul_add(q.z, -q.x * q.y)).atan2(diagonal(q.y, q.z)),
        )
    };
    [roll, sin_y.asin(), yaw].map(f64::to_degrees)
}

fn only_child(scene: &Scene, id: NodeId) -> io::Result<NodeId> {
    let node = lookup(scene, id)?;
    let value = field(node, "children").or_else(|_| field(node, "choice"))?;
    if let Value::MFNode(children) = value
        && let [Some(child)] = children.as_slice()
    {
        return Ok(*child);
    }
    Err(invalid("Expected exactly one component child"))
}

fn placement(scene: &Scene, mut id: NodeId) -> io::Result<Model3d> {
    let mut model = Model3d {
        path: String::new(),
        offset_mm: [0.; 3],
        scale: [1.; 3],
        rotation_deg: [0.; 3],
        opacity: 1.,
        visible: true,
    };
    if scene.type_name(id) == "Switch" {
        model.visible = match field(lookup(scene, id)?, "whichChoice")? {
            Value::SFInt32(-1) => false,
            Value::SFInt32(0) => true,
            _ => return Err(invalid("Unsupported placement choice")),
        };
        id = only_child(scene, id)?;
    }
    if scene.type_name(id) == "Transform" {
        let node = lookup(scene, id)?;
        let Value::SFVec3f(offset) = field(node, "translation")? else {
            return Err(invalid("Invalid translation"));
        };
        let Value::SFVec3f(scale) = field(node, "scale")? else {
            return Err(invalid("Invalid scale"));
        };
        let Value::SFRotation(rotation) = field(node, "rotation")? else {
            return Err(invalid("Invalid rotation"));
        };
        if !matches!(field(node,"center")?,Value::SFVec3f(v) if v.to_array().iter().all(|n| n.abs()<=0.))
            || !matches!(field(node,"scaleOrientation")?,Value::SFRotation(r) if *r==Rotation4::default())
        {
            return Err(invalid("Cannot represent a pivot or oriented scale"));
        }
        model.offset_mm = offset.to_array().map(|n| n * 1000.);
        model.scale = scale.to_array();
        if model.scale.iter().any(|&v| v <= 0.) || !model.offset_mm.iter().all(|n| n.is_finite()) {
            return Err(invalid("Unrepresentable placement"));
        }
        model.rotation_deg = euler(rotation);
        id = only_child(scene, id)?;
    }
    if scene.type_name(id) != "Inline" {
        return Err(invalid("Expected an external model reference"));
    }
    let inline = lookup(scene, id)?;
    if matches!(field(inline, "load"), Ok(Value::SFBool(false))) {
        return Err(invalid("Inline loading disabled"));
    }
    let Value::MFString(urls) = field(inline, "url")? else {
        return Err(invalid("Missing Inline URL"));
    };
    let [url] = urls.as_slice() else {
        return Err(invalid("Expected a single Inline URL"));
    };
    if url.is_empty() || url.chars().any(char::is_control) {
        return Err(invalid("Invalid Inline URL"));
    }
    model.path.clone_from(url);
    Ok(model)
}

impl ImportMapper<Scene, Vec<Model3d>> for Placements {
    type Error = io::Error;
    fn to_model(&self, scene: &Scene) -> io::Result<Vec<Model3d>> {
        validate(scene)?;
        scene.contexts[0]
            .root_nodes
            .iter()
            .map(|id| placement(scene, id.ok_or_else(|| invalid("Empty placement"))?))
            .collect()
    }
}
