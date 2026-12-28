//! Embedded files in `KiCad` S-expressions.
#![forbid(unsafe_code)]

use base64::{Engine, engine::general_purpose::STANDARD};
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, fmt, io::Result, sync::Arc};
use tiara_kicad_sexpr::{Node, invalid};
use zstd::zstd_safe::{self, DParameter};

mod checksum;
mod embed;
mod remove;
pub use embed::PreparedModel;
pub use remove::remove_unlinked_models;

#[cfg(test)]
mod tests;

const SCHEME: &str = "kicad-embed:";
const MAX_FILES: usize = 256;
const MAX_COMPRESSED: usize = 16 * 1024 * 1024;
const MAX_TOTAL_COMPRESSED: usize = 32 * 1024 * 1024;
pub const MAX_DECODED: usize = 32 * 1024 * 1024;
const MAX_TOTAL_DECODED: usize = 64 * 1024 * 1024;

/// Classify the scheme before falling back to a filesystem resolver.
#[must_use]
pub fn is_embedded(uri: &str) -> bool {
    uri.trim_start()
        .get(..SCHEME.len())
        .is_some_and(|s| s.eq_ignore_ascii_case(SCHEME))
}

/// Resolve the literal basename. No percent decoding or path expansion.
///
/// # Errors
/// Rejects malformed references, paths, fragments and unsafe filenames.
pub fn reference(uri: &str) -> Result<&str> {
    let name = uri
        .strip_prefix("kicad-embed://")
        .ok_or_else(|| invalid("Expected kicad-embed:// followed by a filename"))?;
    validate_name(name)?;
    Ok(name)
}

fn validate_name(name: &str) -> Result<()> {
    if name.is_empty()
        || name.len() > 255
        || name.trim() != name
        || name.ends_with('.')
        || name.contains(['/', '\\', ':', '?', '*', '"', '<', '>', '|', '#', '%'])
        || name.contains(char::is_control)
    {
        return Err(invalid("Unsafe KiCad embedded filename"));
    }
    let stem = name
        .split_once('.')
        .map_or(name, |(s, _)| s)
        .trim_end()
        .to_ascii_uppercase();
    if matches!(
        stem.as_str(),
        "CON" | "PRN" | "NUL" | "AUX" | "CONIN$" | "CONOUT$"
    ) || stem
        .strip_prefix("COM")
        .or_else(|| stem.strip_prefix("LPT"))
        .is_some_and(|s| {
            matches!(
                s,
                "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
            )
        })
    {
        return Err(invalid("Reserved KiCad embedded filename"));
    }
    Ok(())
}

/// Metadata and a shared, immutable compressed frame. A missing or malformed
/// payload is reported on access, so other files in a symbol stay usable.
#[derive(Clone, PartialEq, Eq)]
pub struct Resource {
    pub name: String,
    pub kind: String,
    pub checksum: String,
    frame: std::result::Result<Arc<[u8]>, &'static str>,
}

impl fmt::Debug for Resource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Resource")
            .field("name", &self.name)
            .field("kind", &self.kind)
            .field("checksum", &self.checksum)
            .field("compressed_bytes", &self.frame.as_ref().map(|b| b.len()))
            .finish()
    }
}

fn advertised(frame: &[u8]) -> Option<usize> {
    let size = zstd_safe::get_frame_content_size(frame).ok()??;
    Some(usize::try_from(size).unwrap_or(usize::MAX))
}

impl Resource {
    /// Decode exactly one bounded Zstandard frame and verify the checksum
    /// over its uncompressed bytes.
    ///
    /// # Errors
    /// Missing data, corrupt frames and unsupported checksums are errors.
    pub fn decode(&self) -> Result<Vec<u8>> {
        self.verify().map(|(bytes, _)| bytes)
    }

    /// Return the decoded data and whether only legacy MMH3 v1 matched.
    ///
    /// Callers can identify the limited coverage of this older checksum.
    ///
    /// # Errors
    /// Rejects missing or corrupt attachments and checksum mismatches.
    pub fn verify(&self) -> Result<(Vec<u8>, bool)> {
        let frame = self
            .frame
            .as_deref()
            .map_err(|why| invalid(format!("{}: {why}", self.name)))?;
        if !matches!(self.checksum.len(), 32 | 64)
            || !self.checksum.bytes().all(|c| c.is_ascii_hexdigit())
        {
            return Err(invalid("Invalid or missing KiCad embedded checksum"));
        }
        let size = advertised(frame)
            .filter(|n| *n <= MAX_DECODED)
            .ok_or_else(|| invalid("Missing or excessive KiCad embedded file size"))?;
        if !frame.starts_with(&[0x28, 0xb5, 0x2f, 0xfd])
            || zstd_safe::find_frame_compressed_size(frame) != Ok(frame.len())
        {
            return Err(invalid("Expected a single complete KiCad Zstandard frame"));
        }
        let mut decoder = zstd::bulk::Decompressor::new()?;
        decoder.set_parameter(DParameter::WindowLogMax(MAX_DECODED.ilog2()))?;
        let bytes = decoder
            .decompress(frame, size)
            .map_err(|_| invalid("Invalid KiCad embedded Zstandard data"))?;
        if bytes.len() != size {
            return Err(invalid("Inconsistent KiCad embedded file size"));
        }
        let legacy = if self.checksum.len() == 64 {
            let actual = format!("{:x}", Sha256::digest(&bytes));
            actual.eq_ignore_ascii_case(&self.checksum).then_some(false)
        } else {
            checksum::mmh3(&bytes, &self.checksum)?
        };
        legacy.map(|old| (bytes, old)).ok_or_else(|| {
            invalid(format!(
                "KiCad embedded checksum mismatch for {}",
                self.name
            ))
        })
    }
}

