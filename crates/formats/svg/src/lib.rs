//! `SVG drawing` import and export boundary (TIARA-8a4.36.47).
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "svg",
    name: "SVG drawing",
    extensions: &["svg"],
};

use resvg::tiny_skia::{Pixmap, Transform};
pub use resvg::usvg::{self, roxmltree};
use std::io::{self, Write};
use tiara_format_ports::{Export, Import, ImportMapper, Raster};

const NS: &str = "http://www.w3.org/2000/svg";

/// Source XML and a read-only, namespace-aware view. Keeping the original
/// preserves units, metadata, comments, unknown attributes and element order.
///
/// This is untrusted markup. Never splice it into a page or application DOM.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Document(String);

fn parse(source: &str) -> io::Result<roxmltree::Document<'_>> {
    if source.len() > 32 * 1024 * 1024 {
        return Err(invalid("SVG exceeds 32 MiB"));
    }
    let xml = roxmltree::Document::parse_with_options(
        source,
        roxmltree::ParsingOptions {
            allow_dtd: false,
            nodes_limit: 250_000,
        },
    )
    .map_err(invalid)?;
    if !xml.root_element().has_tag_name((NS, "svg")) {
        return Err(invalid("Expected an SVG namespace and root"));
    }
    if xml.descendants().any(|n| n.ancestors().nth(128).is_some()) {
        return Err(invalid("SVG nesting limit reached"));
    }
    Ok(xml)
}

fn invalid(reason: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, reason)
}

impl Document {
    /// # Errors
    /// Requires a bounded UTF-8 SVG document without DTD entities.
    pub fn new<'a>(source: impl Into<std::borrow::Cow<'a, str>>) -> io::Result<Self> {
        let source = source.into();
        parse(&source)?;
        Ok(Self(source.into_owned()))
    }

    /// # Errors
    /// Reports XML parser errors.
    pub fn xml(&self) -> io::Result<roxmltree::Document<'_>> {
        parse(&self.0)
    }

    #[must_use]
    pub fn source(&self) -> &str {
        &self.0
    }

    /// Resolve vector geometry in CSS pixels. This is a lossy preview. Only
    /// the original document preserves editable labels and application metadata.
    /// # Errors
    /// Rejects active content, external resources and unsupported effects.
    pub fn tree(&self) -> io::Result<usvg::Tree> {
        let xml = self.xml()?;
        let mut text = false;
        for node in xml.descendants().filter(roxmltree::Node::is_element) {
            let name = node.tag_name().name();
            if matches!(
                name,
                "script"
                    | "image"
                    | "foreignObject"
                    | "filter"
                    | "animate"
                    | "animateMotion"
                    | "animateTransform"
                    | "set"
            ) || node.attributes().any(|a| {
                a.name().starts_with("on") || (a.name() == "href" && !a.value().starts_with('#'))
            }) {
                return Err(invalid(format!(
                    "Unsupported SVG preview element or reference on {name}"
                )));
            }
            text |= name == "text";
        }
        let mut options = usvg::Options {
            image_href_resolver: usvg::ImageHrefResolver {
                resolve_data: Box::new(|_, _, _| None),
                resolve_string: Box::new(|_, _| None),
            },
            ..usvg::Options::default()
        };
        if text {
            options.fontdb_mut().load_system_fonts();
        }
        usvg::Tree::from_xmltree(&xml, &options).map_err(invalid)
    }
}

pub struct Svg;
impl Import<Document> for Svg {
    type Error = io::Error;
    fn import(&self, bytes: &[u8]) -> io::Result<Document> {
        Document::new(std::str::from_utf8(bytes).map_err(invalid)?)
    }
}
impl Export<Document> for Svg {
    type Error = io::Error;
    fn export(&self, doc: &Document, out: &mut dyn Write) -> io::Result<()> {
        out.write_all(doc.source().as_bytes())
    }
}

/// A separate writer for normalized vector trees. This can outline text
/// and remove metadata, unlike exporting the original document.
impl Export<usvg::Tree> for Svg {
    type Error = io::Error;
    fn export(&self, tree: &usvg::Tree, out: &mut dyn Write) -> io::Result<()> {
        out.write_all(tree.to_string(&usvg::WriteOptions::default()).as_bytes())
    }
}

/// Natural-size preview with straight alpha, matching the raster adapters.
pub struct PreviewMapper;
impl ImportMapper<Document, Raster> for PreviewMapper {
    type Error = io::Error;
    fn to_model(&self, doc: &Document) -> io::Result<Raster> {
        let tree = doc.tree()?;
        let size = tree.size().to_int_size();
        let (w, h) = (size.width(), size.height());
        Raster::check_size(w, h)?;
        let mut pixels = Pixmap::new(w, h).ok_or_else(|| invalid("Invalid SVG dimensions"))?;
        resvg::render(&tree, Transform::identity(), &mut pixels.as_mut());
        let rgba = pixels
            .pixels()
            .iter()
            .flat_map(|p| {
                let c = p.demultiply();
                [c.red(), c.green(), c.blue(), c.alpha()]
            })
            .collect();
        Raster::new(w, h, rgba)
    }
}
