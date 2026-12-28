//! Prepare a model once, independently of any library editing session.
use super::{Budget, MAX_COMPRESSED, MAX_DECODED, MAX_FILES, read_resources, validate_name};
use base64::{Engine, engine::general_purpose::STANDARD};
use sha2::{Digest, Sha256};
use std::{fmt, io::Result};
use tiara_kicad_sexpr::{invalid, parse_document};

#[cfg(test)]
mod tests;

// The footprint editor and its file loader both limit one document to 16 MiB.
const MAX_FOOTPRINT: usize = 16 * 1024 * 1024;
const LINE: usize = 76;

/// Compressed bytes of a model previously checked by its format-specific reader.
/// Does not retain a source path or open external files.
pub struct PreparedModel {
    name: String,
    encoded: String,
    checksum: String,
    decoded: usize,
    compressed: usize,
}

impl fmt::Debug for PreparedModel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PreparedModel")
            .field("name", &self.name)
            .field("decoded", &self.decoded)
            .field("compressed", &self.compressed)
            .finish_non_exhaustive()
    }
}

fn digest(data: &[u8]) -> String {
    // KiCad 10.0.9 rejects the corrected MMH3 checksum for partial blocks.
    // SHA-256 covers every input byte and is accepted by both readers.
    format!("{:x}", Sha256::digest(data))
}

impl PreparedModel {
    /// Compress the original model bytes under a portable basename.
    ///
    /// # Errors
    /// Refuses unsafe names and empty or oversized resources. Returns
    /// compression errors without creating a partial attachment.
    pub fn new(name: &str, data: &[u8]) -> Result<Self> {
        validate_name(name)?;
        if name.contains("${") || name.contains("$(") {
            return Err(invalid("Variables are not allowed in embedded model names"));
        }
        if data.is_empty() || data.len() > MAX_DECODED {
            return Err(invalid("Select a nonempty model up to 32 MiB"));
        }
        let frame = zstd::bulk::compress(data, 3)?;
        if frame.len() > MAX_COMPRESSED || frame.len().div_ceil(3) * 4 >= MAX_FOOTPRINT {
            return Err(invalid(
                "Compressed model does not fit in a 16 MiB footprint",
            ));
        }
        Ok(Self {
            name: name.into(),
            encoded: STANDARD.encode(&frame),
            checksum: digest(data),
            decoded: data.len(),
            compressed: frame.len(),
        })
    }

    /// Insert the resource referenced by an existing `kicad-embed://` model
    /// in a single library footprint. Preserve all unrelated source bytes.
    ///
    /// # Errors
    /// Rejects missing or ambiguous references, filename collisions, board
    /// placements, malformed resource tables and excessive combined sizes.
    pub fn embed(&self, source: &str) -> Result<String> {
        if source.len() > MAX_FOOTPRINT {
            return Err(invalid("Footprint exceeds 16 MiB"));
        }
        let (root, spans) = parse_document(source, "footprint")?;
        if root.at(1).is_none_or(str::is_empty)
            || root.child("at").is_some()
            || root.child("transform").is_some()
        {
            return Err(invalid(
                "Select a library footprint without board placement",
            ));
        }
        let uri = format!("kicad-embed://{}", self.name);
        if !root
            .children("model")
            .any(|model| model.at(1) == Some(uri.as_str()))
        {
            return Err(invalid(format!("Missing footprint model reference {uri}")));
        }
        let mut budget = Budget::new();
        let files = read_resources(&root, &mut budget)?;
        let key = self.name.to_lowercase();
        if let Some(record) = files.iter().find(|r| r.name.to_lowercase() == key) {
            if record.name == self.name && record.kind == "model" {
                let bytes = record.decode()?;
                if bytes.len() == self.decoded && digest(&bytes) == self.checksum {
                    return Ok(source.into());
                }
            }
            return Err(invalid(format!(
                "Embedded filename {} is already in use. Choose a different name.",
                self.name
            )));
        }
        if files.len() == MAX_FILES
            || budget.decoded < self.decoded
            || budget.compressed < self.compressed
        {
            return Err(invalid(
                "Adding this model exceeds the footprint resource limits",
            ));
        }
        // Insert just inside the original table's closing parenthesis, or
        // after the last complete item. A trailing comment can contain ')'.
        let list = root
            .items()
            .iter()
            .position(|n| n.at(0) == Some("embedded_files"));
        let at = list.map_or_else(|| spans[spans.len() - 1].end, |index| spans[index].end - 1);
        self.insert(source, at, list.is_none())
    }

    fn insert(&self, source: &str, at: usize, new_table: bool) -> Result<String> {
        let newline = if source.contains("\r\n") {
            "\r\n"
        } else {
            "\n"
        };
        let start = if new_table {
            format!("{newline}  (embedded_files")
        } else {
            String::new()
        };
        let end = if new_table { ")" } else { "" };
        let before = format!(
            "{start}{newline}    (file (name \"{}\") (type model){newline}      (data |",
            self.name
        );
        let after = format!(
            "|){newline}      (checksum \"{}\")){newline}  {end}",
            self.checksum
        );
        let wrap = format!("{newline}        ");
        let bytes = source.len()
            + before.len()
            + self.encoded.len()
            + after.len()
            + (self.encoded.len().div_ceil(LINE) - 1) * wrap.len();
        if bytes > MAX_FOOTPRINT {
            return Err(invalid("Footprint with embedded model exceeds 16 MiB"));
        }
        let mut output = String::with_capacity(bytes);
        output.push_str(&source[..at]);
        output.push_str(&before);
        // Base64 is ASCII. Never split inside a four-character quantum.
        for index in (0..self.encoded.len()).step_by(LINE) {
            if index > 0 {
                output.push_str(&wrap);
            }
            output.push_str(&self.encoded[index..(index + LINE).min(self.encoded.len())]);
        }
        output.push_str(&after);
        output.push_str(&source[at..]);
        Ok(output)
    }
}
