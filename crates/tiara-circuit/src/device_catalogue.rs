//! What parts are installed, and what each one is.
//!
//! Beside every encrypted `.lib` in the installation's `Spicelib` folder sits
//! a `.tld` that is not encrypted at all, and between them they are the
//! catalogue: 674 files and some nineteen thousand entries, each naming a
//! part, its pins, the category it belongs to and where its symbol is kept.
//!
//! ```text
//! Würth Elektronik
//! SUBCKT WE_171011801   VOUT FB VIN PGND EN   TinaICS:171011801  [SMPS]  ; …
//! MODEL  MHCNEN         <NMOSE> [Internal]
//! VHDLMACRO AD7394      MCU:AD7394 [ADDA]
//! ```
//!
//! The first line names the maker. Every line after it is one entry: what
//! kind it is, its name, its pins where it has any, where its symbol comes
//! from, and its category in brackets. `TinaICS:171011801` means device
//! `171011801` in `TINAICS.DDB`, which [`crate::obss`] can read; a name in
//! angle brackets means the original draws the symbol itself.
//!
//! This is what the bracketed categories in [`crate::component_categories`]
//! are: the compiled-in list there stands in for a library that has not been
//! loaded, and [`Catalogue`] is that library.
//!
//! Nothing here is committed. The catalogue is read from the installation at
//! run time, and the tests read files they write themselves.

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::component_categories::{CategoryLibrary, INTERNAL_CATEGORY};

/// The category the catalogue gives a part whose pinout it never resolved.
pub const UNRESOLVED_CATEGORY: &str = "[-]";

/// What the folder of catalogue files is called.
pub const CATALOGUE_FOLDER: &str = "Spicelib";

/// What one catalogue file is called.
pub const CATALOGUE_EXTENSION: &str = "tld";

/// What an entry is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    /// A part built out of other parts, which is most of them.
    Subcircuit,
    /// A part described to the simulator by its model card.
    Model,
    /// A part whose behaviour is written in VHDL.
    VhdlMacro,
    /// An installed native macro whose symbol is embedded in its TSM file.
    NativeMacro,
}

impl Kind {
    /// The word the catalogue starts the line with.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Subcircuit => "SUBCKT",
            Self::Model => "MODEL",
            Self::VhdlMacro => "VHDLMACRO",
            Self::NativeMacro => "TSMMACRO",
        }
    }

    /// The kind a line starts with, where it starts with one.
    ///
    /// A line beginning with anything else - `LOCKED`, which marks an
    /// encrypted library, or a stray blank - is not an entry.
    #[must_use]
    pub fn from_word(word: &str) -> Option<Self> {
        [
            Self::Subcircuit,
            Self::Model,
            Self::VhdlMacro,
            Self::NativeMacro,
        ]
        .into_iter()
        .find(|kind| kind.word() == word)
    }
}

/// Where a part's symbol comes from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Symbol {
    /// A device in one of the installed `.DDB` libraries.
    Stored {
        /// Which library, as the catalogue names it - `TinaICs`, `Texas`,
        /// `MCU`, `Infineon`. The case varies between files, so compare it
        /// with [`str::eq_ignore_ascii_case`].
        library: String,
        /// Which device in it.
        device: String,
    },
    /// A device in `DEVICES.DDB`, named by number.
    ///
    /// This is what the numbers are: the catalogue writes `43` where it
    /// means device `43` of the default library, and those are exactly the
    /// names `DEVICES.DDB` carries - `10`, `100`, `1001` and the rest.
    Default(String),
    /// A native fallback drawing in the installed `clcf.cat` file.
    Component(u16),
    /// The embedded symbol of one relative installed native macro file.
    Macro(String),
    /// TIARA's automatic package symbol, with terminals in catalogue order.
    Automatic(Vec<String>),
    /// Imported library unit, with pin numbers in drawing order. The source
    /// fields are descriptive data and never authorise opening a file.
    Library {
        unit: u16,
        /// Version 26 files have only the automatic package layout.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        drawing: Option<Box<crate::library_symbol::Drawing>>,
        /// Explicitly selected local definitions. Revalidated at simulation time.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        subcircuit: Option<Box<crate::spice_netlist::LocalSubcircuit>>,
        fields: Vec<(String, String)>,
        numbers: Vec<String>,
        pin_names: Vec<String>,
        exclude_from_sim: bool,
        include_in_bom: bool,
        on_board: bool,
    },
    /// A user-defined rectangular block with pins on four edges.
    Block(crate::schematic_document::block::BlockSymbol),
    /// One the original draws itself, named in angle brackets.
    Drawn(String),
    /// The catalogue says the part's pinout was never resolved.
    ///
    /// These carry `[-]` for a category and the words `Unresolved pinout N
    /// terminals` where the pins would be, so there is nothing to place and
    /// nothing to wire.
    Unresolved,
}

