//! Shared `Web3D` scene graph, field serialization and component placement.
//! No adapter opens files referenced from a scene.
#![forbid(unsafe_code)]
use std::io;
pub use x3d::vrml97::fields::{FieldValue as Value, NodeId};
use x3d::vrml97::fields::{Generator, Style};
use x3d::vrml97::scene::NodeKind;
pub use x3d::vrml97::scene::{Field, Node};
pub use x3d::{self, Scene};

mod mesh;
mod placement;
pub use mesh::MeshMapper;
pub use placement::Placements;

fn invalid(s: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, s)
}

/// Render one non-node value at round-trip precision, including string escapes.
#[must_use]
pub fn lexical(value: &Value) -> String {
    let mut g = Generator::new(Style::Tidy);
    g.precision = 9;
    g.double_precision = 17;
    value.to_vrml_stream(&mut g);
    g.string
}

/// # Errors
/// Return an error for an invalid index instead of indexing the node arena.
pub fn lookup(scene: &Scene, id: NodeId) -> io::Result<&Node> {
    scene
        .nodes
        .get(id as usize)
        .ok_or_else(|| invalid("Invalid scene node id"))
}

/// # Errors
/// Checks the static scene subset before conversion. Unresolved USE references,
/// discarded input, scripts, routes and custom prototypes are not representable.
pub fn validate(scene: &Scene) -> io::Result<()> {
    if let Some(warning) = scene.warnings.first() {
        return Err(io::Error::other(warning.clone()));
    }
    if scene.contexts.len() != 1
        || !scene.contexts[0].routes.is_empty()
        || !scene.protos.is_empty()
        || !scene.externprotos.is_empty()
    {
        return Err(invalid(
            "Expected a static scene without prototypes or routes",
        ));
    }
    let mut seen = vec![0; scene.nodes.len()];
    for id in scene.contexts[0].root_nodes.iter().flatten() {
        visit(scene, *id, &mut seen, 0)?;
    }
    Ok(())
}

fn visit(scene: &Scene, id: NodeId, seen: &mut [u8], depth: u8) -> io::Result<()> {
    if depth > 64 {
        return Err(invalid("Scene nesting exceeds 64 levels"));
    }
    let node = lookup(scene, id)?;
    let index = id as usize;
    match seen[index] {
        1 => return Err(invalid("Cyclic scene graph")),
        2 => return Ok(()),
        _ => seen[index] = 1,
    }
    let NodeKind::Builtin(i) = node.kind else {
        return Err(invalid("Unresolved or custom scene node"));
    };
    if i >= scene.table.types.len()
        || !node.user_fields.is_empty()
        || scene.type_name(id) == "Script"
    {
        return Err(invalid("Unsupported scene node"));
    }
    for field in &node.fields {
        match &field.value {
            Value::SFNode(Some(child)) => visit(scene, *child, seen, depth + 1)?,
            Value::MFNode(children) => {
                for child in children.iter().flatten() {
                    visit(scene, *child, seen, depth + 1)?;
                }
            }
            Value::MFVec3f(v) if v.len() % 3 != 0 || v.iter().any(|n| !n.is_finite()) => {
                return Err(invalid("Invalid scene coordinates"));
            }
            Value::SFVec3f(v) if !v.to_array().iter().all(|n| n.is_finite()) => {
                return Err(invalid("Invalid vector"));
            }
            Value::SFRotation(v) if !v.raw().iter().all(|n| n.is_finite()) => {
                return Err(invalid("Invalid rotation"));
            }
            Value::SFFloat(v) | Value::SFDouble(v) if !v.is_finite() => {
                return Err(invalid("Invalid scalar"));
            }
            _ => {}
        }
    }
    if scene.type_name(id) == "IndexedFaceSet" {
        validate_faces(scene, node)?;
    }
    seen[index] = 2;
    Ok(())
}

fn field<'a>(node: &'a Node, name: &str) -> io::Result<&'a Value> {
    node.fields
        .iter()
        .find(|f| f.name == name)
        .map(|f| &f.value)
        .ok_or_else(|| invalid("Missing node field"))
}

fn validate_faces(scene: &Scene, node: &Node) -> io::Result<()> {
    let Value::MFInt32(indices) = field(node, "coordIndex")? else {
        return Err(invalid("Expected face indices"));
    };
    if indices.is_empty() {
        return Ok(());
    }
    let Value::SFNode(Some(id)) = field(node, "coord")? else {
        return Err(invalid("Missing face coordinates"));
    };
    let count = match field(lookup(scene, *id)?, "point")? {
        Value::MFVec3f(v) => v.len() / 3,
        Value::MFVec3d(v) => v.len() / 3,
        _ => return Err(invalid("Expected 3D coordinates")),
    };
    let mut vertices = 0;
    for &index in indices {
        if index == -1 {
            if vertices < 3 {
                return Err(invalid("Degenerate indexed face"));
            }
            vertices = 0;
        } else {
            let i = usize::try_from(index).map_err(|_| invalid("Negative coordinate index"))?;
            if i >= count {
                return Err(invalid("Coordinate index out of bounds"));
            }
            vertices += 1;
        }
    }
    if matches!(vertices, 1 | 2) {
        return Err(invalid("Incomplete indexed face"));
    }
    Ok(())
}

/// Iterate authored fields, including explicitly written defaults and edits.
/// # Errors
/// Returns an error if the node is not present in the validated scene.
pub fn authored(scene: &Scene, id: NodeId) -> io::Result<impl Iterator<Item = &Field>> {
    Ok(lookup(scene, id)?
        .fields
        .iter()
        .enumerate()
        .filter_map(move |(i, f)| {
            (f.is_initializable()
                && (f.modified
                    || !scene.is_default_value(id, x3d::vrml97::scene::FieldLoc::Pre(i))))
            .then_some(f)
        }))
}
