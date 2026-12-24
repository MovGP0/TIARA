//! Where a part's model comes from, and where it does not.
//!
//! A netlist of nothing but `R` and `C` needs no models. Anything else does:
//! `X1 1 2 3 MAX7375AXR105` means nothing to a simulator until something
//! defines `MAX7375AXR105`, and that definition lives in a library beside
//! the catalogue.
//!
//! The pairing is exact. Every one of the 674 `.tld` files in `Spicelib`
//! has a `.lib` of the same stem, and the names inside agree:
//!
//! ```text
//! 3pin_osc.tld   SUBCKT MAX7375AXR105  V+ GND Clock  <AutoShape>  [Misc]
//! 3pin_osc.lib   .SUBCKT MAX7375AXR105 V+ GND Clock
//! ```
//!
//! **Most of them are encrypted, and this does not try to read those.** Of
//! the 674 libraries installed here, 408 begin with `<Encrypted Library>`
//! and 266 are plain SPICE. The encrypted ones are the maker's own models
//! under the original's protection; the port reads the ones that are
//! readable and says plainly which are not, rather than circumventing
//! anything or pretending a part can be simulated when its model cannot be
//! had.
//!
//! What to do about the rest is not this module's decision. A simulator
//! that ships its own model packs can supply many of them, and a user may
//! have models of their own; either way the netlist names the subcircuit it
//! wants, and what defines it is a separate question.

use std::collections::BTreeMap;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use crate::device_catalogue::{Entry, Kind};

#[path = "model_parameters.rs"]
mod parameters;
pub use parameters::{BoundParameter, ModelParameters, apply_parameter_values};

/// What an encrypted library starts with.
pub const ENCRYPTED: &str = "<Encrypted Library>";

/// A named subcircuit offered as a macro source. Terminals stay in electrical
/// order even when the wizard later rearranges the visual pin positions.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubcircuitSignature {
    pub name: String,
    pub terminals: Vec<String>,
    /// Defaulted (pin, node) pairs. The mandatory call order excludes these.
    pub optional_terminals: Vec<(String, String)>,
    /// Uninterpreted parameter defaults, without the header marker.
    pub defaults: String,
}

/// What a readable library is worth to a netlist.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Model {
    /// The library is there and can be read, so a netlist can include it.
    Readable {
        /// What the part is called inside it.
        name: String,
        /// The file that defines it.
        library: PathBuf,
    },
    /// The library is there and is the maker's own, under the original's
    /// protection.
    Encrypted {
        /// What the part is called, which the catalogue still says.
        name: String,
        /// The file, so that a message can name it.
        library: PathBuf,
    },
    /// Nothing was found for it.
    Missing,
}

impl Model {
    /// Whether a netlist that uses this part can be simulated as it stands.
    #[must_use]
    pub const fn can_be_simulated(&self) -> bool {
        matches!(self, Self::Readable { .. })
    }

    /// The line a netlist puts at the top to bring the model in.
    #[must_use]
    pub fn include(&self) -> Option<String> {
        match self {
            Self::Readable { library, .. } => include_library(library),
            Self::Encrypted { .. } | Self::Missing => None,
        }
    }
}

pub(crate) fn include_library(library: &Path) -> Option<String> {
    let path = std::path::absolute(library).ok()?;
    let path = path.to_str()?;
    (!path.contains(['"', '\n', '\r'])).then(|| format!(".INCLUDE \"{path}\""))
}

/// Finds the model for a catalogue entry.
///
/// `folder` is the catalogue's own folder, which is where the libraries sit
/// beside the `.tld` files that name them.
#[must_use]
pub fn model_for(folder: &Path, entry: &Entry) -> Model {
    // A part written in VHDL has no SPICE model to find.
    if matches!(entry.kind, Kind::VhdlMacro | Kind::NativeMacro) {
        return Model::Missing;
    }
    let Some(library) = library_for(folder, &entry.source) else {
        return Model::Missing;
    };
    if is_encrypted(&library) {
        return Model::Encrypted {
            name: entry.name.clone(),
            library,
        };
    }
    if defines(&library, &entry.name) {
        Model::Readable {
            name: entry.name.clone(),
            library,
        }
    } else {
        Model::Missing
    }
}

