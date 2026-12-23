//! `WEBENCH schematic SVG` import boundary (TIARA-8a4.36.35).
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "webench-svg",
    name: "WEBENCH schematic SVG",
    extensions: &["svg"],
};

use std::io::{self, Write};
use tiara_format_ports::{Export, Import, ImportMapper, Raster};
use tiara_format_svg::{Document, PreviewMapper, Svg};

/// Drawing-level import. Text and groups retain source order and identity.
/// No nets or pin associations are inferred from visual intersections.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Schematic {
    drawing: Document,
    labels: Vec<Label>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Label {
    pub id: Option<String>,
    /// Identified groups, outermost first.
    pub groups: Vec<String>,
    /// Raw SVG coordinates can be lists or lengths with units.
    pub x: Option<String>,
    pub y: Option<String>,
    pub text: String,
}

impl Schematic {
    #[must_use]
    pub const fn drawing(&self) -> &Document {
        &self.drawing
    }
    #[must_use]
    pub fn labels(&self) -> &[Label] {
        &self.labels
    }
}

pub struct WebenchSvg;
const NS: &str = "http://www.w3.org/2000/svg";
impl Import<Schematic> for WebenchSvg {
    type Error = io::Error;
    fn import(&self, bytes: &[u8]) -> io::Result<Schematic> {
        let drawing = Svg.import(bytes)?;
        let xml = drawing.xml()?;
        let mut labels = Vec::new();
        // A single long group identifier can be shared by thousands of labels.
        let mut group_budget = 32 * 1024 * 1024_usize;
        for node in xml.descendants().filter(|n| n.has_tag_name((NS, "text"))) {
            if node
                .ancestors()
                .any(|g| g.has_tag_name((NS, "defs")) || g.has_tag_name((NS, "symbol")))
            {
                continue;
            }
            if node
                .ancestors()
                .skip(1)
                .any(|g| g.has_tag_name((NS, "text")))
            {
                return Err(io::Error::other("Nested SVG text elements"));
            }
            let mut groups = Vec::new();
            for id in node
                .ancestors()
                .filter(|g| g.has_tag_name((NS, "g")))
                .filter_map(|g| g.attribute("id"))
            {
                group_budget = group_budget
                    .checked_sub(id.len() + size_of::<String>())
                    .ok_or_else(|| io::Error::other("Too much SVG group data"))?;
                groups.push(id.to_owned());
            }
            groups.reverse();
            labels.push(Label {
                groups,
                id: node.attribute("id").map(str::to_owned),
                x: node.attribute("x").map(str::to_owned),
                y: node.attribute("y").map(str::to_owned),
                text: node
                    .descendants()
                    .filter(|n| {
                        n.is_text()
                            && !n.ancestors().any(|g| {
                                g.has_tag_name((NS, "title")) || g.has_tag_name((NS, "desc"))
                            })
                    })
                    .filter_map(|t| t.text())
                    .collect(),
            });
        }
        Ok(Schematic { drawing, labels })
    }
}
impl Export<Schematic> for WebenchSvg {
    type Error = io::Error;
    fn export(&self, model: &Schematic, out: &mut dyn Write) -> io::Result<()> {
        Svg.export(model.drawing(), out)
    }
}
impl ImportMapper<Schematic, Raster> for WebenchSvg {
    type Error = io::Error;
    fn to_model(&self, model: &Schematic) -> io::Result<Raster> {
        PreviewMapper.to_model(model.drawing())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grouped_labels_preserve_order_units_and_source() -> io::Result<()> {
        let data = br#"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="40">
            <defs><text>template</text></defs>
            <g id="sheet"><g id="part" transform="translate(2 8)">
                <text id="ref" x="1mm" y="12"><title>reference</title>R<tspan>12</tspan></text>
                <text>R &amp; C</text></g></g><path d="M1 1L12 12" stroke="black"/>
            </svg>"#;
        let s = WebenchSvg.import(data)?;
        assert_eq!(s.labels().len(), 2);
        let label = &s.labels()[0];
        assert_eq!(label.groups, ["sheet", "part"]);
        assert_eq!(label.text, "R12");
        assert_eq!(label.x.as_deref(), Some("1mm"));
        assert_eq!(s.labels()[1].text, "R & C");
        let mut copy = Vec::new();
        WebenchSvg.export(&s, &mut copy)?;
        assert_eq!(copy, data);
        assert!(WebenchSvg.import(b"<html/>").is_err());
        assert!(
            WebenchSvg
                .import(br#"<svg xmlns="http://www.w3.org/2000/svg"><text><text/></text></svg>"#)
                .is_err()
        );
        Ok(())
    }
}
