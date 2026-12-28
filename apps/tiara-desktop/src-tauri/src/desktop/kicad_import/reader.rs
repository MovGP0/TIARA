//! Read one local project. The UUID of a sheet placement identifies each
//! instance. Two placements of a file share no sheet-local identities.
//! <https://dev-docs.kicad.org/en/file-formats/sexpr-schematic/>
use std::collections::BTreeSet;
use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use tiara_kicad_sexpr::{Node, invalid, parse};
use tiara_parts::Component;

mod symbols;
#[cfg(test)]
mod tests;

pub type At = [i64; 2];

#[derive(Debug, Clone)]
pub struct Instance {
    pub path: String,
    pub title: String,
    pub symbols: Vec<Symbol>,
    pub wires: Vec<(At, At)>,
    pub junctions: Vec<At>,
    pub labels: Vec<Label>,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct Symbol {
    pub library: String,
    pub component: Component,
    pub reference: String,
    pub at: At,
    pub unit: u16,
    pub style: u16,
    pub angle: u16,
    pub mirror: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Label {
    pub at: At,
    pub name: String,
    pub scope: Scope,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Scope {
    Local,
    Global,
    Port(String),
}

const FILE_LIMIT: u64 = 16 * 1024 * 1024;
const PROJECT_LIMIT: u64 = 64 * 1024 * 1024;
const INSTANCE_LIMIT: usize = 1024;
const MAX_DEPTH: usize = 32;

#[derive(Clone, Copy, Default)]
struct Exclusions {
    simulation: bool,
    board: bool,
    bom: bool,
}

struct Child {
    path: String,
    title: String,
    file: PathBuf,
    exclusions: Exclusions,
}

struct Project {
    root: PathBuf,
    name: String,
    active: BTreeSet<PathBuf>,
    seen: BTreeSet<String>,
    instances: Vec<Instance>,
    remaining: u64,
    expansion: usize,
    objects: usize,
}

pub(super) fn read(path: &Path) -> Result<Vec<Instance>, String> {
    let source = path
        .canonicalize()
        .map_err(|why| format!("Cannot open {}: {why}", path.display()))?;
    let root = source
        .parent()
        .ok_or("Select a KiCad schematic file.")?
        .to_owned();
    let name = source
        .file_stem()
        .ok_or("Missing KiCad schematic name.")?
        .to_string_lossy()
        .into_owned();
    let mut project = Project {
        root,
        name: name.clone(),
        active: BTreeSet::new(),
        seen: BTreeSet::new(),
        instances: Vec::new(),
        remaining: PROJECT_LIMIT,
        expansion: 96 * 1024 * 1024,
        objects: 100_000,
    };
    project
        .visit(Child {
            path: String::new(),
            title: name,
            file: source,
            exclusions: Exclusions::default(),
        })
        .map_err(|why| why.to_string())?;
    Ok(project.instances)
}

impl Project {
    fn visit(&mut self, child: Child) -> io::Result<()> {
        if self.active.len() >= MAX_DEPTH || self.instances.len() >= INSTANCE_LIMIT {
            return Err(invalid(
                "KiCad hierarchy exceeds 32 levels or 1024 sheet instances.",
            ));
        }
        let source = child
            .file
            .canonicalize()
            .map_err(|why| invalid(format!("Cannot open {}: {why}", child.file.display())))?;
        if !source.starts_with(&self.root) || !is_schematic(&source) || !source.is_file() {
            return Err(invalid(
                "Only regular .kicad_sch files inside this project are supported.",
            ));
        }
        if !self.active.insert(source.clone()) {
            return Err(invalid(format!(
                "Circular sheet reference to {}.",
                source.display()
            )));
        }
        let (sheet, children) = self
            .load(&source, child)
            .map_err(|why| invalid(format!("{}: {why}", source.display())))?;
        if !self.seen.insert(sheet.path.clone()) {
            return Err(invalid(format!(
                "Duplicate KiCad sheet instance {}.",
                sheet.path
            )));
        }
        self.instances.push(sheet);
        for nested in children {
            self.visit(nested)?;
        }
        self.active.remove(&source);
        Ok(())
    }

    fn document(&mut self, source: &Path) -> io::Result<Node> {
        let file = File::open(source)?;
        let limit = self.remaining.min(FILE_LIMIT);
        let info = file.metadata()?;
        if !info.is_file() || info.len() > limit {
            return Err(size_error());
        }
        let mut bytes = Vec::new();
        file.take(limit + 1).read_to_end(&mut bytes)?;
        let size = u64::try_from(bytes.len()).map_err(|_| size_error())?;
        if size > limit {
            return Err(size_error());
        }
        self.remaining -= size;
        parse(&bytes, "kicad_sch")
    }

    fn count(&mut self, root: &Node) -> io::Result<()> {
        // Count ports too. Each retains its full parent path, including every
        // enclosing sheet UUID, even if a single source file is reused.
        let pins = root
            .children("sheet")
            .map(|s| s.children("pin").count())
            .sum::<usize>();
        self.objects = self
            .objects
            .checked_sub(root.items().len() + pins)
            .ok_or_else(|| invalid("More than 100,000 KiCad schematic records."))?;
        if root.children("sheet").count() > INSTANCE_LIMIT {
            return Err(invalid("Too many child sheets."));
        }
        Ok(())
    }

    fn load(&mut self, source: &Path, child: Child) -> io::Result<(Instance, Vec<Child>)> {
        let mut root = self.document(source)?;
        let mut title = child.title;
        let path = if child.path.is_empty() {
            if let Some(text) = root
                .child("title_block")
                .and_then(|b| b.value("title"))
                .filter(|s| !s.trim().is_empty())
            {
                if text.len() > 4096 {
                    return Err(invalid("KiCad title exceeds 4096 bytes."));
                }
                text.clone_into(&mut title);
            }
            format!("/{}", uuid(&root)?)
        } else {
            child.path
        };
        let mut instance = Instance {
            path,
            title,
            symbols: Vec::new(),
            wires: Vec::new(),
            junctions: Vec::new(),
            labels: Vec::new(),
            notes: Vec::new(),
        };
        self.count(&root)?;
        let library = symbols::library(&mut root)?;
        let mut children = Vec::new();
        let mut ids = BTreeSet::new();
        let mut no_connect = 0;
        for node in root.items().iter().skip(1) {
            let tag = node.require(0)?;
            match tag {
                "symbol" => {
                    if let Some(id) = node.value("uuid")
                        && !ids.insert(id)
                    {
                        return Err(invalid(format!("Duplicate symbol UUID {id}.")));
                    }
                    let symbol = library.place(
                        node,
                        &instance.path,
                        &self.name,
                        child.exclusions,
                        &mut self.expansion,
                    )?;
                    if node.flag("dnp", false)? || !node.flag("in_pos_files", true)? {
                        instance.notes.push(format!(
                            "{} has assembly exclusions. Check them before PCB assembly.",
                            symbol.reference
                        ));
                    }
                    instance.symbols.push(symbol);
                }
                "sheet" => {
                    children.push(instance.sheet(node, source, &self.root, child.exclusions)?);
                }
                "wire" => instance.wire(node)?,
                "junction" => instance.junctions.push(position(node)?),
                "label" => instance.label(node, Scope::Local)?,
                "global_label" => instance.label(node, Scope::Global)?,
                "hierarchical_label" => instance.label(node, Scope::Port(instance.path.clone()))?,
                "no_connect" => {
                    position(node)?;
                    no_connect += 1;
                }
                "bus" | "bus_alias" | "bus_entry" => {
                    return Err(invalid(format!("KiCad buses ({tag}) are unsupported.")));
                }
                "symbol_instances" => {
                    return Err(invalid(
                        "Re-save this legacy schematic in KiCad 7 or later to resolve symbol instances.",
                    ));
                }
                "uuid" | "version" | "generator" | "generator_version" | "paper"
                | "title_block" | "lib_symbols" | "sheet_instances" | "embedded_fonts"
                | "embedded_files" | "text" | "text_box" | "polyline" | "arc" | "circle"
                | "rectangle" | "bezier" | "image" | "table" | "group" | "page" => (),
                _ => {
                    return Err(invalid(format!(
                        "Unsupported KiCad schematic record {tag}."
                    )));
                }
            }
        }
        if no_connect > 0 {
            instance.notes.push(format!(
                "{no_connect} no-connect markers do not add wires. Review these unused pins."
            ));
        }
        Ok((instance, children))
    }
}

fn size_error() -> io::Error {
    invalid("KiCad import exceeds 16 MiB per file or 64 MiB across all sheet instances.")
}

fn is_schematic(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("kicad_sch"))
}

fn uuid(node: &Node) -> io::Result<&str> {
    let id = node.need("uuid")?.require(1)?;
    if id.is_empty()
        || id.len() > 64
        || !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        || node.children("uuid").count() != 1
    {
        return Err(invalid("Missing, duplicate or unsafe sheet UUID."));
    }
    Ok(id)
}

impl Instance {
    fn wire(&mut self, node: &Node) -> io::Result<()> {
        let [_, a, b] = node.need("pts")?.items() else {
            return Err(invalid("Expected two KiCad wire endpoints."));
        };
        if a.at(0) != Some("xy") || b.at(0) != Some("xy") || node.children("pts").count() != 1 {
            return Err(invalid("Invalid KiCad wire endpoints."));
        }
        let endpoints = (at(a)?, at(b)?);
        if endpoints.0 == endpoints.1 {
            return Err(invalid("Zero-length KiCad wire."));
        }
        self.wires.push(endpoints);
        Ok(())
    }

    fn label(&mut self, node: &Node, scope: Scope) -> io::Result<()> {
        let name = node.require(1)?;
        if name.trim().is_empty() || name.len() > 4096 || name.contains("..") || name.contains('{')
        {
            return Err(invalid(format!(
                "Unsupported bus, variable or invalid KiCad label {name}."
            )));
        }
        self.labels.push(Label {
            at: position(node)?,
            name: name.into(),
            scope,
        });
        Ok(())
    }

    fn sheet(
        &mut self,
        node: &Node,
        source: &Path,
        root: &Path,
        outer: Exclusions,
    ) -> io::Result<Child> {
        let path = format!("{}/{}", self.path, uuid(node)?);
        let title = sheet_property(node, "Sheetname")?.to_owned();
        let relative = sheet_property(node, "Sheetfile")?.replace('\\', "/");
        let file = child_path(source, root, &relative)?;
        for pin in node.children("pin") {
            self.label(pin, Scope::Port(path.clone()))?;
        }
        let exclusions = Exclusions {
            simulation: node.flag("exclude_from_sim", false)? || outer.simulation,
            board: !node.flag("on_board", true)? || outer.board,
            bom: !node.flag("in_bom", true)? || outer.bom,
        };
        if node.flag("dnp", false)? {
            self.notes.push(format!(
                "{title} is marked DNP. Check its parts before PCB assembly."
            ));
        }
        Ok(Child {
            path,
            title,
            file,
            exclusions,
        })
    }
}

// Constrain relative paths before querying the filesystem. Also recheck the
// canonical destination in visit(), including directory junctions and links.
fn child_path(source: &Path, root: &Path, relative: &str) -> io::Result<PathBuf> {
    use std::path::Component as Segment;
    let error = || invalid("Expected a relative .kicad_sch sheet file inside this project.");
    if relative.contains([':', '$']) || !is_schematic(Path::new(relative)) {
        return Err(error());
    }
    let mut file = source.parent().ok_or_else(error)?.to_owned();
    for segment in Path::new(relative).components() {
        match segment {
            Segment::CurDir => (),
            Segment::Normal(part) => file.push(part),
            Segment::ParentDir if file != root => {
                file.pop();
            }
            _ => return Err(error()),
        }
    }
    Ok(file)
}

fn sheet_property<'a>(node: &'a Node, name: &str) -> io::Result<&'a str> {
    let mut matched = node.children("property").filter(|p| {
        p.at(1)
            .is_some_and(|s| s.replace(' ', "").eq_ignore_ascii_case(name))
    });
    match (matched.next().and_then(|n| n.at(2)), matched.next()) {
        (Some(text), None) if !text.trim().is_empty() && text.len() <= 4096 => Ok(text),
        _ => Err(invalid(format!(
            "Missing, duplicate or invalid sheet property {name}."
        ))),
    }
}

