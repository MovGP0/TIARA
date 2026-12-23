use super::{Document, Element, Scene, Value, X3d, invalid};
use std::collections::{BTreeMap, BTreeSet};
use std::io;
use tiara_format_ports::{ExportMapper, ImportMapper};
use tiara_scene::{NodeId, authored, lexical, lookup, validate, x3d};
use x3d::vrml97::{
    Parser,
    fields::{FieldType, value::escape},
};

fn attribute(v: &Value) -> String {
    match v {
        Value::SFString(text) => text.clone(),
        Value::MFString(texts) => texts
            .iter()
            .map(|s| format!("\"{}\"", escape(s)))
            .collect::<Vec<_>>()
            .join(" "),
        _ => lexical(v)
            .trim()
            .trim_start_matches('[')
            .trim_end_matches(']')
            .replace(',', " ")
            .split_ascii_whitespace()
            .map(|w| match w {
                "TRUE" => "true",
                "FALSE" => "false",
                _ => w,
            })
            .collect::<Vec<_>>()
            .join(" "),
    }
}

fn strings(s: &str) -> io::Result<Value> {
    let mut chars = s.chars();
    let mut list = Vec::new();
    while let Some(c) = chars.find(|c| !c.is_whitespace() && *c != ',') {
        if c != '"' {
            return Err(invalid("Expected a quoted X3D string"));
        }
        let mut item = String::new();
        loop {
            match chars.next() {
                Some('"') => break,
                Some('\\') => item.push(
                    chars
                        .next()
                        .ok_or_else(|| invalid("Invalid string escape"))?,
                ),
                Some(c) => item.push(c),
                None => return Err(invalid("Unterminated X3D string")),
            }
        }
        list.push(item);
    }
    Ok(Value::MFString(list))
}

fn decode_value(ty: FieldType, text: &str) -> io::Result<Value> {
    match ty {
        FieldType::SFString => return Ok(Value::SFString(text.into())),
        FieldType::MFString => return strings(text),
        FieldType::SFNode | FieldType::MFNode | FieldType::SFImage | FieldType::MFImage => {
            return Err(invalid("Unsupported X3D attribute type"));
        }
        _ => {}
    }
    let tokens: Vec<_> = text
        .split(|ch: char| ch.is_whitespace() || ch == ',')
        .filter(|w| !w.is_empty())
        .collect();
    let name = ty.name();
    let components = match &name[2..] {
        "Vec2f" | "Vec2d" => 2,
        "Color" | "Vec3f" | "Vec3d" => 3,
        "ColorRGBA" | "Rotation" | "Vec4f" | "Vec4d" | "Quaternion" => 4,
        "Matrix3d" | "Matrix3f" => 9,
        "Matrix4d" | "Matrix4f" => 16,
        _ => 1,
    };
    if !tokens.len().is_multiple_of(components) || (!ty.is_multi() && tokens.len() != components) {
        return Err(invalid("Wrong number of X3D field components"));
    }
    let mut items = Vec::new();
    for token in tokens {
        let item = match ty {
            FieldType::SFBool | FieldType::MFBool => match token {
                "true" | "1" | "TRUE" => "TRUE",
                "false" | "0" | "FALSE" => "FALSE",
                _ => return Err(invalid("Invalid X3D boolean")),
            },
            FieldType::SFInt32 | FieldType::MFInt32 if token.parse::<i32>().is_err() => {
                return Err(invalid("Invalid X3D integer"));
            }
            _ if !token.parse::<f64>().is_ok_and(f64::is_finite) => {
                return Err(invalid("Invalid X3D number"));
            }
            _ => token,
        };
        items.push(item);
    }
    let mut s = items.join(" ");
    if ty.is_multi() {
        s = format!("[{s}]");
    }
    Parser::parse_field_value(ty, &s).map_err(|e| io::Error::other(e.to_string()))
}

fn attach(scene: &mut Scene, parent: NodeId, child: NodeId, item: &Element) -> io::Result<()> {
    let ty = x3d::node(&item.name).ok_or_else(|| invalid("Unknown X3D child"))?;
    let key = item
        .attribute("containerField")
        .unwrap_or_else(|| ty.container_field());
    let loc = scene
        .get_field(parent, key)
        .ok_or_else(|| invalid("Invalid X3D container field"))?;
    let field = scene.field_mut(parent, loc);
    if !field.is_initializable() {
        return Err(invalid("Cannot assign X3D event field"));
    }
    match &mut field.value {
        Value::SFNode(slot) if slot.is_none() => *slot = Some(child),
        Value::MFNode(nodes) => nodes.push(Some(child)),
        _ => return Err(invalid("Invalid or occupied X3D container field")),
    }
    field.modified = true;
    Ok(())
}

fn read_node(
    scene: &mut Scene,
    item: &Element,
    defs: &mut BTreeMap<String, NodeId>,
    depth: u8,
) -> io::Result<NodeId> {
    if depth > 64 {
        return Err(invalid("Excessive X3D scene nesting"));
    }
    if let Some(name) = item.attribute("USE") {
        let id = *defs.get(name).ok_or_else(|| invalid("Unknown X3D USE"))?;
        if scene.type_name(id) != item.name
            || !item.children.is_empty()
            || item
                .attributes
                .iter()
                .any(|(k, _)| !matches!(k.as_str(), "USE" | "containerField"))
        {
            return Err(invalid("Unexpected content on X3D USE"));
        }
        return Ok(id);
    }
    let id = scene
        .create_node(0, &item.name)
        .ok_or_else(|| invalid("Unsupported X3D node"))?;
    for (name, value) in &item.attributes {
        match name.as_str() {
            "containerField" => {}
            "DEF" => {
                if value.is_empty() || defs.insert(value.clone(), id).is_some() {
                    return Err(invalid("Invalid X3D DEF"));
                }
                scene.node_mut(id).name.clone_from(value);
            }
            _ => {
                let loc = scene
                    .get_field(id, name)
                    .ok_or_else(|| invalid("Unknown X3D field"))?;
                let field = scene.field_mut(id, loc);
                if !field.is_initializable() {
                    return Err(invalid("Unexpected X3D event field"));
                }
                field.value = decode_value(field.ty(), value)?;
                field.modified = true;
            }
        }
    }
    for child in &item.children {
        let node = read_node(scene, child, defs, depth + 1)?;
        attach(scene, id, node, child)?;
    }
    Ok(id)
}

