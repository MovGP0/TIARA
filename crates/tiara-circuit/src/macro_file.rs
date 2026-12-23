//! Writing a macro out, and reading one back.
//!
//! A macro is a circuit that stands for a part: the sheet inside it is a
//! circuit like any other, and around it go the few things that make it a
//! part - what it is called, what its instances are labelled with, and the
//! parameters it takes.
//!
//! `Tools > Export Macro...` writes one. The original writes `.TSM`, a
//! format of its own that has not been recovered, so this writes the same
//! extension - it is what someone looking for a macro will look for - with
//! the port's own contents, which are the macro written out as text. A file
//! says its format and version in the first two fields, so one the port did
//! not write is refused by name rather than misread.
//!
//! The same reasoning, and the same shape, as [`crate::schematic_file`].

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::schematic_document::Document;

/// What a macro is called, without the dot.
pub const EXTENSION: &str = "tsm";

/// What the file picker calls the kind, as the original's own dialog does.
pub const FILTER_NAME: &str = "TINA Macro";

/// What every macro the port writes says it is.
const FORMAT: &str = "TIARA macro";

/// Which shape those contents are in.
const VERSION: u32 = 10;

/// A circuit that stands for a part.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Macro {
    /// What the macro is called, which is what a sheet shows where one is
    /// placed.
    pub name: String,
    /// What its instances are labelled with - `U` for a macro that stands
    /// for an integrated circuit.
    pub label: String,
    /// The parameters it takes, as the macro properties dialog writes them.
    pub parameters: String,
    /// The circuit inside it.
    pub circuit: Document,
}

/// A macro as it sits in a file.
#[derive(Debug, Serialize, Deserialize)]
struct Stored {
    format: String,
    version: u32,
    #[serde(flatten)]
    macro_itself: Macro,
}

/// What can go wrong on the way to or from a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// The file could not be read or written. The text is the system's own.
    Io(String),
    /// The file is not one the port wrote.
    NotAMacro,
    /// The file was written by a later version than this one understands.
    FromALaterVersion(u32),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(what) => write!(f, "{what}"),
            Self::NotAMacro => write!(f, "this is not a macro this version can read"),
            Self::FromALaterVersion(version) => {
                write!(f, "this macro was written by a later version ({version})")
            }
        }
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error.to_string())
    }
}

/// Reads a macro.
///
/// # Errors
///
/// [`Error::Io`] if the file cannot be read, [`Error::NotAMacro`] if it is
/// not one the port wrote, and [`Error::FromALaterVersion`] if it was
/// written by a version that knows more than this one.
pub fn read(path: &Path) -> Result<Macro, Error> {
    decode(&std::fs::read(path)?)
}

/// Decode one captured file without reopening a possibly changed source.
/// # Errors
/// Rejects unrecognized or invalid drafts and unsupported versions.
pub fn decode(bytes: &[u8]) -> Result<Macro, Error> {
    let stored: Stored = serde_json::from_slice(bytes).map_err(|_| Error::NotAMacro)?;
    if stored.format != FORMAT {
        return Err(Error::NotAMacro);
    }
    if stored.version > VERSION {
        return Err(Error::FromALaterVersion(stored.version));
    }
    stored
        .macro_itself
        .circuit
        .validate_macro_interfaces()
        .map_err(|_| Error::NotAMacro)?;
    if stored.version < 10 && document_version(&stored.macro_itself.circuit) >= 10 {
        return Err(Error::NotAMacro);
    }
    Ok(stored.macro_itself)
}

/// Writes a macro, making the folder it goes in if it is not there.
///
/// # Errors
///
/// [`Error::Io`] if the folder cannot be made or the file cannot be
/// written.
pub fn write(path: &Path, what: &Macro) -> Result<(), Error> {
    what.circuit
        .validate_macro_interfaces()
        .map_err(|why| Error::Io(why.into()))?;
    if let Some(directory) = path
        .parent()
        .filter(|directory| !directory.as_os_str().is_empty())
    {
        std::fs::create_dir_all(directory)?;
    }
    let stored = Stored {
        format: FORMAT.to_owned(),
        // Older readers must refuse files containing data they cannot retain.
        version: document_version(&what.circuit),
        macro_itself: what.clone(),
    };
    let text =
        serde_json::to_string_pretty(&stored).map_err(|error| Error::Io(error.to_string()))?;
    std::fs::write(path, text)?;
    Ok(())
}

fn document_version(document: &Document) -> u32 {
    let minimum = if document.macro_interface().is_some() {
        10
    } else if !document.title_blocks().is_empty() {
        9
    } else if document
        .notes()
        .iter()
        .any(|note| !note.text_format.is_plain())
    {
        8
    } else if document.has_spice_command_data() {
        7
    } else if document
        .notes()
        .iter()
        .any(crate::schematic_document::Note::is_parameter_text)
    {
        6
    } else if !document.global_parameters().is_empty() {
        5
    } else {
        1
    };
    document
        .parts()
        .iter()
        .map(|part| {
            let own = if document.native_component_class(part.id).is_some() {
                4
            } else if part.registry.is_some()
                || part.catalogue.as_ref().is_some_and(|identity| {
                    matches!(
                        identity.symbol,
                        crate::device_catalogue::Symbol::Automatic(_)
                            | crate::device_catalogue::Symbol::Macro(_)
                            | crate::device_catalogue::Symbol::Component(_)
                    )
                })
            {
                3
            } else if part.catalogue.is_some() {
                2
            } else {
                1
            };
            own.max(document.macro_body(part.id).map_or(1, document_version))
        })
        .max()
        .unwrap_or(minimum)
        .max(minimum)
}

/// The path with the macro extension on it, where it has none of its own.
#[must_use]
pub fn with_extension(path: &Path) -> PathBuf {
    if path.extension().is_some() {
        return path.to_path_buf();
    }
    path.with_extension(EXTENSION)
}

#[cfg(test)]
#[path = "macro_file_tests.rs"]
mod macro_file_tests;