fn at(node: &Node) -> io::Result<At> {
    Ok([nm(node.require(1)?)?, nm(node.require(2)?)?])
}

fn position(node: &Node) -> io::Result<At> {
    if node.children("at").count() != 1 {
        return Err(invalid("Missing or repeated KiCad position."));
    }
    at(node.need("at")?)
}

fn nm(text: &str) -> io::Result<i64> {
    let unsigned = text.strip_prefix(['+', '-']).unwrap_or(text);
    let (whole, frac) = unsigned.split_once('.').unwrap_or((unsigned, ""));
    let error = || invalid(format!("Invalid or out-of-range KiCad coordinate {text}."));
    if whole.is_empty() && frac.is_empty()
        || !whole
            .bytes()
            .chain(frac.bytes())
            .all(|b| b.is_ascii_digit())
        || frac.bytes().skip(6).any(|b| b != b'0')
    {
        return Err(error());
    }
    let mut digits = whole
        .bytes()
        .chain(frac.bytes().chain(std::iter::repeat(b'0')).take(6));
    let value = digits
        .try_fold(0_i32, |acc, b| {
            acc.checked_mul(10)?.checked_add(i32::from(b - b'0'))
        })
        .ok_or_else(error)?;
    Ok(i64::from(if text.starts_with('-') {
        -value
    } else {
        value
    }))
}
