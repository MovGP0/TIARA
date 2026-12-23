//! Resolve stable identifiers before using display names. Net joins are
//! electrical. Connectivity never follows page graphics or coincident points.
use super::{Field, Form, invalid};
use std::collections::{BTreeMap, BTreeSet};
use std::io;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Netlist {
    pub name: String,
    pub ports: Vec<String>,
    pub instances: Vec<Instance>,
    pub nets: Vec<Net>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Instance {
    pub reference: String,
    pub cell: String,
    pub value: String,
    pub ports: Vec<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Net {
    pub name: String,
    pub joined: Vec<PinRef>,
}

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct PinRef {
    /// None denotes an interface port of the enclosing cell.
    pub instance: Option<String>,
    pub port: String,
}

pub struct Name<'a> {
    key: String,
    display: &'a str,
}

fn literal(field: &Field) -> io::Result<&str> {
    match field {
        Field::String(s) => Ok(s),
        Field::Form(f) if f.is("stringDisplay") => literal(f.first()?),
        _ => Err(invalid("Expected EDIF string")),
    }
}

fn identifier(field: &Field) -> io::Result<&str> {
    match field {
        Field::Identifier(id) => Ok(id.trim_start_matches('&')),
        Field::Form(f) if f.is("name") => identifier(f.first()?),
        _ => Err(invalid("Expected scalar EDIF identifier")),
    }
}

impl Form {
    fn first(&self) -> io::Result<&Field> {
        self.fields
            .first()
            .ok_or_else(|| invalid(format!("Empty EDIF {}", self.keyword)))
    }
    pub(super) fn name(&self) -> io::Result<Name<'_>> {
        let field = self.first()?;
        let (id, display) = if let Field::Form(f) = field
            && f.is("rename")
        {
            (
                identifier(f.first()?)?,
                literal(
                    f.fields
                        .get(1)
                        .ok_or_else(|| invalid("Incomplete EDIF rename"))?,
                )?,
            )
        } else {
            let id = identifier(field)?;
            (id, id)
        };
        if id.len() > 1024 || display.len() > 4096 {
            return Err(invalid("EDIF name exceeds projection limits"));
        }
        Ok(Name {
            key: id.to_ascii_lowercase(),
            display,
        })
    }

    fn items<'a>(&'a self, keyword: &'static str) -> impl Iterator<Item = &'a Self> {
        self.children().filter(move |f| f.is(keyword))
    }

    fn scopes(&self) -> impl Iterator<Item = &Self> {
        std::iter::once(self).chain(self.items("page"))
    }
}

#[derive(Default)]
struct Ports<'a> {
    names: Vec<String>,
    by_key: BTreeMap<String, &'a str>,
}

impl<'a> Ports<'a> {
    fn read(view: &'a Form) -> io::Result<Self> {
        let mut ports = Self::default();
        let mut definitions = BTreeMap::new();
        for port in view.need("interface")?.items("port") {
            let name = port.name()?;
            if let Some(old) = definitions.insert(name.key.clone(), port) {
                // Ultra Librarian repeats identical implicit ground declarations.
                if old == port
                    && port
                        .items("property")
                        .any(|f| f.name().is_ok_and(|n| n.key == "implicitportclass"))
                {
                    continue;
                }
                return Err(invalid("Conflicting EDIF port declaration"));
            }
            ports.by_key.insert(name.key, name.display);
            ports.names.push(name.display.to_owned());
        }
        Ok(ports)
    }
}

struct View<'a> {
    cell: &'a str,
    form: &'a Form,
}
type Views<'a> = BTreeMap<(String, String, String), View<'a>>;

