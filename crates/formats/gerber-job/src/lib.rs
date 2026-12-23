//! `Gerber job manifest` import (TIARA-8a4.36.74).
//!
//! [`record`] decodes a Ucamco Gerber job file (format 2020.08) into external
//! records that keep every member. [`ManifestMapper`] turns their
//! `FilesAttributes` into a [`LayerManifest`]. Nothing here opens a file: the
//! application resolves each normalized relative path against the job folder.
#![forbid(unsafe_code)]

use std::error::Error;
use std::fmt;
use tiara_artwork::LayerManifest;
use tiara_format_ports::{Format, Import, ImportMapper};

mod mapper;
pub mod record;
mod relative;

pub use mapper::ManifestMapper;
pub use relative::{PathError, normalize_path};

pub const FORMAT: Format = Format {
    id: "gerber-job",
    name: "Gerber job manifest",
    extensions: &["gbrjob"],
};

/// Largest job accepted, in bytes (1 `MiB`).
pub const MAX_BYTES: usize = 1024 * 1024;

/// Import port for a Gerber job file.
#[derive(Debug, Clone, Copy, Default)]
pub struct GerberJob;

/// Why a job could not be imported. No partial manifest is returned.
#[derive(Debug)]
#[non_exhaustive]
pub enum GerberJobError {
    /// More than [`MAX_BYTES`].
    TooLarge { len: usize },
    /// No bytes, or only whitespace.
    Empty,
    /// The bytes are not UTF-8.
    NotUtf8,
    /// Invalid JSON, a duplicate key, a missing required member or a wrong type.
    Json(serde_json::Error),
    /// `FilesAttributes` is an empty array.
    NoFiles,
    /// A `Path` that is not a safe relative file path.
    InvalidPath {
        index: usize,
        path: String,
        reason: PathError,
    },
    /// Two entries name the same file once normalized, ignoring case.
    DuplicatePath {
        first: usize,
        index: usize,
        path: String,
    },
    /// A `FileFormat` other than Gerber, XNC or Excellon.
    UnsupportedFormat { index: usize, value: String },
    /// A `FilePolarity` other than Positive or Negative.
    UnsupportedPolarity { index: usize, value: String },
    /// A `FileFunction` that is empty or only whitespace.
    EmptyFunction { index: usize },
}

impl fmt::Display for GerberJobError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLarge { len } => write!(
                f,
                "Gerber job is {len} bytes; the limit is {MAX_BYTES} bytes."
            ),
            Self::Empty => f.write_str("Gerber job is empty."),
            Self::NotUtf8 => f.write_str("Gerber job is not UTF-8 text."),
            Self::Json(why) => write!(f, "Invalid Gerber job. {why}"),
            Self::NoFiles => f.write_str("Gerber job lists no files in FilesAttributes."),
            Self::InvalidPath {
                index,
                path,
                reason,
            } => write!(f, "FilesAttributes[{index}] Path {path:?} {reason}."),
            Self::DuplicatePath { first, index, path } => write!(
                f,
                "FilesAttributes[{index}] repeats {path:?} from FilesAttributes[{first}]."
            ),
            Self::UnsupportedFormat { index, value } => write!(
                f,
                "FilesAttributes[{index}] FileFormat {value:?} is not Gerber, XNC or Excellon."
            ),
            Self::UnsupportedPolarity { index, value } => write!(
                f,
                "FilesAttributes[{index}] FilePolarity {value:?} is not Positive or Negative."
            ),
            Self::EmptyFunction { index } => {
                write!(f, "FilesAttributes[{index}] FileFunction is empty.")
            }
        }
    }
}

impl Error for GerberJobError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Json(why) => Some(why),
            Self::InvalidPath { reason, .. } => Some(reason),
            _ => None,
        }
    }
}

impl GerberJob {
    /// Decodes job bytes into external records without mapping them.
    /// A leading UTF-8 byte order mark is accepted.
    ///
    /// # Errors
    /// Reports input over [`MAX_BYTES`], empty input, text that is not UTF-8,
    /// and JSON that [`record::parse`] refuses.
    pub fn parse(bytes: &[u8]) -> Result<record::JobDocument, GerberJobError> {
        if bytes.len() > MAX_BYTES {
            return Err(GerberJobError::TooLarge { len: bytes.len() });
        }
        let text = std::str::from_utf8(bytes).map_err(|_| GerberJobError::NotUtf8)?;
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        if text.trim().is_empty() {
            return Err(GerberJobError::Empty);
        }
        record::parse(text).map_err(GerberJobError::Json)
    }
}

impl Import<LayerManifest> for GerberJob {
    type Error = GerberJobError;

    fn import(&self, bytes: &[u8]) -> Result<LayerManifest, GerberJobError> {
        ManifestMapper.to_model(&Self::parse(bytes)?)
    }
}

#[cfg(test)]
mod tests;
