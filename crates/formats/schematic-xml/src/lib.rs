//! `Schematic XML` import and export boundary (TIARA-8a4.36.40).
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "schematic-xml",
    name: "Schematic XML",
    extensions: &["xml"],
};

use roxmltree::{Document, Node, ParsingOptions};
use std::collections::BTreeSet;
use std::io::{self, Write};
use std::ops::Range;
use tiara_format_ports::{Export, Import};

mod flat;

pub const MAX_BYTES: usize = 32 * 1024 * 1024;

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Component {
    pub position: Point,
    pub orientation: u16,
    pub mirrored: bool,
    pub type_id: u16,
    pub kind: String,
    pub reference: Option<String>,
    pub label: Option<String>,
    pub group: Option<String>,
    pub subcircuit: bool,
    pub parameters: Vec<Parameter>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Parameter {
    pub index: Option<String>,
    pub kind: Option<String>,
    pub value: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Wire {
    pub points: Vec<Point>,
    pub group: Option<String>,
    pub start: Option<String>,
    pub stop: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Text {
    pub id: Option<String>,
    pub position: Option<Point>,
    pub content: String,
    pub kind: Option<String>,
    pub font_name: Option<String>,
    pub font_size: Option<String>,
    pub has_svg: bool,
    content_range: Option<Range<usize>>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Item {
    Component(Component),
    Wire(Wire),
    Text(Text),
    Other(String),
}

/// The original UTF-8 bytes carry visual data, extensions and formatting.
/// Only direct circuit children participate in the flat-sheet projection.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Schematic {
    xml: String,
    projection_error: Option<String>,
    translation: bool,
    language: Option<String>,
    items: Vec<Item>,
}

fn attr(node: Node<'_, '_>, key: &str) -> Option<String> {
    node.attribute(key).map(str::to_owned)
}

fn points(input: &str) -> io::Result<Vec<Point>> {
    // The recovered reader consumes alternating signed coordinates.
    // Keep the original delimiter and spelling in the source document.
    if input.split([',', ';']).any(|s| s.trim().is_empty()) {
        return Err(invalid("Missing schematic coordinate"));
    }
    let mut tokens = input
        .split([',', ';'])
        .flat_map(str::split_ascii_whitespace);
    let mut result = Vec::new();
    let number = |s: &str| {
        s.parse::<i32>()
            .map_err(|_| invalid("Invalid schematic coordinate"))
    };
    while let Some(x) = tokens.next() {
        let y = tokens
            .next()
            .ok_or_else(|| invalid("Unpaired schematic coordinate"))?;
        result.push(Point {
            x: number(x)?,
            y: number(y)?,
        });
    }
    Ok(result)
}

fn position(s: &str) -> io::Result<Point> {
    match points(s)?.as_slice() {
        [at] => Ok(*at),
        _ => Err(invalid("Expected one schematic position")),
    }
}

fn component(node: Node<'_, '_>) -> io::Result<Component> {
    let orientation = match node.attribute("orientation").unwrap_or("0") {
        "0" => 0,
        "90" => 90,
        "180" => 180,
        "270" => 270,
        _ => return Err(invalid("Expected a quarter turn")),
    };
    let mirrored = match node.attribute("mirrored").unwrap_or("0") {
        "0" => false,
        "1" => true,
        _ => return Err(invalid("Invalid schematic mirror flag")),
    };
    let label = node
        .children()
        .find(|c| c.has_tag_name("image"))
        .and_then(|image| image.children().find(|c| c.has_tag_name("label")))
        .and_then(|label| attr(label, "textroot").or_else(|| attr(label, "text")));
    Ok(Component {
        position: position(node.attribute("position").unwrap_or_default())?,
        type_id: node
            .attribute("typeid")
            .and_then(|s| s.parse().ok())
            .ok_or_else(|| invalid("Missing or invalid schematic type ID"))?,
        kind: attr(node, "type").unwrap_or_default(),
        reference: attr(node, "refid"),
        label,
        orientation,
        mirrored,
        group: attr(node, "groupid"),
        subcircuit: node.children().any(|c| c.has_tag_name("subcircuit")),
        parameters: node
            .children()
            .filter(|c| c.has_tag_name("parameter"))
            .map(|p| Parameter {
                index: attr(p, "idx"),
                kind: attr(p, "type"),
                value: attr(p, "value"),
            })
            .collect(),
    })
}

fn wire(node: Node<'_, '_>) -> io::Result<Wire> {
    let points = points(node.attribute("points").unwrap_or_default())?;
    if points.len() < 2
        || points
            .iter()
            .any(|p| i16::try_from(p.x).is_err() || i16::try_from(p.y).is_err())
    {
        return Err(invalid(
            "Expected a wire with at least two signed 16-bit points",
        ));
    }
    Ok(Wire {
        points,
        group: attr(node, "groupid"),
        start: attr(node, "start"),
        stop: attr(node, "stop"),
    })
}

fn text(node: Node<'_, '_>) -> io::Result<Text> {
    let mut nodes = node.children().filter(Node::is_text);
    let first = nodes.next();
    let mut content = first.and_then(|t| t.text()).unwrap_or_default().to_owned();
    let mut content_range = first.map(|t| t.range());
    for more in nodes {
        content.push_str(more.text().unwrap_or_default());
        content_range = None;
    }
    Ok(Text {
        id: attr(node, "id"),
        position: node.attribute("position").map(position).transpose()?,
        content,
        content_range,
        kind: attr(node, "type"),
        font_name: attr(node, "fontname"),
        font_size: attr(node, "fontsize"),
        has_svg: node.children().any(|c| c.has_tag_name("svg")),
    })
}

// An overlay has no electrical objects or positions. SVG is an independent
// rendering of the source language, never a source of translated paragraphs.
fn translation(root: Node<'_, '_>, circuit: Node<'_, '_>) -> bool {
    let structural = |n: Node<'_, '_>| {
        n.tag_name().namespace().is_none()
            && !n
                .children()
                .any(|child| child.is_text() && child.text().is_some_and(|s| !s.trim().is_empty()))
    };
    structural(root)
        && structural(circuit)
        && root.children().filter(Node::is_element).count() == 1
        && circuit.children().any(|n| n.is_element())
        && circuit.children().filter(Node::is_element).all(|n| {
            n.has_tag_name("text")
                && n.tag_name().namespace().is_none()
                && !n.has_attribute("position")
                && n.attribute("id").is_some_and(|id| !id.trim().is_empty())
                && n.attribute("type").is_none_or(|kind| kind == "1")
                && n.children()
                    .filter(Node::is_element)
                    .all(|child| child.has_tag_name("svg"))
                && n.children().filter(Node::is_element).count() <= 1
                && n.children().any(|child| {
                    child.is_text() && child.text().is_some_and(|s| !s.trim().is_empty())
                })
        })
}

impl Schematic {
    /// True for a text-only language overlay requiring an existing native sheet.
    #[must_use]
    pub const fn is_translation(&self) -> bool {
        self.translation
    }

    #[must_use]
    pub fn language(&self) -> Option<&str> {
        self.language.as_deref()
    }

    #[must_use]
    pub fn items(&self) -> &[Item] {
        &self.items
    }

    pub fn texts(&self) -> impl Iterator<Item = &Text> {
        self.items.iter().filter_map(|item| {
            if let Item::Text(t) = item {
                Some(t)
            } else {
                None
            }
        })
    }

    /// Replace the direct text of each note, in source order. The localized
    /// examples carry an independent SVG rendition of the source language.
    /// Keep that graphic, styles, extensions and coordinates untouched.
    /// # Errors
    /// Requires one replacement per note and a contiguous editable text node.
    pub fn with_texts(&self, replacements: &[&str]) -> io::Result<Self> {
        if self.texts().count() != replacements.len() {
            return Err(invalid("Schematic text count changed"));
        }
        let mut xml = String::new();
        let mut cursor = 0;
        for (t, &value) in self.texts().zip(replacements) {
            if t.content == value {
                continue;
            }
            let range = t
                .content_range
                .clone()
                .ok_or_else(|| invalid("Missing or fragmented schematic text"))?;
            let old = &self.xml[range.clone()];
            if value.len() > MAX_BYTES || value.contains('\r') {
                return Err(invalid(
                    "Use LF line endings in schematic text within the size limit",
                ));
            }
            xml.push_str(&self.xml[cursor..range.start]);
            if old.starts_with("<![CDATA[") && old.ends_with("]]>") && !value.contains("]]>") {
                xml.push_str("<![CDATA[");
                xml.push_str(value);
                xml.push_str("]]>");
            } else {
                xml.push_str(
                    &value
                        .replace('&', "&amp;")
                        .replace('<', "&lt;")
                        .replace('>', "&gt;"),
                );
            }
            if xml.len() > MAX_BYTES {
                return Err(invalid("Schematic XML too large"));
            }
            cursor = range.end;
        }
        xml.push_str(&self.xml[cursor..]);
        let result = Xml.import(xml.as_bytes())?;
        if result
            .texts()
            .map(|t| t.content.as_str())
            .ne(replacements.iter().copied())
        {
            return Err(invalid("Text cannot be represented in schematic XML"));
        }
        Ok(result)
    }
}

pub struct Xml;

impl Import<Schematic> for Xml {
    type Error = io::Error;
    fn import(&self, bytes: &[u8]) -> io::Result<Schematic> {
        if bytes.len() > MAX_BYTES {
            return Err(invalid("Schematic XML too large"));
        }
        let xml =
            std::str::from_utf8(bytes).map_err(|_| invalid("Expected UTF-8 schematic XML"))?;
        let document = Document::parse_with_options(
            xml,
            ParsingOptions {
                allow_dtd: false,
                nodes_limit: 500_000,
            },
        )
        .map_err(|_| invalid("Invalid schematic XML"))?;
        let root = document.root_element();
        let mut circuits = root.children().filter(|n| n.has_tag_name("circuit"));
        let circuit = circuits
            .next()
            .ok_or_else(|| invalid("Missing schematic circuit"))?;
        if !root.has_tag_name("schematic") || circuits.next().is_some() {
            return Err(invalid("Expected one schematic circuit"));
        }
        let mut ids = BTreeSet::new();
        let mut items = Vec::new();
        for n in circuit.children().filter(Node::is_element) {
            let item = if n.has_tag_name("text") {
                if let Some(id) = n.attribute("id")
                    && (id.is_empty() || !ids.insert(id))
                {
                    return Err(invalid("Duplicate or empty schematic text ID"));
                }
                Item::Text(text(n)?)
            } else if n.has_tag_name("component") {
                Item::Component(component(n)?)
            } else if n.has_tag_name("wire") {
                Item::Wire(wire(n)?)
            } else {
                Item::Other(n.tag_name().name().to_owned())
            };
            items.push(item);
        }
        Ok(Schematic {
            xml: xml.to_owned(),
            projection_error: flat::unsupported(root),
            translation: translation(root, circuit),
            language: attr(root, "language"),
            items,
        })
    }
}

impl Export<Schematic> for Xml {
    type Error = io::Error;
    fn export(&self, model: &Schematic, out: &mut dyn Write) -> io::Result<()> {
        out.write_all(model.xml.as_bytes())
    }
}