fn views(root: &Form) -> io::Result<Views<'_>> {
    let mut result = Views::new();
    for lib in root
        .children()
        .filter(|v| v.is("library") || v.is("external"))
    {
        let library = lib.name()?.key;
        for cell in lib.items("cell") {
            let name = cell.name()?;
            for form in cell.items("view") {
                let key = (library.clone(), name.key.clone(), form.name()?.key);
                if result
                    .insert(
                        key,
                        View {
                            cell: name.display,
                            form,
                        },
                    )
                    .is_some()
                {
                    return Err(invalid("Duplicate EDIF view"));
                }
            }
        }
    }
    Ok(result)
}

fn top<'a>(root: &Form, views: &'a Views<'a>) -> io::Result<(&'a str, &'a Form)> {
    let selected = if let Some(design) = root.one("design")? {
        let cell = design.need("cellRef")?;
        Some((cell.need("libraryRef")?.name()?.key, cell.name()?.key))
    } else {
        None
    };
    let mut found = None;
    for ((lib, cell, _), view) in views {
        if selected
            .as_ref()
            .is_some_and(|(l, c)| l != lib || c != cell)
        {
            continue;
        }
        let Some(contents) = view.form.one("contents")? else {
            continue;
        };
        if contents.scopes().any(|scope| {
            scope
                .children()
                .any(|n| n.is("instance") || n.is("net") || n.is("netBundle"))
        }) {
            if found.is_some() {
                return Err(invalid("Ambiguous EDIF root view"));
            }
            found = Some((lib.as_str(), view.form));
        }
    }
    found.ok_or_else(|| invalid("Missing EDIF netlist view"))
}

fn value(part: &Form) -> io::Result<String> {
    let mut found = None;
    for prop in part.items("property") {
        if prop.name()?.key == "value" {
            if found.is_some() {
                return Err(invalid("Duplicate EDIF value"));
            }
            found = Some(literal(prop.need("string")?.first()?)?);
        }
    }
    Ok(found.unwrap_or_default().to_owned())
}

struct Bound<'a> {
    reference: &'a str,
    ports: BTreeMap<String, &'a str>,
}

fn parts<'a>(
    contents: &'a Form,
    views: &Views<'a>,
    library: &str,
    model: &mut Netlist,
) -> io::Result<BTreeMap<String, Bound<'a>>> {
    let mut bound = BTreeMap::new();
    // Bound repeated expansion of a shared library cell independently of the source size.
    let mut remaining = 64 * 1024 * 1024_usize;
    for part in contents.scopes().flat_map(|s| s.items("instance")) {
        let name = part.name()?;
        let reference = match part.one("designator")? {
            Some(d) => literal(d.first()?)?,
            None => name.display,
        };
        if reference.len() > 4096 {
            return Err(invalid("EDIF reference exceeds projection limits"));
        }
        let view = part.need("viewRef")?;
        let cell = view.need("cellRef")?;
        let lib = cell
            .one("libraryRef")?
            .map_or_else(|| Ok(library.to_owned()), |l| l.name().map(|n| n.key))?;
        let resolved = views
            .get(&(lib, cell.name()?.key, view.name()?.key))
            .ok_or_else(|| invalid(format!("Unresolved EDIF cell view on {reference}")))?;
        if let Some(body) = resolved.form.one("contents")?
            && body.scopes().any(|s| {
                s.children()
                    .any(|f| f.is("instance") || f.is("net") || f.is("netBundle"))
            })
        {
            return Err(invalid("Hierarchical EDIF instance in flat netlist"));
        }
        let ports = Ports::read(resolved.form)?;
        let cost = resolved.cell.len()
            + ports
                .by_key
                .iter()
                .map(|(key, label)| key.len() + label.len() + 96)
                .sum::<usize>();
        remaining = remaining
            .checked_sub(cost)
            .ok_or_else(|| invalid("Too many expanded EDIF ports"))?;
        if bound
            .insert(
                name.key,
                Bound {
                    reference,
                    ports: ports.by_key,
                },
            )
            .is_some()
        {
            return Err(invalid("Duplicate EDIF instance"));
        }
        model.instances.push(Instance {
            reference: reference.to_owned(),
            cell: resolved.cell.to_owned(),
            value: value(part)?,
            ports: ports.names,
        });
    }
    Ok(bound)
}

