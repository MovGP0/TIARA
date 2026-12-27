//! Borrowed definitions keep the complete property, graphics and pin lists.
use std::io::Result;
use tiara_kicad_sexpr::{Node, invalid};

mod stack;
pub(crate) use stack::stack_numbers;

/// # Errors
/// A legacy bare power marker is global. Unknown scopes must not join nets.
pub fn power_scope(node: &Node) -> Result<tiara_parts::drawing::PowerScope> {
    use tiara_parts::drawing::PowerScope;
    match node.items().len() {
        1 => Ok(PowerScope::Global),
        2 => match node.require(1)? {
            "global" => Ok(PowerScope::Global),
            "local" => Ok(PowerScope::Local),
            _ => Err(invalid("Unknown power symbol scope")),
        },
        _ => Err(invalid("Invalid power symbol scope")),
    }
}

pub struct Alternate<'a> {
    pub name: &'a str,
    pub electrical: &'a str,
    pub shape: &'a str,
}

impl<'a> Alternate<'a> {
    /// # Errors
    /// Requires a name, electrical type and graphical shape in source order.
    pub fn read(node: &'a Node) -> Result<Self> {
        if node.items().len() != 4 {
            return Err(invalid(
                "Expected an alternate name, electrical type and shape",
            ));
        }
        Ok(Self {
            name: node.require(1)?,
            electrical: node.require(2)?,
            shape: node.require(3)?,
        })
    }
}

pub struct SymbolLibrary<'a> {
    pub raw: &'a Node,
    pub version: u32,
    pub generator: Option<&'a str>,
    pub symbols: Vec<Definition<'a>>,
}

pub struct Definition<'a> {
    pub raw: &'a Node,
    pub name: &'a str,
    pub extends: Option<&'a str>,
    pub properties: Vec<Property<'a>>,
    pub body_styles: Option<BodyStyles<'a>>,
    pub units: Vec<Unit<'a>>,
}

pub enum BodyStyles<'a> {
    DeMorgan,
    Named(Vec<&'a str>),
}

pub struct Unit<'a> {
    pub raw: &'a Node,
    pub name: &'a str,
    pub number: u16,
    pub style: u16,
}
pub struct Property<'a> {
    pub raw: &'a Node,
    pub private: bool,
    pub key: &'a str,
    pub value: &'a str,
}

impl<'a> SymbolLibrary<'a> {
    /// # Errors
    /// Requires a library root, numeric version and named symbol definitions.
    pub fn read(raw: &'a Node) -> Result<Self> {
        if raw.at(0) != Some("kicad_symbol_lib") {
            return Err(invalid("Expected a symbol library"));
        }
        Ok(Self {
            raw,
            version: raw
                .need("version")?
                .require(1)?
                .parse()
                .map_err(|_| invalid("Invalid library version"))?,
            generator: raw.value("generator"),
            symbols: raw
                .children("symbol")
                .map(definition)
                .collect::<Result<_>>()?,
        })
    }
}
pub(crate) fn definition(raw: &Node) -> Result<Definition<'_>> {
    let body_styles = raw
        .child("body_styles")
        .map(|list| {
            if list.items().len() == 2 && list.at(1) == Some("demorgan") {
                return Ok(BodyStyles::DeMorgan);
            }
            let names = list
                .items()
                .iter()
                .skip(1)
                .map(|name| {
                    name.text()
                        .filter(|s| !s.trim().is_empty())
                        .ok_or_else(|| invalid("Invalid body style name"))
                })
                .collect::<Result<Vec<_>>>()?;
            if names.is_empty() || names.len() > usize::from(u16::MAX) {
                return Err(invalid("Invalid number of symbol body styles"));
            }
            Ok(BodyStyles::Named(names))
        })
        .transpose()?;
    let properties = raw
        .children("property")
        .map(|p| {
            // The optional private marker precedes both key and value.
            // A literal "private" key only has one more positional atom.
            let private = p.at(1) == Some("private") && p.at(3).is_some();
            let key = 1 + usize::from(private);
            Ok(Property {
                raw: p,
                private,
                key: p.require(key)?,
                value: p.require(key + 1)?,
            })
        })
        .collect::<Result<_>>()?;
    let units = raw
        .children("symbol")
        .map(|item| {
            let name = item.require(1)?;
            let (prefix, style) = suffix(name)?;
            let (_, number) = suffix(prefix)?;
            Ok(Unit {
                raw: item,
                name,
                number,
                style,
            })
        })
        .collect::<Result<_>>()?;
    Ok(Definition {
        raw,
        name: raw.require(1)?,
        extends: raw
            .child("extends")
            .map(|base| base.require(1))
            .transpose()?,
        properties,
        body_styles,
        units,
    })
}
fn suffix(name: &str) -> Result<(&str, u16)> {
    let (prefix, value) = name
        .rsplit_once('_')
        .ok_or_else(|| invalid("Missing symbol unit or style"))?;
    Ok((
        prefix,
        value
            .parse()
            .map_err(|_| invalid(format!("Invalid symbol unit or style {name}")))?,
    ))
}