/// A placed model's identity, independent of the installation's absolute path.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Identity {
    pub catalogue: String,
    pub name: String,
    pub maker: String,
    pub category: String,
    pub kind: Kind,
    pub symbol: Symbol,
    pub model_pins: Vec<String>,
}

/// One part.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// What kind of part it is.
    pub kind: Kind,
    /// What it is called, which is what the interface shows.
    pub name: String,
    /// Its pins, in the order the catalogue lists them. A model or a VHDL
    /// macro usually lists none.
    pub pins: Vec<String>,
    /// Where its symbol comes from.
    pub symbol: Symbol,
    /// The category in brackets, without them.
    ///
    /// Some are in two parts, separated by a bar - `NMOS|OptiMOS 30V-40V-N` -
    /// where the first is the category proper and the second the maker's own
    /// grouping. [`Self::group`] gives the first part.
    pub category: String,
    /// Who makes it, from the first line of the file it was read from.
    pub maker: String,
    /// The catalogue file it was read from.
    ///
    /// Its model sits in a library of the same stem beside it, which is how
    /// [`crate::model_library`] finds one. Empty for an entry read from a
    /// line rather than a file.
    pub source: std::path::PathBuf,
}

impl Entry {
    /// Metadata retained by a placed part, including any embedded unit artwork.
    #[must_use]
    pub fn identity(&self) -> Identity {
        Identity {
            catalogue: self
                .source
                .file_name()
                .map_or_else(String::new, |name| name.to_string_lossy().into_owned()),
            name: self.name.clone(),
            maker: self.maker.clone(),
            category: self.category.clone(),
            kind: self.kind,
            symbol: if matches!(&self.symbol, Symbol::Drawn(name) if name == "AutoShape") {
                Symbol::Automatic(self.pins.clone())
            } else {
                self.symbol.clone()
            },
            model_pins: self.pins.clone(),
        }
    }

    pub(crate) fn matches_identity(&self, identity: &Identity) -> bool {
        let mut candidate = self.identity();
        if candidate
            .catalogue
            .eq_ignore_ascii_case(&identity.catalogue)
        {
            candidate.catalogue.clone_from(&identity.catalogue);
        }
        candidate == *identity
    }

    /// The category proper, without any maker's grouping after it.
    #[must_use]
    pub fn group(&self) -> &str {
        self.category
            .split_once('|')
            .map_or(self.category.as_str(), |(group, _)| group)
    }

    /// The category as [`crate::component_categories`] writes one, in
    /// brackets.
    #[must_use]
    pub fn bracketed_group(&self) -> String {
        format!("[{}]", self.group())
    }

    /// Whether this is one of the pieces a part is built from rather than a
    /// part anyone places.
    ///
    /// A sixth of the catalogue is these, and none of them belongs in the
    /// interface.
    #[must_use]
    pub fn is_internal(&self) -> bool {
        self.bracketed_group()
            .eq_ignore_ascii_case(INTERNAL_CATEGORY)
    }

    /// Whether the catalogue knows how to place it.
    ///
    /// An unresolved pinout has no pins to wire and no symbol to draw, so it
    /// is listed and not offered.
    #[must_use]
    pub fn is_unresolved(&self) -> bool {
        self.symbol == Symbol::Unresolved
    }

    /// Whether this is a part someone would put on a sheet.
    #[must_use]
    pub fn is_placeable(&self) -> bool {
        !self.is_internal() && !self.is_unresolved()
    }
}

/// Every part the installation has.
#[derive(Debug, Clone, Default)]
pub struct Catalogue {
    entries: Vec<Entry>,
}

impl Catalogue {
    /// Reads SPICE catalogue files and native TSMLD macro descriptors.
    #[must_use]
    pub fn read_installation(root: &Path) -> Self {
        let mut result = Self::read_folder(&folder_in(root));
        result
            .entries
            .extend(crate::native_macro_catalogue::read(root));
        result.entries.sort_by(|left, right| {
            left.name
                .cmp(&right.name)
                .then_with(|| left.source.cmp(&right.source))
        });
        result
    }

    /// Reads every catalogue file in a folder.
    ///
    /// A file that cannot be read, or that holds nothing an entry can be made
    /// of, is passed over rather than stopping the rest: one bad file in six
    /// hundred should not leave the interface with no parts at all.
    #[must_use]
    pub fn read_folder(folder: &Path) -> Self {
        let Ok(inside) = std::fs::read_dir(folder) else {
            return Self::default();
        };
        let mut entries = Vec::new();
        for file in inside.flatten() {
            let path = file.path();
            if path
                .extension()
                .is_some_and(|ending| ending.eq_ignore_ascii_case(CATALOGUE_EXTENSION))
            {
                entries.extend(read_file(&path));
            }
        }
        entries.sort_by(|left, right| left.name.cmp(&right.name));
        Self { entries }
    }

