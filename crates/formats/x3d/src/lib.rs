//! `X3D scene` export boundary (TIARA-8a4.36.60).
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "x3d",
    name: "X3D scene",
    extensions: &["x3d"],
};

use std::io::{self, Write};
use tiara_format_ports::{Export, ExportMapper, Import, ImportMapper};
pub use tiara_scene::{Placements, Scene, Value};

mod mapping;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Document {
    pub version: String,
    pub profile: String,
    pub head: Vec<Element>,
    pub roots: Vec<Element>,
}

/// Ordered XML fields for a static scene, independent of the node table.
/// The record layer retains unfamiliar elements and attributes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Element {
    pub name: String,
    pub attributes: Vec<(String, String)>,
    pub children: Vec<Self>,
}

fn invalid(s: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, s)
}

impl Element {
    #[must_use]
    pub fn attribute(&self, key: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }

    fn from_xml(node: roxmltree::Node<'_, '_>, depth: u8) -> io::Result<Self> {
        if depth > 68 {
            return Err(invalid("Excessive X3D element nesting"));
        }
        if node.tag_name().namespace().is_some()
            || node.attributes().any(|a| a.namespace().is_some())
        {
            return Err(invalid("Unsupported namespaced X3D content"));
        }
        let mut children = Vec::new();
        for child in node.children() {
            if child.is_element() {
                children.push(Self::from_xml(child, depth + 1)?);
            } else if child.is_text() && child.text().is_some_and(|s| !s.trim().is_empty()) {
                return Err(invalid("Unexpected X3D text content"));
            }
        }
        Ok(Self {
            name: node.tag_name().name().into(),
            attributes: node
                .attributes()
                .map(|a| (a.name().into(), a.value().into()))
                .collect(),
            children,
        })
    }

    fn write(&self, out: &mut Vec<u8>, depth: u8) -> io::Result<()> {
        if depth > 68 {
            return Err(invalid("Excessive X3D element nesting"));
        }
        write!(out, "<{}", self.name)?;
        for (key, value) in &self.attributes {
            write!(out, " {key}=\"{}\"", escape(value))?;
        }
        if self.children.is_empty() {
            out.extend(b"/>\n");
        } else {
            out.extend(b">\n");
            for child in &self.children {
                child.write(out, depth + 1)?;
            }
            writeln!(out, "</{}>", self.name)?;
        }
        Ok(())
    }
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\r', "&#13;")
        .replace('\n', "&#10;")
        .replace('\t', "&#9;")
}

impl Document {
    /// # Errors
    /// Requires a version, profile and a single Scene. No URL is fetched.
    pub fn decode(bytes: &[u8]) -> io::Result<Self> {
        let xml = roxmltree::Document::parse(std::str::from_utf8(bytes).map_err(io::Error::other)?)
            .map_err(io::Error::other)?;
        let root = xml.root_element();
        if !root.has_tag_name("X3D") || root.tag_name().namespace().is_some() {
            return Err(invalid("Expected X3D root"));
        }
        let version = root
            .attribute("version")
            .ok_or_else(|| invalid("Missing X3D version"))?
            .to_owned();
        let profile = root
            .attribute("profile")
            .ok_or_else(|| invalid("Missing X3D profile"))?
            .to_owned();
        if root.attributes().any(|a| {
            !matches!(
                a.name(),
                "profile" | "version" | "noNamespaceSchemaLocation"
            )
        }) {
            return Err(invalid("Unsupported X3D root attribute"));
        }
        let mut head = Vec::new();
        let mut roots = None;
        let mut has_head = false;
        for child in root.children() {
            if !child.is_element() {
                if child.is_text() && child.text().is_some_and(|s| !s.trim().is_empty()) {
                    return Err(invalid("Unexpected X3D text"));
                }
                continue;
            }
            let element = Element::from_xml(child, 0)?;
            if !element.attributes.is_empty() {
                return Err(invalid("Unexpected X3D container attributes"));
            }
            match element.name.as_str() {
                "head" if !has_head && roots.is_none() => {
                    head = element.children;
                    has_head = true;
                }
                "Scene" if roots.is_none() => roots = Some(element.children),
                _ => return Err(invalid("Invalid X3D document structure")),
            }
        }
        Ok(Self {
            version,
            profile,
            head,
            roots: roots.ok_or_else(|| invalid("Missing X3D Scene"))?,
        })
    }

    /// # Errors
    /// Rejects invalid XML names and characters before publishing bytes.
    pub fn encode(&self) -> io::Result<Vec<u8>> {
        let mut bytes = Vec::new();
        writeln!(
            bytes,
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<X3D version=\"{}\" profile=\"{}\">",
            escape(&self.version),
            escape(&self.profile)
        )?;
        if !self.head.is_empty() {
            bytes.extend(b"<head>\n");
            for item in &self.head {
                item.write(&mut bytes, 1)?;
            }
            bytes.extend(b"</head>\n");
        }
        bytes.extend(b"<Scene>\n");
        for item in &self.roots {
            item.write(&mut bytes, 1)?;
        }
        bytes.extend(b"</Scene>\n</X3D>\n");
        if Self::decode(&bytes)? != *self {
            return Err(invalid("Lossy X3D XML"));
        }
        Ok(bytes)
    }
}

pub struct X3d;
impl Import<Scene> for X3d {
    type Error = io::Error;
    fn import(&self, bytes: &[u8]) -> io::Result<Scene> {
        self.to_model(&Document::decode(bytes)?)
    }
}
impl Export<Scene> for X3d {
    type Error = io::Error;
    fn export(&self, scene: &Scene, out: &mut dyn Write) -> io::Result<()> {
        let bytes = self.to_record(scene)?.encode()?;
        self.import(&bytes)?;
        out.write_all(&bytes)
    }
}
