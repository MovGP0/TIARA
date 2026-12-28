//! Resolve placements from the embedded library, never the global tables.
use std::collections::{BTreeMap, BTreeSet};
use std::io;

use tiara_format_kicad_symbol::{SymbolMapper, codec::SymbolLibrary, simulation};
use tiara_format_ports::ImportMapper;
use tiara_kicad_sexpr::{Node, invalid};
use tiara_parts::{Component, Field};

use super::{Exclusions, Symbol, at};

pub(super) struct Library(BTreeMap<String, (Component, usize)>);

struct Count(usize);

impl io::Write for Count {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0 = self.0.saturating_add(bytes.len());
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

pub(super) fn library(root: &mut Node) -> io::Result<Library> {
    let mut symbols = BTreeMap::new();
    if root.children("lib_symbols").count() > 1 {
        return Err(invalid("Duplicate embedded symbol libraries."));
    }
    let version = root.need("version")?.require(1)?.to_owned();
    if root.children("version").count() != 1 || version.parse::<u32>().is_err() {
        return Err(invalid("Invalid KiCad schematic version."));
    }
    let Node::List(items) = root else {
        return Err(invalid("Invalid schematic."));
    };
    let Some(index) = items
        .iter()
        .position(|node| node.at(0) == Some("lib_symbols"))
    else {
        return Ok(Library(symbols));
    };
    // Move the existing nodes into a library envelope so unit styles,
    // power symbols, properties and pin stacks use the normal mapper.
    let Node::List(mut list) = items.remove(index) else {
        return Err(invalid("Invalid embedded library."));
    };
    list[0] = Node::Atom("kicad_symbol_lib".into());
    list.insert(
        1,
        Node::List(vec![Node::Atom("version".into()), Node::Atom(version)]),
    );
    let envelope = Node::List(list);
    let record = SymbolLibrary::read(&envelope)?;
    for component in SymbolMapper.to_model(&record)? {
        // Count expanded bytes once, not once per placement.
        let mut cost = Count(0);
        serde_json::to_writer(&mut cost, &component)?;
        symbols.insert(component.name.clone(), (component, cost.0));
    }
    Ok(Library(symbols))
}

impl Library {
    pub(super) fn place(
        &self,
        node: &Node,
        path: &str,
        project: &str,
        outer: Exclusions,
        budget: &mut usize,
    ) -> io::Result<Symbol> {
        for key in [
            "lib_id",
            "lib_name",
            "at",
            "mirror",
            "unit",
            "instances",
            "body_style",
            "convert",
        ] {
            if node.children(key).count() > 1 {
                return Err(invalid(format!("Duplicate symbol {key}.")));
            }
        }
        let id = node.need("lib_id")?.require(1)?;
        let key = node.child("lib_name").map_or(Ok(id), |n| n.require(1))?;
        let (library, name) = id.split_once(':').unwrap_or(("", id));
        if library.contains(['/', '\\']) || name.trim().is_empty() || key.trim().is_empty() {
            return Err(invalid("Malformed KiCad symbol identifier."));
        }
        let (source, cost) = self
            .0
            .get(key)
            .ok_or_else(|| invalid(format!("Missing embedded symbol {key}.")))?;
        *budget = budget
            .checked_sub(*cost)
            .ok_or_else(|| invalid("Expanded symbol placements exceed 96 MiB."))?;
        let mut component = source.clone();
        if let Some((_, name)) = key.split_once(':') {
            name.clone_into(&mut component.name);
        }
        let record = instance(node, path, project)?;
        if record.children("unit").count() > 1
            || record.children("reference").count() > 1
            || node.child("body_style").is_some() && node.child("convert").is_some()
        {
            return Err(invalid("Ambiguous symbol instance, unit or style."));
        }
        let unit = index(record, "unit", index(node, "unit", 1)?)?;
        let style = index(node, "body_style", index(node, "convert", 1)?)?;
        check_unit(&component, unit, style)?;
        let reference = overrides(&mut component, node, record, outer)?;
        let origin = node.need("at")?;
        let angle = match origin.at(3) {
            None | Some("0" | "0.0") => 0,
            Some("90" | "90.0") => 90,
            Some("180" | "180.0") => 180,
            Some("270" | "270.0") => 270,
            _ => return Err(invalid(format!("Unsupported rotation of {reference}."))),
        };
        let mirror = match node.child("mirror") {
            None => None,
            Some(m) if matches!(m.at(1), Some("x" | "y")) && m.items().len() == 2 => {
                Some(m.require(1)?.to_owned())
            }
            _ => return Err(invalid(format!("Unsupported mirror of {reference}."))),
        };
        if node
            .children("pin")
            .any(|pin| pin.child("alternate").is_some())
        {
            return Err(invalid(format!(
                "Alternate pin assignments on {reference} are unsupported."
            )));
        }
        Ok(Symbol {
            library: library.into(),
            component,
            reference,
            at: at(origin)?,
            unit,
            style,
            angle,
            mirror,
        })
    }
}

fn instance<'a>(node: &'a Node, path: &str, project: &str) -> io::Result<&'a Node> {
    let Some(instances) = node.child("instances") else {
        return Ok(node);
    };
    let mut selected = None;
    let mut preferred = None;
    let mut count = 0;
    for group in instances.children("project") {
        for entry in group.children("path").filter(|p| p.at(1) == Some(path)) {
            if group.at(1) == Some(project) && preferred.replace(entry).is_some() {
                return Err(invalid(format!("Duplicate symbol instances for {path}.")));
            }
            selected = Some(entry);
            count += 1;
        }
    }
    if count == 1 { selected } else { preferred }
        .ok_or_else(|| invalid(format!("Missing or ambiguous symbol instance for {path}.")))
}

