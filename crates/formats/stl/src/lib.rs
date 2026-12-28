//! `STL mesh` import and export boundary (TIARA-8a4.36.58).
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

mod preview;
pub use preview::MeshMapper;

pub const FORMAT: Format = Format {
    id: "stl",
    name: "STL mesh",
    extensions: &["stl"],
};

use std::io::{self, Write};
use tiara_format_ports::{Export, Import};

/// STL stores vertex winding and the supplied normal independently.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Triangle<T> {
    pub normal: [T; 3],
    pub vertices: [[T; 3]; 3],
}

impl<T> Triangle<T> {
    fn vectors(&self) -> impl Iterator<Item = &[T; 3]> {
        std::iter::once(&self.normal).chain(&self.vertices)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Solid {
    pub name: String,
    pub facets: Vec<Triangle<f64>>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BinaryFacet {
    pub triangle: Triangle<f32>,
    /// Vendor-dependent. Never infer a color convention from these bits.
    pub attribute: u16,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Document {
    Ascii(Vec<Solid>),
    Binary {
        header: [u8; 80],
        facets: Vec<BinaryFacet>,
    },
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.to_owned())
}

fn binary_facet(bytes: &[u8; 50]) -> BinaryFacet {
    let vector = |at: usize| {
        std::array::from_fn(|i| {
            let start = at + 4 * i;
            f32::from_le_bytes(std::array::from_fn(|j| bytes[start + j]))
        })
    };
    BinaryFacet {
        triangle: Triangle {
            normal: vector(0),
            vertices: [vector(12), vector(24), vector(36)],
        },
        attribute: u16::from_le_bytes([bytes[48], bytes[49]]),
    }
}

fn keyword<'a>(line: &'a str, word: &str) -> Option<&'a str> {
    let tail = line.strip_prefix(word)?;
    (tail.is_empty() || tail.starts_with(char::is_whitespace)).then(|| tail.trim())
}

fn vector(line: &str, word: &str) -> io::Result<[f64; 3]> {
    let mut tokens = line.split_ascii_whitespace();
    for expected in word.split_ascii_whitespace() {
        if tokens.next() != Some(expected) {
            return Err(invalid("unexpected STL facet field"));
        }
    }
    let mut values = [0.0; 3];
    for value in &mut values {
        *value = tokens
            .next()
            .and_then(|token| token.parse().ok())
            .ok_or_else(|| invalid("invalid STL coordinate"))?;
    }
    if tokens.next().is_some() {
        return Err(invalid("extra STL coordinate"));
    }
    Ok(values)
}

fn ascii(bytes: &[u8]) -> io::Result<Vec<Solid>> {
    if !bytes.is_ascii() || bytes.contains(&0) {
        return Err(invalid("invalid binary STL length or ASCII text"));
    }
    let text = std::str::from_utf8(bytes).map_err(io::Error::other)?;
    let mut lines = text.lines().map(str::trim).filter(|s| !s.is_empty());
    let mut solids = Vec::new();
    while let Some(line) = lines.next() {
        let name = keyword(line, "solid").ok_or_else(|| invalid("expected STL solid"))?;
        let mut facets = Vec::new();
        loop {
            let item = lines.next().ok_or_else(|| invalid("missing endsolid"))?;
            if let Some(end) = keyword(item, "endsolid") {
                if !end.is_empty() && end != name {
                    return Err(invalid("mismatched STL solid name"));
                }
                break;
            }
            let normal = vector(item, "facet normal")?;
            if !lines
                .next()
                .is_some_and(|s| s.split_ascii_whitespace().eq(["outer", "loop"]))
            {
                return Err(invalid("expected outer loop"));
            }
            let mut vertices = [[0.0; 3]; 3];
            for v in &mut vertices {
                *v = vector(lines.next().unwrap_or_default(), "vertex")?;
            }
            if lines.next() != Some("endloop") || lines.next() != Some("endfacet") {
                return Err(invalid("expected endloop and endfacet"));
            }
            facets.push(Triangle { normal, vertices });
        }
        solids.push(Solid {
            name: name.to_owned(),
            facets,
        });
    }
    Ok(solids)
}

impl Document {
    fn validate(&self) -> io::Result<()> {
        match self {
            Self::Ascii(solids) => {
                if solids.is_empty() {
                    return Err(invalid("missing STL solid"));
                }
                for solid in solids {
                    if !solid.name.is_ascii()
                        || solid.name.trim() != solid.name
                        || solid.name.contains(['\0', '\r', '\n'])
                    {
                        return Err(invalid("invalid ASCII solid name"));
                    }
                    if solid
                        .facets
                        .iter()
                        .flat_map(Triangle::vectors)
                        .flatten()
                        .any(|n| !n.is_finite())
                    {
                        return Err(invalid("non-finite ASCII STL coordinate"));
                    }
                }
            }
            Self::Binary { facets, .. } => {
                if facets
                    .iter()
                    .flat_map(|f| f.triangle.vectors())
                    .flatten()
                    .any(|n| !n.is_finite())
                {
                    return Err(invalid("non-finite binary STL coordinate"));
                }
            }
        }
        Ok(())
    }
}

/// # Errors
/// Checks the exact binary length before allocation, even if the opaque
/// header starts with "solid". Rejects malformed facets and nonfinite numbers.
pub fn decode(bytes: &[u8]) -> io::Result<Document> {
    let document = if let Some((header, tail)) = bytes.split_first_chunk::<80>()
        && let Some((size, body)) = tail.split_first_chunk::<4>()
        && let (records, []) = body.as_chunks::<50>()
        && u32::try_from(records.len()) == Ok(u32::from_le_bytes(*size))
    {
        Document::Binary {
            header: *header,
            facets: records.iter().map(binary_facet).collect(),
        }
    } else {
        Document::Ascii(ascii(bytes)?)
    };
    document.validate()?;
    Ok(document)
}

/// # Errors
/// Checks coordinates, names and binary record count before writing.
pub fn encode(document: &Document, mut output: impl Write) -> io::Result<()> {
    document.validate()?;
    match document {
        Document::Ascii(solids) => {
            for solid in solids {
                writeln!(output, "solid {}", solid.name)?;
                for triangle in &solid.facets {
                    let [x, y, z] = triangle.normal;
                    writeln!(output, "  facet normal {x} {y} {z}\n    outer loop")?;
                    for [x, y, z] in triangle.vertices {
                        writeln!(output, "      vertex {x} {y} {z}")?;
                    }
                    writeln!(output, "    endloop\n  endfacet")?;
                }
                writeln!(output, "endsolid {}", solid.name)?;
            }
        }
        Document::Binary { header, facets } => {
            let count = u32::try_from(facets.len()).map_err(io::Error::other)?;
            output.write_all(header)?;
            output.write_all(&count.to_le_bytes())?;
            for facet in facets {
                for value in facet.triangle.vectors().flatten() {
                    output.write_all(&value.to_le_bytes())?;
                }
                output.write_all(&facet.attribute.to_le_bytes())?;
            }
        }
    }
    Ok(())
}

#[derive(Debug, Clone, Copy)]
pub struct Stl;

impl Import<Document> for Stl {
    type Error = io::Error;
    fn import(&self, bytes: &[u8]) -> io::Result<Document> {
        decode(bytes)
    }
}

impl Export<Document> for Stl {
    type Error = io::Error;
    fn export(&self, model: &Document, output: &mut dyn Write) -> io::Result<()> {
        encode(model, output)
    }
}
