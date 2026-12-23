//! `VRML scene` import and export boundary (TIARA-8a4.36.61).
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "vrml",
    name: "VRML scene",
    extensions: &["wrl", "vrml"],
};

use std::collections::BTreeSet;
use std::io::{self, Write};
use tiara_format_ports::{Export, Import};
use tiara_scene::{NodeId, authored, lexical, lookup, validate, x3d::vrml97::Parser};
pub use tiara_scene::{Placements, Scene, Value};

pub struct Vrml;

fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

// Bound recursion before the external parser descends through a node body.
fn delimiters(text: &str) -> io::Result<()> {
    let mut stack = Vec::new();
    let mut chars = text.chars();
    while let Some(ch) = chars.next() {
        match ch {
            '#' => {
                chars.by_ref().find(|c| matches!(c, '\n' | '\r'));
            }
            '"' => loop {
                match chars.next() {
                    Some('"') => break,
                    Some('\\') => {
                        chars.next();
                    }
                    None => return Err(invalid("Unterminated VRML string")),
                    _ => {}
                }
            },
            '{' | '[' => {
                stack.push(ch);
                if stack.len() > 96 {
                    return Err(invalid("VRML nesting too deep"));
                }
            }
            '}' if stack.pop() != Some('{') => return Err(invalid("Mismatched VRML brace")),
            ']' if stack.pop() != Some('[') => return Err(invalid("Mismatched VRML bracket")),
            _ => {}
        }
    }
    if stack.is_empty() {
        Ok(())
    } else {
        Err(invalid("Incomplete VRML scene"))
    }
}

impl Import<Scene> for Vrml {
    type Error = io::Error;
    fn import(&self, bytes: &[u8]) -> io::Result<Scene> {
        let text = std::str::from_utf8(bytes)
            .map_err(io::Error::other)?
            .trim_start_matches('\u{feff}');
        let mut header = text
            .lines()
            .next()
            .unwrap_or_default()
            .split_ascii_whitespace();
        if !header.by_ref().take(3).eq(["#VRML", "V2.0", "utf8"]) {
            return Err(invalid("Expected VRML97 header"));
        }
        delimiters(text)?;
        let scene = Parser::new(text, "")
            .parse()
            .map_err(|e| io::Error::other(e.to_string()))?;
        validate(&scene)?;
        Ok(scene)
    }
}

fn name_ok(name: &str) -> bool {
    !name.is_empty()
        && !name
            .contains(|c: char| c.is_control() || c.is_whitespace() || "{}[],#\"\\.".contains(c))
}

fn write_node(
    scene: &Scene,
    node: Option<NodeId>,
    seen: &mut BTreeSet<NodeId>,
    out: &mut Vec<u8>,
) -> io::Result<()> {
    let Some(id) = node else {
        return out.write_all(b"NULL\n");
    };
    let entry = lookup(scene, id)?;
    if !entry.name.is_empty() {
        if !name_ok(&entry.name) {
            return Err(invalid("Invalid VRML DEF name"));
        }
        if !seen.insert(id) {
            return writeln!(out, "USE {}", entry.name);
        }
        write!(out, "DEF {} ", entry.name)?;
    } else if !seen.insert(id) {
        return Err(invalid("Shared VRML nodes need a DEF name"));
    }
    let kind = scene.type_name(id);
    writeln!(out, "{kind} {{")?;
    for f in authored(scene, id)? {
        let name = match (kind.as_str(), f.name.as_str()) {
            ("Switch", "children") => "choice",
            ("LOD", "children") => "level",
            (_, name) => name,
        };
        if !name_ok(name) {
            return Err(invalid("Invalid VRML field name"));
        }
        write!(out, "{name} ")?;
        match &f.value {
            Value::SFNode(child) => write_node(scene, *child, seen, out)?,
            Value::MFNode(list) => {
                out.extend(b"[\n");
                for child in list {
                    write_node(scene, *child, seen, out)?;
                }
                out.extend(b"]\n");
            }
            value => writeln!(out, "{}", lexical(value))?,
        }
    }
    out.extend(b"}\n");
    Ok(())
}

impl Export<Scene> for Vrml {
    type Error = io::Error;
    fn export(&self, scene: &Scene, out: &mut dyn Write) -> io::Result<()> {
        validate(scene)?;
        if !scene.meta.is_empty() {
            return Err(invalid("VRML97 cannot retain X3D metadata statements"));
        }
        // The upstream whole-scene serializer emits an X3D Classic header.
        // Write the VRML97 framing here and use its typed field serializer.
        let mut bytes = b"#VRML V2.0 utf8\n".to_vec();
        let mut seen = BTreeSet::new();
        for root in &scene.contexts[0].root_nodes {
            write_node(scene, *root, &mut seen, &mut bytes)?;
        }
        self.import(&bytes)?;
        out.write_all(&bytes)
    }
}
