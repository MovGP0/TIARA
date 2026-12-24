//! Session data and the single-sheet electrical projection.
//! Net members address placed components and active symbol pins by ID.
//! Blueprint connection names are the pin names TIARA displays.
use super::{RawValue, invalid};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::io;

#[derive(Clone, Debug, PartialEq)]
pub struct Circuit {
    pub components: Vec<Component>,
    pub nets: Vec<Net>,
    pub connectors: Vec<Connector>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Component {
    pub guid: String,
    pub kind: String,
    pub reference: String,
    pub symbol: String,
    pub matrix: Option<Matrix>,
    pub pins: Vec<Pin>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Connector {
    pub guid: String,
    #[serde(deserialize_with = "key")]
    pub component: String,
    pub matrix: Option<Matrix>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Matrix {
    pub a: Option<f64>,
    pub b: Option<f64>,
    pub c: Option<f64>,
    pub d: Option<f64>,
    pub e: Option<f64>,
    pub f: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pin {
    pub name: String,
    pub endpoint: Endpoint,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct Net {
    #[serde(default)]
    pub name: String,
    pub objects: Vec<Endpoint>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub struct Endpoint {
    pub component: String,
    #[serde(deserialize_with = "key")]
    pub pin: String,
}

fn key<'de, D: serde::Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Key {
        Text(String),
        Number(u64),
    }
    match Key::deserialize(d)? {
        Key::Text(s) => Ok(s),
        Key::Number(n) => Ok(n.to_string()),
    }
}

#[derive(Deserialize)]
struct Blueprints {
    components: BTreeMap<String, Blueprint>,
}
#[derive(Deserialize)]
struct Blueprint {
    component: Definition,
}
#[derive(Deserialize)]
struct Definition {
    name: String,
    connections: Vec<Connection>,
    #[serde(rename = "symbolConfigurations")]
    configurations: Vec<Configuration>,
}
#[derive(Deserialize)]
struct Connection {
    #[serde(rename = "connName")]
    name: String,
}
#[derive(Deserialize)]
struct Configuration {
    sections: Vec<Symbol>,
}
#[derive(Deserialize)]
struct Symbol {
    #[serde(deserialize_with = "key")]
    id: String,
    #[serde(rename = "connPinMap")]
    pins: Vec<Binding>,
}
#[derive(Deserialize)]
struct Binding {
    #[serde(rename = "connName")]
    name: String,
    #[serde(rename = "symbolPinID", deserialize_with = "key")]
    id: String,
}

#[derive(Deserialize)]
struct Project<'a> {
    blueprints: Blueprints,
    #[serde(borrow)]
    sheettemplates: Vec<Sheet<'a>>,
    nets: Vec<Net>,
}
#[derive(Deserialize)]
struct Sheet<'a> {
    template: Template,
    #[serde(borrow)]
    instances: Vec<Instance<'a>>,
}
#[derive(Deserialize)]
struct Template {
    parts: Vec<Part>,
    #[serde(default)]
    wires: Vec<serde::de::IgnoredAny>,
    #[serde(default)]
    connectors: Vec<Connector>,
}
#[derive(Deserialize)]
struct Part {
    guid: String,
    #[serde(deserialize_with = "key")]
    component: String,
    matrix: Option<Matrix>,
}
#[derive(Deserialize)]
struct Instance<'a> {
    #[serde(borrow)]
    componentsections: Vec<Section<'a>>,
}
#[derive(Deserialize)]
struct Section<'a> {
    guid: String,
    #[serde(deserialize_with = "key")]
    activesymbol: String,
    #[serde(borrow)]
    refdes: Reference<'a>,
}
#[derive(Deserialize)]
pub struct Reference<'a> {
    pub prefix: String,
    #[serde(borrow)]
    pub number: &'a RawValue,
}

fn pins(def: &Definition, guid: &str, symbol: &str) -> io::Result<Vec<Pin>> {
    let mut sections = def
        .configurations
        .iter()
        .flat_map(|c| &c.sections)
        .filter(|s| s.id == symbol);
    let selected = sections
        .next()
        .ok_or_else(|| invalid("Missing active MSJS symbol"))?;
    if sections.next().is_some() {
        return Err(invalid("Ambiguous active MSJS symbol"));
    }
    let mut bindings = BTreeMap::new();
    for pin in &selected.pins {
        if pin.name.is_empty() || pin.id.is_empty() || bindings.insert(&pin.name, &pin.id).is_some()
        {
            return Err(invalid("Invalid or repeated MSJS connection name"));
        }
    }
    let mut result = vec![];
    for conn in &def.connections {
        let id = bindings
            .remove(&conn.name)
            .ok_or_else(|| invalid("Unmapped MSJS connection"))?;
        result.push(Pin {
            name: conn.name.clone(),
            endpoint: Endpoint {
                component: guid.to_owned(),
                pin: id.clone(),
            },
        });
    }
    if !bindings.is_empty() {
        return Err(invalid("Unknown MSJS symbol connection"));
    }
    Ok(result)
}

pub fn project(json: &str) -> io::Result<(Circuit, Vec<Reference<'_>>)> {
    let project: Project<'_> = serde_json::from_str(json)?;
    let [sheet] = <[Sheet<'_>; 1]>::try_from(project.sheettemplates)
        .map_err(|_| invalid("Expected one MSJS sheet"))?;
    let [instance] = <[Instance<'_>; 1]>::try_from(sheet.instances)
        .map_err(|_| invalid("Expected one MSJS sheet instance"))?;
    if (!sheet.template.wires.is_empty() || !sheet.template.connectors.is_empty())
        && project.nets.iter().all(|n| n.objects.is_empty())
    {
        return Err(invalid("MSJS wires have no electrical net data"));
    }
    let mut sections = BTreeMap::new();
    for section in instance.componentsections {
        if section.guid.is_empty() || sections.insert(section.guid.clone(), section).is_some() {
            return Err(invalid("Missing or repeated MSJS component GUID"));
        }
    }
    let mut references = vec![];
    let mut components = vec![];
    let mut unused = BTreeSet::new();
    for part in sheet.template.parts {
        let instance = sections
            .remove(&part.guid)
            .ok_or_else(|| invalid("Missing MSJS instance"))?;
        let def = &project
            .blueprints
            .components
            .get(&part.component)
            .ok_or_else(|| invalid("Unknown MSJS component blueprint"))?
            .component;
        let pins = pins(def, &part.guid, &instance.activesymbol)?;
        for pin in &pins {
            if !unused.insert(pin.endpoint.clone()) {
                return Err(invalid("Duplicate MSJS symbol pin ID"));
            }
        }
        let number = instance.refdes.number.get();
        let suffix = if number.starts_with('"') {
            serde_json::from_str::<String>(number)?
        } else {
            serde_json::from_str::<u64>(number)?.to_string()
        };
        let reference = format!("{}{suffix}", instance.refdes.prefix);
        references.push(instance.refdes);
        components.push(Component {
            guid: part.guid,
            kind: def.name.clone(),
            reference,
            symbol: instance.activesymbol,
            matrix: part.matrix,
            pins,
        });
    }
    if !sections.is_empty() {
        return Err(invalid("MSJS instance without a placed component"));
    }
    for endpoint in project.nets.iter().flat_map(|n| &n.objects) {
        if !unused.remove(endpoint) {
            return Err(invalid("Unknown or multiply connected MSJS pin"));
        }
    }
    Ok((
        Circuit {
            components,
            nets: project.nets,
            connectors: sheet.template.connectors,
        },
        references,
    ))
}
