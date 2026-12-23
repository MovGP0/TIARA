use crate::invalid;
use roxmltree::{Document, Node as Element};
use std::collections::{BTreeMap, BTreeSet};
use std::io;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Circuit {
    pub id: u64,
    pub name: String,
    pub components: Vec<Component>,
    pub nodes: Vec<Node>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Component {
    pub id: u64,
    pub reference: String,
    pub symbol_id: Option<u64>,
    pub instance_id: Option<String>,
    pub template: Option<String>,
    pub parameters: Vec<String>,
    pub ports: Vec<Port>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Port {
    pub id: u64,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Node {
    pub id: u64,
    pub name: String,
    pub ports: Vec<u64>,
}

pub fn decode(bytes: &[u8]) -> String {
    bytes.iter().copied().map(char::from).collect()
}

pub fn parse(text: &str) -> io::Result<Document<'_>> {
    let doc = Document::parse_with_options(
        text,
        roxmltree::ParsingOptions {
            nodes_limit: 2_000_000,
            ..Default::default()
        },
    )
    .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    if !doc.root_element().has_tag_name("MSMElectronicsWorkbench") {
        return Err(invalid("Expected Multisim XML root"));
    }
    Ok(doc)
}

fn number(item: Element<'_, '_>, field: &str) -> io::Result<u64> {
    item.attribute(field)
        .and_then(|s| s.parse().ok())
        .filter(|&v| v != 0)
        .ok_or_else(|| invalid("Invalid Multisim object ID"))
}

fn string(item: Element<'_, '_>, field: &str) -> io::Result<String> {
    let s = item
        .attribute(field)
        .ok_or_else(|| invalid("Missing Multisim attribute"))?;
    Ok(s.strip_prefix("&ASC").unwrap_or(s).to_owned())
}

fn child<'a>(item: Element<'a, 'a>, tag: &str) -> io::Result<Element<'a, 'a>> {
    let mut matching = item.children().filter(|n| n.has_tag_name(tag));
    let elem = matching
        .next()
        .ok_or_else(|| invalid("Missing Multisim element"))?;
    if matching.next().is_some() {
        return Err(invalid("Duplicate Multisim element"));
    }
    Ok(elem)
}

fn ids(item: Element<'_, '_>, group: &str) -> io::Result<Vec<u64>> {
    child(item, group)?
        .children()
        .filter(Element::is_element)
        .map(|n| {
            if !n.has_tag_name("Item") {
                return Err(invalid("Unsupported Multisim ID list"));
            }
            number(n, "CiID")
        })
        .collect()
}

fn component(
    id: u64,
    item: Element<'_, '_>,
    objects: &mut BTreeMap<u64, Element<'_, '_>>,
) -> io::Result<Component> {
    let mut ports = vec![];
    let mut names = BTreeSet::new();
    for pin_id in ids(item, "Ports")? {
        let port = objects
            .remove(&pin_id)
            .ok_or_else(|| invalid("Missing or repeated Multisim port"))?;
        if !port.has_tag_name("CiPort") || number(port, "Component")? != id {
            return Err(invalid("Incorrect Multisim port owner"));
        }
        let name = string(port, "LocalName")?;
        if name.is_empty() || !names.insert(name.clone()) {
            return Err(invalid("Missing or ambiguous Multisim pin name"));
        }
        ports.push(Port { id: pin_id, name });
    }
    let mut template = None;
    let mut parameters = None;
    for attr in item
        .children()
        .filter(|n| n.has_tag_name("Attributes"))
        .flat_map(|n| n.children().filter(|n| n.has_tag_name("Item")))
        .flat_map(|n| n.children().filter(Element::is_element))
    {
        if attr.has_tag_name("CiaSpiceTmpltExprt")
            && template.replace(string(attr, "String")?).is_some()
        {
            return Err(invalid("Duplicate Multisim template"));
        }
        if attr.has_tag_name("CiaParamList") {
            let values = child(attr, "parameters")?
                .children()
                .filter(|n| n.has_tag_name("Item"))
                .map(|n| string(n, "Value"))
                .collect::<io::Result<Vec<_>>>()?;
            if parameters.replace(values).is_some() {
                return Err(invalid("Duplicate Multisim parameter list"));
            }
        }
    }
    Ok(Component {
        id,
        reference: string(item, "LocalName")?,
        symbol_id: item
            .attribute("SymCompID")
            .map(|_| number(item, "SymCompID"))
            .transpose()?,
        instance_id: item.attribute("InstanceID").map(str::to_owned),
        template,
        parameters: parameters.unwrap_or_default(),
        ports,
    })
}

pub fn circuit(text: &str) -> io::Result<Circuit> {
    let doc = parse(text)?;
    if doc.root_element().attribute("Schema") != Some("67") {
        return Err(invalid("Expected Multisim XML schema 67"));
    }
    let mut objects = BTreeMap::new();
    let mut root_id = None;
    for item in doc.descendants().filter(|n| n.has_tag_name("Item")) {
        let Some(class @ ("CiComponent" | "CiCircuit" | "CiPort" | "CiNode")) =
            item.attribute("Class")
        else {
            continue;
        };
        let id = number(item, "CiID")?;
        if objects.insert(id, child(item, class)?).is_some() {
            return Err(invalid("Duplicate Multisim ID"));
        }
        if class == "CiCircuit" && root_id.replace(id).is_some() {
            return Err(invalid("Hierarchical Multisim circuit"));
        }
    }
    let id = root_id.ok_or_else(|| invalid("Missing Multisim circuit"))?;
    let root = objects
        .remove(&id)
        .ok_or_else(|| invalid("Missing Multisim circuit"))?;
    let mut components = vec![];
    let mut free = BTreeSet::new();
    for key in ids(root, "Components")? {
        let item = objects
            .remove(&key)
            .ok_or_else(|| invalid("Missing or repeated Multisim component"))?;
        if !item.has_tag_name("CiComponent") || number(item, "Circuit")? != id {
            return Err(invalid("Incorrect Multisim component owner"));
        }
        let part = component(key, item, &mut objects)?;
        free.extend(part.ports.iter().map(|p| p.id));
        components.push(part);
    }
    let mut nodes = vec![];
    for key in ids(root, "Nodes")? {
        let item = objects
            .remove(&key)
            .ok_or_else(|| invalid("Missing or repeated Multisim node"))?;
        if !item.has_tag_name("CiNode") || number(item, "Circuit")? != id {
            return Err(invalid("Incorrect Multisim node owner"));
        }
        let ports = ids(item, "Ports")?;
        if ports.iter().any(|p| !free.remove(p)) {
            return Err(invalid("Unknown or multiply connected Multisim port"));
        }
        nodes.push(Node {
            id: key,
            name: string(item, "LocalName")?,
            ports,
        });
    }
    if !objects.is_empty() {
        return Err(invalid("Unlisted Multisim circuit objects"));
    }
    Ok(Circuit {
        id,
        name: string(root, "LocalName")?,
        components,
        nodes,
    })
}
