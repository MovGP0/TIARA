//! TIARA draft and macro import and export (TIARA-8a4.36.3).
//! The original TINA binary TSM format is not supported.
#![forbid(unsafe_code)]

pub mod codec;
pub mod mapper;
pub use tiara_circuit::macro_file::Macro;

use std::path::{Path, PathBuf};
use tiara_format_ports::{Export, ExportMapper, Format, Import, ImportMapper};

pub const FORMAT: Format = Format {
    id: "tsm",
    name: "TIARA draft and macro",
    extensions: &["tsm"],
};

/// What a macro is called, without the dot.
pub const EXTENSION: &str = "tsm";

/// What the file picker calls the kind, as the original's own dialog does.
pub const FILTER_NAME: &str = "TINA Macro";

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

pub struct Tsm;

impl Import<Macro> for Tsm {
    type Error = Error;

    fn import(&self, bytes: &[u8]) -> Result<Macro, Error> {
        mapper::Mapper.to_model(&codec::parse(bytes).map_err(|_| Error::NotAMacro)?)
    }
}

impl Export<Macro> for Tsm {
    type Error = Error;

    fn export(&self, model: &Macro, output: &mut dyn std::io::Write) -> Result<(), Error> {
        codec::encode(&mapper::Mapper.to_record(model)?, output)
            .map_err(|err| Error::Io(err.to_string()))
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
    Tsm.import(bytes)
}

/// Project a TSC into an editable draft with the original file attached.
///
/// The draft mapper keeps native write templates and analysis state separate.
///
/// # Errors
/// Reports an invalid source or unsupported draft properties.
pub fn from_tsc(bytes: &[u8]) -> Result<Macro, Error> {
    let circuit = tiara_circuit::schematic_file::read_macro_source(bytes).map_err(Error::Io)?;
    let record = mapper::Mapper.to_record(&Macro {
        circuit,
        ..Macro::default()
    })?;
    mapper::Mapper.to_model(&record)
}

/// Writes a macro, making the folder it goes in if it is not there.
///
/// # Errors
///
/// [`Error::Io`] if the folder cannot be made or the file cannot be
/// written.
pub fn write(path: &Path, what: &Macro) -> Result<(), Error> {
    let mut bytes = Vec::new();
    Tsm.export(what, &mut bytes)?;
    if let Some(directory) = path
        .parent()
        .filter(|directory| !directory.as_os_str().is_empty())
    {
        std::fs::create_dir_all(directory)?;
    }
    std::fs::write(path, bytes)?;
    Ok(())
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
mod clipboard_tests;
#[cfg(test)]
mod digital_tests;
#[cfg(test)]
mod exam_tests;
#[cfg(test)]
mod generator_matching_tests;
#[cfg(test)]
mod macro_file_tests;
#[cfg(test)]
mod package_tests;
#[cfg(test)]
mod text_appearance_tests;
#[cfg(test)]
mod virtual_connection_tests;

#[cfg(test)]
mod global_parameter_document_tests;
#[cfg(test)]
mod macro_interface_tests;
#[cfg(test)]
mod schematic_spice_commands_tests;