fn unique<'a>(file: &'a Node, key: &'static str) -> Result<Option<&'a Node>> {
    let mut fields = file.children(key);
    let field = fields.next();
    if fields.next().is_some() {
        return Err(invalid(format!("Duplicate KiCad embedded {key}")));
    }
    Ok(field)
}

fn value<'a>(file: &'a Node, key: &'static str) -> Result<Option<&'a str>> {
    unique(file, key)?
        .map(|field| {
            if field.items().len() != 2 {
                return Err(invalid(format!("Invalid KiCad embedded {key}")));
            }
            field.require(1)
        })
        .transpose()
}

struct Budget {
    compressed: usize,
    decoded: usize,
}

impl Budget {
    const fn new() -> Self {
        Self {
            compressed: MAX_TOTAL_COMPRESSED,
            decoded: MAX_TOTAL_DECODED,
        }
    }

    fn read(&mut self, file: &Node) -> Result<Resource> {
        for field in &file.items()[1..] {
            if !matches!(field.at(0), Some("name" | "type" | "data" | "checksum")) {
                return Err(invalid("Unsupported KiCad embedded file field"));
            }
        }
        let name =
            value(file, "name")?.ok_or_else(|| invalid("Missing KiCad embedded filename"))?;
        validate_name(name)?;
        let kind = value(file, "type")?.unwrap_or("other");
        if !matches!(kind, "font" | "model" | "datasheet" | "worksheet" | "other") {
            return Err(invalid("Unsupported KiCad embedded file type"));
        }
        let checksum = value(file, "checksum")?.unwrap_or("");
        if checksum.len() > 64 {
            return Err(invalid("Oversized embedded checksum"));
        }
        let mut resource = Resource {
            name: name.into(),
            kind: kind.into(),
            checksum: checksum.into(),
            frame: Err("Missing embedded data"),
        };
        let Some(data) = unique(file, "data")? else {
            return Ok(resource);
        };
        let mut text = String::new();
        for item in &data.items()[1..] {
            let chunk = item
                .text()
                .ok_or_else(|| invalid("Expected KiCad embedded Base64 text"))?;
            if text.len() + chunk.len() > MAX_COMPRESSED.div_ceil(3) * 4 + 2 {
                return Err(invalid("KiCad compressed resource exceeds 16 MiB"));
            }
            text.push_str(chunk);
        }
        if text.is_empty() || text == "||" {
            return Ok(resource);
        }
        let encoded = text.strip_prefix('|').and_then(|s| s.strip_suffix('|'));
        let Some(frame) = encoded.and_then(|s| STANDARD.decode(s).ok()) else {
            resource.frame = Err("Invalid KiCad embedded Base64");
            return Ok(resource);
        };
        if frame.len() > MAX_COMPRESSED {
            return Err(invalid("KiCad compressed resource exceeds 16 MiB"));
        }
        self.compressed = self
            .compressed
            .checked_sub(frame.len())
            .ok_or_else(|| invalid("KiCad compressed resources exceed 32 MiB"))?;
        if let Some(size) = advertised(&frame) {
            if size > MAX_DECODED {
                return Err(invalid("KiCad embedded resource exceeds 32 MiB"));
            }
            self.decoded = self
                .decoded
                .checked_sub(size)
                .ok_or_else(|| invalid("KiCad embedded resources exceed 64 MiB"))?;
        }
        resource.frame = Ok(frame.into());
        Ok(resource)
    }
}

/// Read immediate embedded files without opening paths or decompressing.
///
/// # Errors
/// Rejects ambiguous entries, unsafe filenames and excessive declared sizes.
pub fn resources(parent: &Node) -> Result<Vec<Resource>> {
    read_resources(parent, &mut Budget::new())
}

fn read_resources(parent: &Node, budget: &mut Budget) -> Result<Vec<Resource>> {
    let Some(list) = unique(parent, "embedded_files")? else {
        return Ok(Vec::new());
    };
    let mut names = BTreeSet::new();
    let mut result = Vec::new();
    if list.items().len() > MAX_FILES + 1 {
        return Err(invalid("Too many KiCad embedded files"));
    }
    for file in &list.items()[1..] {
        if file.at(0) != Some("file") {
            return Err(invalid("Expected KiCad embedded file"));
        }
        let resource = budget.read(file)?;
        if !names.insert(resource.name.to_lowercase()) {
            return Err(invalid(format!(
                "Duplicate KiCad embedded filename {}",
                resource.name
            )));
        }
        result.push(resource);
    }
    Ok(result)
}