fn pin(port: &Form, bound: &BTreeMap<String, Bound<'_>>, top: &Ports<'_>) -> io::Result<PinRef> {
    if !port.is("portRef") || port.one("portRef")?.is_some() {
        return Err(invalid("Unsupported EDIF join"));
    }
    let (instance, ports) = if let Some(id) = port.one("instanceRef")? {
        let binding = bound
            .get(&id.name()?.key)
            .ok_or_else(|| invalid("Unknown EDIF instance"))?;
        (Some(binding.reference.to_owned()), &binding.ports)
    } else {
        (None, &top.by_key)
    };
    let name = port.name()?;
    let port = ports
        .get(&name.key)
        .ok_or_else(|| invalid(format!("Unknown EDIF port {}", name.display)))?;
    Ok(PinRef {
        instance,
        port: (*port).to_owned(),
    })
}

pub fn read(root: &Form) -> io::Result<Netlist> {
    let views = views(root)?;
    let (library, view) = top(root, &views)?;
    let top_ports = Ports::read(view)?;
    let contents = view.need("contents")?;
    let mut model = Netlist {
        name: root.name()?.display.to_owned(),
        ports: vec![],
        instances: vec![],
        nets: vec![],
    };
    let bound = parts(contents, &views, library, &mut model)?;
    let mut names = BTreeSet::new();
    for scope in contents.scopes() {
        if scope.items("netBundle").next().is_some() {
            return Err(invalid("EDIF net bundles are unsupported"));
        }
        for net in scope.items("net") {
            let name = net.name()?;
            if !names.insert(name.key) {
                return Err(invalid("Duplicate EDIF net"));
            }
            let joins = net.need("joined")?;
            let joined = joins
                .fields
                .iter()
                .map(|item| match item {
                    Field::Form(f) => pin(f, &bound, &top_ports),
                    _ => Err(invalid("Expected EDIF port reference")),
                })
                .collect::<io::Result<_>>()?;
            model.nets.push(Net {
                name: name.display.to_owned(),
                joined,
            });
        }
    }
    model.ports = top_ports.names;
    model.validate()?;
    Ok(model)
}

fn unique<'a>(items: impl Iterator<Item = &'a str>) -> io::Result<()> {
    let mut seen = BTreeSet::new();
    for item in items {
        if item.trim().is_empty() || !seen.insert(item) {
            return Err(invalid(format!("Missing or ambiguous EDIF label {item:?}")));
        }
    }
    Ok(())
}

impl Netlist {
    /// # Errors
    /// Rejects ambiguous names, unknown endpoints and pins on multiple nets.
    pub fn validate(&self) -> io::Result<()> {
        unique(self.instances.iter().map(|i| i.reference.as_str()))?;
        unique(self.nets.iter().map(|n| n.name.as_str()))?;
        let mut available = BTreeSet::new();
        for (reference, ports) in std::iter::once((None, &self.ports)).chain(
            self.instances
                .iter()
                .map(|i| (Some(&i.reference), &i.ports)),
        ) {
            unique(ports.iter().map(String::as_str))?;
            for port in ports {
                available.insert((reference, port));
            }
        }
        if self.name.trim().is_empty()
            || self.instances.iter().any(|i| i.cell.trim().is_empty())
            || self.instances.is_empty() && self.nets.is_empty()
        {
            return Err(invalid("Missing EDIF netlist or cell name"));
        }
        for net in &self.nets {
            if net.joined.is_empty() {
                return Err(invalid("Empty EDIF join"));
            }
            for p in &net.joined {
                if !available.remove(&(p.instance.as_ref(), &p.port)) {
                    return Err(invalid(format!(
                        "Unknown or multiply connected EDIF pin {p:?}"
                    )));
                }
            }
        }
        Ok(())
    }
}