fn index(node: &Node, key: &str, fallback: u16) -> io::Result<u16> {
    let Some(item) = node.child(key) else {
        return Ok(fallback);
    };
    item.require(1)?
        .parse()
        .ok()
        .filter(|n| *n != 0)
        .ok_or_else(|| invalid(format!("Invalid symbol {key}.")))
}

fn check_unit(component: &Component, unit: u16, style: u16) -> io::Result<()> {
    let mut units = component
        .pins
        .iter()
        .map(|p| p.unit)
        .chain(component.artwork.graphics.iter().map(|g| g.unit));
    let valid = units.clone().any(|id| id == unit) || (unit == 1 && units.all(|id| id == 0));
    if !valid || usize::from(style) > component.body_styles.len() {
        return Err(invalid(format!(
            "Missing unit {unit} or style {style} on {}.",
            component.name
        )));
    }
    Ok(())
}

fn overrides(
    component: &mut Component,
    node: &Node,
    record: &Node,
    outer: Exclusions,
) -> io::Result<String> {
    component.exclude_from_sim =
        node.flag("exclude_from_sim", component.exclude_from_sim)? || outer.simulation;
    component.include_in_bom = node.flag("in_bom", component.include_in_bom)? && !outer.bom;
    component.on_board = node.flag("on_board", component.on_board)? && !outer.board;
    let mut fields: BTreeMap<_, _> = component
        .fields
        .drain(..)
        .map(|field| (field.name, field.value))
        .collect();
    let mut seen = BTreeSet::new();
    for p in node.children("property") {
        let key = 1 + usize::from(p.at(1) == Some("private") && p.at(3).is_some());
        let name = p.require(key)?;
        if !seen.insert(name) || seen.len() > 4096 {
            return Err(invalid(format!(
                "Duplicate or excessive symbol property {name}."
            )));
        }
        fields.insert(name.to_owned(), p.require(key + 1)?.to_owned());
    }
    let reference = if record.at(0) == Some("path") {
        record.need("reference")?.require(1)?
    } else if seen.contains("Reference") {
        fields.get("Reference").map_or("", String::as_str)
    } else {
        ""
    };
    if reference.trim().is_empty()
        || reference.len() > 1024
        || reference.chars().any(char::is_control)
    {
        return Err(invalid("Missing or invalid symbol reference."));
    }
    let reference = reference.to_owned();
    fields.insert("Reference".to_owned(), reference.clone());
    component.fields = fields
        .into_iter()
        .map(|(name, value)| Field { name, value })
        .collect();
    component.simulation = simulation(component);
    Ok(reference)
}
