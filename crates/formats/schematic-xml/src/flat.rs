//! Fresh flat documents. Relaying an existing template uses its original XML.
use super::{Component, Item, MAX_BYTES, Point, Schematic, Text, Wire, Xml, invalid};
use roxmltree::Node;
use std::io;
use tiara_format_ports::Import;

impl Text {
    #[must_use]
    pub const fn plain(at: Point, content: String) -> Self {
        Self {
            id: None,
            position: Some(at),
            content,
            kind: None,
            font_name: None,
            font_size: None,
            has_svg: false,
            content_range: None,
        }
    }
}

impl Schematic {
    /// Build a new UTF-8 schematic and validate the same record grammar as import.
    /// # Errors
    /// Refuses unrepresentable records, malformed text and oversized output.
    pub fn from_items(items: &[Item]) -> io::Result<Self> {
        let mut out = Writer(String::from(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<schematic>\n  <circuit>\n",
        ));
        for item in items {
            match item {
                Item::Component(c) => out.component(c)?,
                Item::Wire(w) => out.wire(w)?,
                Item::Text(t) => out.note(t)?,
                Item::Other(tag) => {
                    return Err(invalid(&format!("Unsupported schematic element {tag}")));
                }
            }
        }
        out.push("  </circuit>\n</schematic>\n")?;
        Xml.import(out.0.as_bytes())
    }

    /// Reject extensions that only a source-preserving template can retain.
    /// # Errors
    /// Indicates the first unsupported element or attribute.
    pub fn check_flat(&self) -> io::Result<()> {
        self.projection_error
            .as_deref()
            .map_or(Ok(()), |why| Err(invalid(why)))
    }
}

// Inspect while the XML tree is available. The normal reader still preserves
// unknown properties, graphics and settings for template editing.
pub fn unsupported(root: Node<'_, '_>) -> Option<String> {
    for node in root.descendants().filter(Node::is_element) {
        let name = node.tag_name().name();
        let parent = node.parent_element().map(|p| p.tag_name().name());
        let keys: &[&str] = match (parent, name) {
            (None, "schematic") => &["language"],
            (Some("schematic"), "circuit") | (Some("component"), "image") => &[],
            (Some("circuit"), "component") => &[
                "typeid",
                "type",
                "position",
                "orientation",
                "mirrored",
                "refid",
                "groupid",
            ],
            (Some("component"), "parameter") => &["idx", "type", "value"],
            (Some("image"), "label") => &["textroot", "text"],
            (Some("circuit"), "wire") => &["points", "groupid", "start", "stop"],
            (Some("circuit"), "text") => &["position", "id", "type", "fontname", "fontsize"],
            _ => return Some(format!("Unsupported schematic XML element <{name}>.")),
        };
        if node.tag_name().namespace().is_some() {
            return Some(format!("Unsupported XML namespace on <{name}>."));
        }
        for a in node.attributes() {
            if a.namespace().is_some() || !keys.contains(&a.name()) {
                return Some(format!(
                    "Unsupported schematic XML attribute {} on <{name}>.",
                    a.name()
                ));
            }
        }
        if name != "text"
            && node
                .children()
                .any(|child| child.is_text() && child.text().is_some_and(|s| !s.trim().is_empty()))
        {
            return Some(format!("Unexpected text in <{name}>."));
        }
        if name == "component" && node.children().filter(|n| n.has_tag_name("image")).count() > 1
            || name == "image" && node.children().filter(|n| n.has_tag_name("label")).count() > 1
            || name == "label"
                && node.has_attribute("textroot")
                && node.has_attribute("text")
                && node.attribute("textroot") != node.attribute("text")
        {
            return Some("Ambiguous schematic XML component label.".into());
        }
    }
    None
}

struct Writer(String);
impl Writer {
    fn push(&mut self, s: &str) -> io::Result<()> {
        if s.len() > MAX_BYTES - self.0.len() {
            return Err(invalid("Schematic XML too large"));
        }
        self.0.push_str(s);
        Ok(())
    }

    fn escaped(&mut self, value: &str) -> io::Result<()> {
        let mut start = 0;
        for (i, c) in value.char_indices() {
            let code = match c {
                '&' => "&amp;",
                '<' => "&lt;",
                '>' => "&gt;",
                '"' => "&quot;",
                '\r' => "&#13;",
                '\n' => "&#10;",
                '\t' => "&#9;",
                _ => continue,
            };
            self.push(&value[start..i])?;
            self.push(code)?;
            start = i + c.len_utf8();
        }
        self.push(&value[start..])
    }

    fn attribute(&mut self, key: &str, value: Option<&str>) -> io::Result<()> {
        if let Some(value) = value {
            self.push(" ")?;
            self.push(key)?;
            self.push("=\"")?;
            self.escaped(value)?;
            self.push("\"")?;
        }
        Ok(())
    }

    fn position(&mut self, at: Point) -> io::Result<()> {
        self.push(&format!(" position=\"{},{}\"", at.x, at.y))
    }

    fn note(&mut self, t: &Text) -> io::Result<()> {
        if t.has_svg {
            return Err(invalid("SVG notes require the original XML template"));
        }
        self.push("    <text")?;
        self.attribute("id", t.id.as_deref())?;
        if let Some(at) = t.position {
            self.position(at)?;
        }
        self.attribute("type", t.kind.as_deref())?;
        self.attribute("fontname", t.font_name.as_deref())?;
        self.attribute("fontsize", t.font_size.as_deref())?;
        self.push(">")?;
        self.escaped(&t.content)?;
        self.push("</text>\n")
    }

    fn component(&mut self, c: &Component) -> io::Result<()> {
        if c.subcircuit {
            return Err(invalid("Subcircuits require a hierarchy mapping"));
        }
        self.push(&format!(
            "    <component typeid=\"{}\" orientation=\"{}\" mirrored=\"{}\"",
            c.type_id,
            c.orientation,
            u8::from(c.mirrored)
        ))?;
        self.position(c.position)?;
        self.attribute("type", Some(&c.kind))?;
        self.attribute("refid", c.reference.as_deref())?;
        self.attribute("groupid", c.group.as_deref())?;
        self.push(">\n")?;
        for p in &c.parameters {
            self.push("      <parameter")?;
            self.attribute("idx", p.index.as_deref())?;
            self.attribute("type", p.kind.as_deref())?;
            self.attribute("value", p.value.as_deref())?;
            self.push("/>\n")?;
        }
        if let Some(label) = &c.label {
            self.push("      <image><label")?;
            self.attribute("textroot", Some(label))?;
            self.push("/></image>\n")?;
        }
        self.push("    </component>\n")
    }

    fn wire(&mut self, w: &Wire) -> io::Result<()> {
        self.push("    <wire points=\"")?;
        for (index, p) in w.points.iter().enumerate() {
            if index > 0 {
                self.push(",")?;
            }
            self.push(&format!("{},{}", p.x, p.y))?;
        }
        self.push("\"")?;
        self.attribute("groupid", w.group.as_deref())?;
        self.attribute("start", w.start.as_deref())?;
        self.attribute("stop", w.stop.as_deref())?;
        self.push("/>\n")
    }
}
