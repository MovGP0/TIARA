//! `VHDL design` import boundary (TIARA-8a4.36.50).
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "vhdl",
    name: "VHDL design",
    extensions: &["vhd", "vhdl"],
};

use std::io::Result;
use tiara_hdl_syntax::{Language::Vhdl, fields, group, identifier, invalid, tokens};

mod digital;
pub use digital::{DigitalType, Element, VectorRange};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    In,
    Out,
    InOut,
    Buffer,
    Linkage,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Port {
    pub name: String,
    pub mode: Mode,
    /// Subtype tokens, including constraints and any default expression.
    pub subtype_and_default: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unit {
    Entity {
        name: String,
        generics: Vec<String>,
        ports: Vec<Port>,
    },
    Architecture {
        name: String,
        entity: String,
    },
    Package {
        name: String,
        body: bool,
    },
}

/// The source owns all trivia, expressions and implementation details.
/// Reparse edited source to obtain a new consistent interface index.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Design {
    source: String,
    units: Vec<Unit>,
}

fn keyword(word: Option<&&str>, key: &str) -> bool {
    word.is_some_and(|s| s.eq_ignore_ascii_case(key))
}

// Each declared name owns a copy of the complete subtype and default.
// Charge all copies before joining tokens or allocating individual ports.
const INTERFACE_BYTES: usize = 8 * 1024 * 1024;
const TOO_LARGE: &str = "Expanded VHDL interfaces exceed 8 MiB";

fn interface_text(words: &[&str], copies: usize, remaining: &mut usize) -> Result<String> {
    let spaces = words.len().saturating_sub(1);
    *remaining = words
        .iter()
        .try_fold(spaces, |size, word| size.checked_add(word.len()))
        .and_then(|bytes| bytes.checked_mul(copies))
        .and_then(|total| remaining.checked_sub(total))
        .ok_or_else(|| invalid(TOO_LARGE))?;
    Ok(words.join(" "))
}

fn parse_ports(words: &[&str], remaining: &mut usize) -> Result<Vec<Port>> {
    let mut ports = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for declaration in fields(words, ";")? {
        let i = declaration
            .iter()
            .position(|&s| s == ":")
            .ok_or_else(|| invalid("Missing port subtype"))?;
        let mut names = &declaration[..i];
        if keyword(names.first(), "signal") {
            names = &names[1..];
        }
        let mut ty = &declaration[i + 1..];
        let mode = match ty.first().map(|s| s.to_ascii_lowercase()).as_deref() {
            Some("in") => Some(Mode::In),
            Some("out") => Some(Mode::Out),
            Some("inout") => Some(Mode::InOut),
            Some("buffer") => Some(Mode::Buffer),
            Some("linkage") => Some(Mode::Linkage),
            _ => None,
        };
        if mode.is_some() {
            ty = &ty[1..];
        }
        if ty.is_empty() || names.is_empty() {
            return Err(invalid("Incomplete VHDL port"));
        }
        let names = fields(names, ",")?;
        let subtype = interface_text(ty, names.len(), remaining)?;
        for part in names {
            let name = identifier(part.first(), Vhdl)?;
            *remaining = remaining
                .checked_sub(name.len())
                .ok_or_else(|| invalid(TOO_LARGE))?;
            let key = if name.starts_with('\\') {
                name.to_owned()
            } else {
                name.to_ascii_lowercase()
            };
            if part.len() != 1 || !seen.insert(key) {
                return Err(invalid("Invalid or repeated port name"));
            }
            ports.push(Port {
                name: name.to_owned(),
                mode: mode.unwrap_or(Mode::In),
                subtype_and_default: subtype.clone(),
            });
        }
    }
    Ok(ports)
}

fn clause<'a, 's>(rest: &mut &'a [&'s str], key: &str) -> Result<&'a [&'s str]> {
    if !keyword(rest.first(), key) {
        return Ok(&[]);
    }
    let (contents, tail) = group(&rest[1..])?;
    *rest = tail
        .strip_prefix(&[";"])
        .ok_or_else(|| invalid("Missing semicolon after interface"))?;
    if contents.is_empty() {
        return Err(invalid("Empty VHDL interface clause"));
    }
    Ok(contents)
}

fn finish(rest: &[&str], kind: &str, name: &str) -> Result<usize> {
    for (i, w) in rest.iter().enumerate() {
        if !w.eq_ignore_ascii_case("end") {
            continue;
        }
        let mut j = i + 1;
        if keyword(rest.get(j), kind) {
            j += 1;
            if kind == "package" && keyword(rest.get(j), "body") {
                j += 1;
            }
        }
        if keyword(rest.get(j), name) {
            j += 1;
        }
        if rest.get(j) == Some(&";") {
            return Ok(j + 1);
        }
    }
    Err(invalid("Unterminated VHDL unit or inconsistent end name"))
}

