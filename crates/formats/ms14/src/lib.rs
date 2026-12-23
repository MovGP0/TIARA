//! `Multisim design` import boundary (TIARA-8a4.36.32).
#![forbid(unsafe_code)]

use tiara_format_ports::Format;

pub const FORMAT: Format = Format {
    id: "ms14",
    name: "Multisim design",
    extensions: &["ms14"],
};

use std::io::{self, Read, Write};
use tiara_format_ports::{Export, Import};

mod records;
pub use records::{Circuit, Component, Node, Port};

const MAGIC: &[u8] = b"MSMCompressedElectronicsWorkbenchXML";
const LIMIT: usize = 64 * 1024 * 1024;

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

/// Keep the complete XML, including drawing objects, model data and extensions.
///
/// The circuit is a projection. Changing one name in isolation could leave
/// display strings, instance tables and simulator records inconsistent.
#[derive(Clone, Debug)]
pub struct Design {
    xml: Vec<u8>,
    original: Option<Vec<u8>>,
}

impl Design {
    /// Build a new container from the original single-byte XML representation.
    ///
    /// # Errors
    /// Requires a bounded, well-formed Electronics Workbench XML document.
    pub fn from_xml(xml: &[u8]) -> io::Result<Self> {
        if xml.len() > LIMIT {
            return Err(invalid("MS14 XML exceeds 64 MiB"));
        }
        records::parse(&records::decode(xml))?;
        Ok(Self {
            xml: xml.to_vec(),
            original: None,
        })
    }

    #[must_use]
    pub fn xml(&self) -> &[u8] {
        &self.xml
    }

    /// # Errors
    /// Rejects unsupported schemas, multiple circuits and inconsistent references.
    pub fn circuit(&self) -> io::Result<Circuit> {
        records::circuit(&records::decode(&self.xml))
    }
}

fn length(bytes: &mut &[u8]) -> io::Result<usize> {
    let mut field = [0; 4];
    bytes.read_exact(&mut field)?;
    Ok(u32::from_le_bytes(field) as usize)
}

fn inflate(mut packed: &[u8], size: usize, xml: &mut Vec<u8>) -> io::Result<()> {
    let count = explode::ExplodeReader::new(&mut packed)
        .take(size as u64 + 1)
        .read_to_end(xml)?;
    if count != size || !packed.is_empty() {
        return Err(invalid(&format!(
            "MS14 block size mismatch: expected {size} bytes, got {count}, {} packed bytes left",
            packed.len()
        )));
    }
    Ok(())
}

pub struct Ms14;

impl Import<Design> for Ms14 {
    type Error = io::Error;

    fn import(&self, bytes: &[u8]) -> io::Result<Design> {
        let mut rest = bytes
            .strip_prefix(MAGIC)
            .ok_or_else(|| invalid("Missing MS14 header"))?;
        let total = length(&mut rest)?;
        if length(&mut rest)? != 0 || total > LIMIT || total == 0 {
            return Err(invalid("Unsupported MS14 document size"));
        }
        let mut xml = Vec::new();
        while !rest.is_empty() {
            let size = length(&mut rest)?;
            let compressed = length(&mut rest)?;
            if size == 0 || size > total - xml.len() {
                return Err(invalid("MS14 block exceeds total size"));
            }
            let (block, tail) = rest
                .split_at_checked(compressed)
                .ok_or_else(|| invalid("Truncated MS14 block"))?;
            inflate(block, size, &mut xml)?;
            rest = tail;
        }
        if xml.len() != total {
            return Err(invalid("Incomplete MS14 XML"));
        }
        records::parse(&records::decode(&xml))?;
        Ok(Design {
            xml,
            original: Some(bytes.to_vec()),
        })
    }
}

impl Export<Design> for Ms14 {
    type Error = io::Error;

    fn export(&self, design: &Design, out: &mut dyn Write) -> io::Result<()> {
        if let Some(bytes) = &design.original {
            return out.write_all(bytes);
        }
        let mut bytes = MAGIC.to_vec();
        bytes.extend((design.xml.len() as u64).to_le_bytes());
        // Keep each DCL stream within one dictionary window. Verify each
        // encoded block independently before writing anything to the caller.
        let mut decoded = Vec::new();
        // Balance blocks because pklib emits an empty stream for a lone byte.
        let blocks = design.xml.len().div_ceil(4096);
        for piece in design.xml.chunks(design.xml.len().div_ceil(blocks)) {
            let packed = pklib::implode_bytes(
                piece,
                pklib::CompressionMode::ASCII,
                pklib::DictionarySize::Size4K,
            )
            .map_err(io::Error::other)?;
            decoded.clear();
            inflate(&packed, piece.len(), &mut decoded)?;
            if decoded != piece {
                return Err(invalid("MS14 compression changed the XML"));
            }
            for len in [piece.len(), packed.len()] {
                bytes.extend(u32::try_from(len).map_err(io::Error::other)?.to_le_bytes());
            }
            bytes.extend(packed);
        }
        out.write_all(&bytes)
    }
}