    /// Add migrated SPICE entries, keeping installed entries with identical
    /// saved identities first.
    pub fn add_user_catalogue(&mut self, folder: &Path) {
        let migrated = Self::read_folder(folder);
        if migrated.entries.is_empty() {
            return;
        }
        let source_key = |entry: &Entry| {
            entry
                .source
                .file_name()
                .unwrap_or_default()
                .to_ascii_lowercase()
        };
        let mut installed = std::collections::BTreeMap::<_, Vec<_>>::new();
        for entry in &self.entries {
            installed.entry(source_key(entry)).or_default().push(entry);
        }
        let new_entries = migrated
            .entries
            .into_iter()
            .filter(|entry| {
                installed.get(&source_key(entry)).is_none_or(|entries| {
                    let identity = entry.identity();
                    !entries
                        .iter()
                        .any(|existing| existing.matches_identity(&identity))
                })
            })
            .collect::<Vec<_>>();
        self.entries.extend(new_entries);
        self.entries.sort_by(|left, right| {
            left.name
                .cmp(&right.name)
                .then_with(|| left.source.cmp(&right.source))
        });
    }

    /// A catalogue made of entries already read, which is what a test uses.
    #[must_use]
    pub const fn holding(entries: Vec<Entry>) -> Self {
        Self { entries }
    }

    /// Whether anything was found.
    #[must_use]
    pub const fn is_loaded(&self) -> bool {
        !self.entries.is_empty()
    }

    /// Every part, including the pieces parts are built from.
    #[must_use]
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// The parts anyone would place, which is everything but the pieces and
    /// the ones whose pinout the catalogue never resolved.
    pub fn parts(&self) -> impl Iterator<Item = &Entry> {
        self.entries.iter().filter(|entry| entry.is_placeable())
    }

    /// The parts in one category, by the bracketed name.
    #[must_use]
    pub fn in_category(&self, bracketed: &str) -> Vec<&Entry> {
        self.parts()
            .filter(|entry| entry.bracketed_group().eq_ignore_ascii_case(bracketed))
            .collect()
    }

    /// Every category the installation has parts in, in brackets and in
    /// order.
    #[must_use]
    pub fn categories(&self) -> Vec<String> {
        let names: BTreeSet<String> = self.parts().map(Entry::bracketed_group).collect();
        names.into_iter().collect()
    }

    /// Whether the catalogue has any part in a category.
    ///
    /// This is what [`crate::component_categories`] asks a library, and the
    /// answer differs from the compiled-in list: an installation knows the
    /// categories it actually has parts for.
    #[must_use]
    pub fn knows(&self, bracketed: &str) -> bool {
        self.parts()
            .any(|entry| entry.bracketed_group().eq_ignore_ascii_case(bracketed))
    }

    /// The part with a name, if there is one.
    #[must_use]
    pub fn find(&self, name: &str) -> Option<&Entry> {
        self.entries
            .iter()
            .find(|entry| entry.name.eq_ignore_ascii_case(name))
    }
}

/// The catalogue is what [`crate::component_categories`] means by a library.
///
/// With one loaded, a category is known when the installation actually has a
/// part in it; without one, the compiled-in list stands in. That is the
/// difference the recovered code turns on, and this is the side of it that
/// had nothing behind it until now.
impl CategoryLibrary for Catalogue {
    fn is_loaded(&mut self) -> bool {
        Self::is_loaded(self)
    }

    fn knows(&mut self, category: &str) -> bool {
        Self::knows(self, category)
    }
}

/// The catalogue folder inside an installation.
#[must_use]
pub fn folder_in(installation: &Path) -> PathBuf {
    installation.join(CATALOGUE_FOLDER)
}

/// User SPICE catalogues copied by the migration command.
#[must_use]
pub fn migrated_spice_folder() -> PathBuf {
    use tiara_formats::application_paths::{
        MIGRATED_SPICE_FOLDER, catalogue_directory, user_data_directory,
    };
    catalogue_directory(&user_data_directory()).join(MIGRATED_SPICE_FOLDER)
}

pub(super) fn find_catalogue_file(folder: &Path, filename: &str) -> Option<PathBuf> {
    let path = folder.join(filename);
    if path.is_file() {
        return Some(path);
    }
    let files = std::fs::read_dir(folder).ok()?;
    files
        .flatten()
        .find(|file| file.file_name().eq_ignore_ascii_case(filename))
        .map(|file| file.path())
        .filter(|path| path.is_file())
}