impl ImportMapper<Document, Scene> for X3d {
    type Error = io::Error;
    fn to_model(&self, doc: &Document) -> io::Result<Scene> {
        if !matches!(
            doc.version.as_str(),
            "3.0" | "3.1" | "3.2" | "3.3" | "4.0" | "4.1"
        ) || !x3d::profiles().any(|(p, _)| p == doc.profile)
        {
            return Err(invalid("Unsupported X3D version or profile"));
        }
        let mut scene = Scene::new("");
        scene.profile = Some(doc.profile.clone());
        scene.specification_version.clone_from(&doc.version);
        for item in &doc.head {
            let name = item
                .attribute("name")
                .ok_or_else(|| invalid("Unnamed X3D head item"))?
                .to_owned();
            if !item.children.is_empty() || item.attributes.len() != 2 {
                return Err(invalid("Unsupported X3D head fields"));
            }
            match item.name.as_str() {
                "meta" => scene.meta.push((
                    name,
                    item.attribute("content")
                        .ok_or_else(|| invalid("Missing meta content"))?
                        .into(),
                )),
                "component" => {
                    let level = item
                        .attribute("level")
                        .and_then(|s| s.parse::<i32>().ok())
                        .ok_or_else(|| invalid("Invalid component level"))?;
                    if !x3d::components().any(|(k, n)| k == name && (1..=n).contains(&level)) {
                        return Err(invalid("Unsupported component level"));
                    }
                    scene.components.push((name, level));
                }
                _ => return Err(invalid("Unsupported X3D head declaration")),
            }
        }
        let mut defs = BTreeMap::new();
        for item in &doc.roots {
            let id = read_node(&mut scene, item, &mut defs, 0)?;
            scene.contexts[0].root_nodes.push(Some(id));
        }
        validate(&scene)?;
        Ok(scene)
    }
}

fn node(
    scene: &Scene,
    id: NodeId,
    container: Option<&str>,
    seen: &mut BTreeSet<NodeId>,
) -> io::Result<Element> {
    let entry = lookup(scene, id)?;
    let name = scene.type_name(id);
    let mut attributes = Vec::new();
    let mut children = Vec::new();
    let def = x3d::node(&name).ok_or_else(|| invalid("Unsupported X3D node"))?;
    if let Some(key) = container
        && key != def.container_field()
    {
        attributes.push(("containerField".into(), key.into()));
    }
    if seen.insert(id) {
        if !entry.name.is_empty() {
            attributes.push(("DEF".into(), entry.name.clone()));
        }
        for f in authored(scene, id)? {
            let key = match (name.as_str(), f.name.as_str()) {
                ("Switch", "choice") | ("LOD", "level") => "children",
                (_, key) => key,
            };
            match &f.value {
                Value::SFNode(Some(child)) => children.push(node(scene, *child, Some(key), seen)?),
                Value::SFNode(None) => {}
                Value::MFNode(list) => {
                    for child in list {
                        let child = child
                            .ok_or_else(|| invalid("Cannot encode a NULL list member in XML"))?;
                        children.push(node(scene, child, Some(key), seen)?);
                    }
                }
                value => attributes.push((key.into(), attribute(value))),
            }
        }
    } else {
        if entry.name.is_empty() {
            return Err(invalid("Shared X3D nodes need a DEF name"));
        }
        attributes.push(("USE".into(), entry.name.clone()));
    }
    Ok(Element {
        name,
        attributes,
        children,
    })
}

impl ExportMapper<Scene, Document> for X3d {
    type Error = io::Error;
    fn to_record(&self, scene: &Scene) -> io::Result<Document> {
        validate(scene)?;
        let vrml = scene.specification_version == "2.0";
        let mut doc = Document {
            version: if vrml {
                "3.3".into()
            } else {
                scene.specification_version.clone()
            },
            profile: if vrml {
                "Immersive".into()
            } else {
                scene.profile.clone().unwrap_or_else(|| "Full".into())
            },
            head: Vec::new(),
            roots: Vec::new(),
        };
        if !vrml {
            for (name, level) in &scene.components {
                doc.head.push(Element {
                    name: "component".into(),
                    attributes: vec![
                        ("name".into(), name.clone()),
                        ("level".into(), level.to_string()),
                    ],
                    children: vec![],
                });
            }
        }
        for (name, content) in &scene.meta {
            doc.head.push(Element {
                name: "meta".into(),
                attributes: vec![
                    ("name".into(), name.clone()),
                    ("content".into(), content.clone()),
                ],
                children: vec![],
            });
        }
        let mut seen = BTreeSet::new();
        for item in &scene.contexts[0].root_nodes {
            doc.roots.push(node(
                scene,
                item.ok_or_else(|| invalid("Missing X3D root node"))?,
                None,
                &mut seen,
            )?);
        }
        Ok(doc)
    }
}