/// The library beside a catalogue file, whatever case its ending is in.
#[must_use]
pub fn library_for(folder: &Path, catalogue_file: &Path) -> Option<PathBuf> {
    let stem = catalogue_file.file_stem()?;
    for ending in ["lib", "LIB", "Lib"] {
        let beside = folder.join(stem).with_extension(ending);
        if beside.is_file() {
            return Some(beside);
        }
    }
    None
}

/// Whether a library is the maker's own rather than readable SPICE.
#[must_use]
pub fn is_encrypted(library: &Path) -> bool {
    let Ok(file) = std::fs::File::open(library) else {
        return false;
    };
    let mut head = [0_u8; 32];
    let Ok(read) = (&file).take(32).read(&mut head) else {
        return false;
    };
    String::from_utf8_lossy(&head[..read]).contains(ENCRYPTED)
}

/// Whether a readable library defines a part by name.
#[must_use]
pub fn defines(library: &Path, name: &str) -> bool {
    !is_encrypted(library)
        && declarations(library)
            .is_ok_and(|definitions| definitions.contains_key(&name.to_ascii_lowercase()))
}

#[derive(Debug)]
pub(crate) enum Declaration {
    Subcircuit(Vec<String>),
    Device(DeviceModel),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DeviceModel {
    name: String,
    pub(crate) kind: String,
    parameters: String,
}

pub(crate) type Declarations = BTreeMap<String, Vec<Declaration>>;

pub(crate) fn declarations(library: &Path) -> io::Result<Declarations> {
    let bytes = std::fs::read(library)?;
    Ok(declarations_from(&crate::device_catalogue::decode(&bytes)))
}

fn declarations_from(text: &str) -> Declarations {
    let mut result = Declarations::new();
    let mut lines = text.lines().peekable();
    let mut depth = 0_usize;
    while let Some(line) = lines.next() {
        let line = line.split(';').next().unwrap_or_default();
        let mut words = line.split_whitespace();
        let Some(card) = words.next() else { continue };
        if card.eq_ignore_ascii_case(".ENDS") {
            depth = depth.saturating_sub(1);
            continue;
        }
        let subcircuit = card.eq_ignore_ascii_case(".SUBCKT");
        let is_global = depth == 0;
        if subcircuit {
            depth += 1;
        }
        if !is_global {
            continue;
        }
        if !subcircuit && !card.eq_ignore_ascii_case(".MODEL") {
            continue;
        }
        let mut header = line.to_owned();
        while let Some(continuation) = lines
            .peek()
            .and_then(|line| line.trim_start().strip_prefix('+'))
        {
            header.push(' ');
            header.push_str(continuation.split(';').next().unwrap_or_default());
            lines.next();
        }
        let mut words = header.split_whitespace().skip(1);
        let Some(name) = words.next() else { continue };
        let declaration = if subcircuit {
            let pins = words
                .take_while(|word| {
                    !word.contains('=')
                        && !word.eq_ignore_ascii_case("optional:")
                        && !word.eq_ignore_ascii_case("params:")
                        && !word.eq_ignore_ascii_case("param:")
                })
                .map(str::to_owned)
                .collect();
            Declaration::Subcircuit(pins)
        } else {
            let Some(specification) = header
                .trim_start()
                .strip_prefix(card)
                .map(str::trim_start)
                .and_then(|rest| rest.strip_prefix(name))
                .map(str::trim_start)
            else {
                continue;
            };
            let kind_end = specification
                .find(|character: char| character.is_ascii_whitespace() || character == '(')
                .unwrap_or(specification.len());
            if kind_end == 0 {
                continue;
            }
            let (kind, parameters) = specification.split_at(kind_end);
            Declaration::Device(DeviceModel {
                name: name.to_owned(),
                kind: kind.to_ascii_uppercase(),
                parameters: parameters.trim().to_owned(),
            })
        };
        result
            .entry(name.to_ascii_lowercase())
            .or_default()
            .push(declaration);
    }
    result
}

#[cfg(test)]
#[path = "model_library_tests.rs"]
mod model_library_tests;