/// Every entry in one catalogue file.
///
/// A file that cannot be read gives none.
#[must_use]
pub fn read_file(path: &Path) -> Vec<Entry> {
    let Ok(bytes) = std::fs::read(path) else {
        return Vec::new();
    };
    let file = tld::File::read_installed(&bytes);
    entries(&file, path)
}

/// One line, where it is an entry.
#[must_use]
pub fn read_line(line: &str, maker: &str) -> Option<Entry> {
    Some(map_entry(&tld::Entry::parse(line)?, maker, Path::new("")))
}

use std::io::{Error, Result, Write};
use tiara_format_ports::{Export, ExportMapper, Import, ImportMapper};
use tiara_format_tld as tld;
pub(crate) use tiara_format_tld::decode_lossy as decode;

fn map_entry(record: &tld::Entry, maker: &str, path: &Path) -> Entry {
    let kind = match record.kind {
        tld::Kind::Subcircuit => Kind::Subcircuit,
        tld::Kind::Model => Kind::Model,
        tld::Kind::VhdlMacro => Kind::VhdlMacro,
        tld::Kind::NativeMacro => Kind::NativeMacro,
    };
    let symbol = match &record.symbol {
        tld::Symbol::Stored { library, device } => Symbol::Stored {
            library: library.clone(),
            device: device.clone(),
        },
        tld::Symbol::Number(name) => Symbol::Default(name.clone()),
        tld::Symbol::Drawn(name) => Symbol::Drawn(name.clone()),
        tld::Symbol::Unresolved(_) => Symbol::Unresolved,
    };
    Entry {
        kind,
        name: record.name.clone(),
        pins: record.pins.clone(),
        symbol,
        category: record.category.clone(),
        maker: maker.into(),
        source: path.into(),
    }
}
fn entries(file: &tld::File, path: &Path) -> Vec<Entry> {
    file.rows
        .iter()
        .filter_map(|row| match row {
            tld::Row::Part(entry) => Some(map_entry(entry, &file.maker, path)),
            tld::Row::Other(_) => None,
        })
        .collect()
}

/// Converts one manufacturer catalogue. The source path is assigned by the caller.
#[derive(Debug, Default)]
pub struct Tld {
    pub source: PathBuf,
    pub encoding: tld::Encoding,
}
impl ImportMapper<tld::File, Catalogue> for Tld {
    type Error = Error;
    fn to_model(&self, file: &tld::File) -> Result<Catalogue> {
        Ok(Catalogue::holding(entries(file, &self.source)))
    }
}
impl ExportMapper<Catalogue, tld::File> for Tld {
    type Error = Error;
    fn to_record(&self, catalogue: &Catalogue) -> Result<tld::File> {
        let maker = &catalogue
            .entries()
            .first()
            .ok_or_else(|| Error::other("Missing catalogue maker"))?
            .maker;
        let mut rows = Vec::new();
        for entry in catalogue.entries() {
            if &entry.maker != maker {
                return Err(Error::other("A TLD file can only name one manufacturer"));
            }
            let symbol = match &entry.symbol {
                Symbol::Default(n) => tld::Symbol::Number(n.clone()),
                Symbol::Stored { library, device } => tld::Symbol::Stored {
                    library: library.clone(),
                    device: device.clone(),
                },
                Symbol::Drawn(name) => tld::Symbol::Drawn(name.clone()),
                Symbol::Unresolved => tld::Symbol::Unresolved(String::new()),
                _ => return Err(Error::other("Symbol has no equivalent TLD reference")),
            };
            let kind = match entry.kind {
                Kind::Subcircuit => tld::Kind::Subcircuit,
                Kind::Model => tld::Kind::Model,
                Kind::VhdlMacro => tld::Kind::VhdlMacro,
                Kind::NativeMacro => tld::Kind::NativeMacro,
            };
            rows.push(tld::Row::Part(tld::Entry {
                kind,
                name: entry.name.clone(),
                pins: entry.pins.clone(),
                symbol,
                category: entry.category.clone(),
                suffix: String::new(),
                comment: None,
            }));
        }
        Ok(tld::File::new(self.encoding, maker.clone(), rows))
    }
}
impl Import<Catalogue> for Tld {
    type Error = Error;
    fn import(&self, bytes: &[u8]) -> Result<Catalogue> {
        self.to_model(&tld::File::parse(bytes)?)
    }
}
impl Export<Catalogue> for Tld {
    type Error = Error;
    fn export(&self, model: &Catalogue, output: &mut dyn Write) -> Result<()> {
        output.write_all(&self.to_record(model)?.encode()?)
    }
}

#[cfg(test)]
#[path = "device_catalogue_tests.rs"]
mod device_catalogue_tests;