fn units(mut words: &[&str]) -> Result<Vec<Unit>> {
    let mut items = Vec::new();
    let mut remaining = INTERFACE_BYTES;
    while !words.is_empty() {
        let key = words[0].to_ascii_lowercase();
        let kind = key.as_str();
        if !matches!(kind, "architecture" | "entity" | "package") {
            words = &words[1..];
            continue;
        }
        let body = kind == "package" && keyword(words.get(1), "body");
        let index = 1 + usize::from(body);
        let name = identifier(words.get(index), Vhdl)?;
        let mut tail = &words[index + 1..];
        let entity = if kind == "architecture" {
            if !keyword(tail.first(), "of") {
                return Err(invalid("Missing architecture target"));
            }
            let target = identifier(tail.get(1), Vhdl)?;
            tail = &tail[2..];
            target
        } else {
            ""
        };
        if !keyword(tail.first(), "is") {
            return Err(invalid("Missing design unit 'is'"));
        }
        tail = &tail[1..];
        let item = match kind {
            "entity" => {
                let generics = fields(clause(&mut tail, "generic")?, ";")?
                    .into_iter()
                    .map(|g| interface_text(g, 1, &mut remaining))
                    .collect::<Result<_>>()?;
                let ports = parse_ports(clause(&mut tail, "port")?, &mut remaining)?;
                Unit::Entity {
                    name: name.to_owned(),
                    generics,
                    ports,
                }
            }
            "architecture" => Unit::Architecture {
                name: name.to_owned(),
                entity: entity.to_owned(),
            },
            _ => Unit::Package {
                name: name.to_owned(),
                body,
            },
        };
        words = &tail[finish(tail, kind, name)?..];
        items.push(item);
    }
    if items.is_empty() {
        return Err(invalid("No VHDL units"));
    }
    Ok(items)
}
impl Design {
    /// # Errors
    /// Requires UTF-8, recognized design unit headers and boundaries and at
    /// most 8 MiB of expanded generic and port text across all entities.
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        let source = std::str::from_utf8(bytes).map_err(|_| invalid("Expected UTF-8 VHDL"))?;
        Ok(Self {
            source: source.to_owned(),
            units: units(&tokens(source, Vhdl)?)?,
        })
    }
    #[must_use]
    pub fn units(&self) -> &[Unit] {
        &self.units
    }
    #[must_use]
    pub fn source(&self) -> &str {
        &self.source
    }
    #[must_use]
    pub const fn encode(&self) -> &[u8] {
        self.source.as_bytes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn interfaces_preserve_layout_and_implementation() -> Result<()> {
        let s=b"-- entity Fake is\r\nENTITY M is generic(n:integer:=8); port(a,b: in bit_vector(n-1 downto 0); c: out bit); end entity m; architecture rtl of M is begin report \"end;\"; end rtl;";
        let doc = Design::parse(s)?;
        assert_eq!(doc.encode(), s);
        let [
            Unit::Entity {
                ports, generics, ..
            },
            Unit::Architecture { entity, .. },
        ] = doc.units()
        else {
            return Err(invalid("Wrong units"));
        };
        assert_eq!(entity, "M");
        assert_eq!(generics.len(), 1);
        assert_eq!(ports.len(), 3);
        assert_eq!(ports[1].name, "b");
        assert_eq!(ports[2].mode, Mode::Out);
        Ok(())
    }
    #[test]
    fn shared_subtypes_are_bounded_across_the_file_without_limiting_pin_count() -> Result<()> {
        let names = (0..1024)
            .map(|i| format!("p{i}"))
            .collect::<Vec<_>>()
            .join(",");
        let entity = |name: &str, width: usize| {
            format!(
                "entity {name} is port ({names}: in {}); end;",
                "t".repeat(width)
            )
        };
        let first = entity("first", 4096);
        let design = Design::parse(first.as_bytes())?;
        assert!(matches!(design.units(), [Unit::Entity { ports, .. }] if ports.len() == 1024));
        for source in [entity("large", 8192), first + &entity("second", 4096)] {
            assert!(Design::parse(source.as_bytes()).is_err_and(|e| e.to_string() == TOO_LARGE));
        }
        Ok(())
    }

    #[test]
    fn rejects_damaged_interfaces() {
        for s in [
            "entity a is end b;",
            "entity a is port(a,A:bit); end;",
            "entity a is port (p:out); end;",
            "entity a is port (p: in bit; end;",
            "-- entity a is end;",
        ] {
            assert!(Design::parse(s.as_bytes()).is_err());
        }
    }
}
