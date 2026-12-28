//! What the component bar holds.
//!
//! The bar's fifteen tabs and every button on them are in a plain text file
//! the installation ships, `compregy.tcr`, which the recovered Edit
//! Component Bar writes back. It reads like this:
//!
//! ```text
//! ; TINA Component Registry V2.0
//! %infineon.tcr
//! [!id_group_basic]:{basic}
//! id_component_ground,2,TGnd,AnaComps.dll,0,basic/ground
//! id_component_resistor,9,TResistor,AnaComps.dll,2,basic/resistor
//! [!id_group_spice_macros]:{manufacturers_models}
//! id_component_operational_amplifiers,-1100,TSpiceMacroCompHandler,[OpAmp],119,…
//! ```
//!
//! A line beginning with `%` names another registry to read in, one
//! beginning with `[` starts a group, and everything else is a button. The
//! marker after the bracket says whether the group is shown: `!` for the
//! ones on the bar, `$` for one that is not.
//!
//! A button's fourth field is either the library that draws it or a
//! bracketed category - the same categories [`crate::device_catalogue`]
//! reads - which is how a button stands for a whole family of parts rather
//! than one.
//!
//! The live bar reads installation and user catalogue registries at run time.
//! The tests read files they write themselves.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

mod catalogues;
pub mod edit;
mod keys;
pub mod pcb;

/// A placed registry component. No installation path or library data is stored.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Identity {
    pub id: String,
    pub name: String,
    pub code: i32,
    pub handler: String,
    pub library: String,
    pub symbol: crate::device_catalogue::Symbol,
    pub designator: String,
}

/// Stock analogue parts whose electrical interpretation is independent
/// of the localized caption and the user's reference designator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinearModel {
    Ground,
    Resistor,
    Capacitor,
    Inductor,
}

impl LinearModel {
    pub(crate) const fn initial_value(self) -> &'static str {
        match self {
            Self::Ground => "",
            Self::Resistor => "1k",
            Self::Capacitor => "100n",
            Self::Inductor => "1m",
        }
    }
}

impl Identity {
    /// Require the registry handler, stock code and actual drawing together.
    /// A library can reuse another provider's numeric device identifiers.
    #[must_use]
    pub fn linear_model(&self) -> Option<LinearModel> {
        use crate::device_catalogue::Symbol;
        if !self
            .library
            .rsplit(['/', '\\'])
            .next()?
            .eq_ignore_ascii_case("AnaComps.dll")
            || !match &self.symbol {
                Symbol::Default(symbol) => symbol == &self.code.to_string(),
                Symbol::Component(code) => i32::from(*code) == self.code,
                _ => false,
            }
        {
            return None;
        }
        let (handler, model) = match (self.id.as_str(), self.code) {
            ("id_component_ground", 2) => ("TGnd", LinearModel::Ground),
            ("id_component_resistor", 9) => ("TResistor", LinearModel::Resistor),
            ("id_component_capacitor", 10) => ("TCapacitor", LinearModel::Capacitor),
            ("id_component_inductor", 11) => ("TInductor", LinearModel::Inductor),
            _ => return None,
        };
        self.handler.eq_ignore_ascii_case(handler).then_some(model)
    }
}

/// What the registry is called in the installation.
pub const REGISTRY_FILE: &str = "compregy.tcr";

use std::io::{Error, Result, Write};
use tiara_format_ports::{Export, ExportMapper, Import, ImportMapper};
use tiara_format_tcr as tcr;

/// Where a button's parts come from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// The library that draws it, such as `AnaComps.dll`.
    Library(String),
    /// A whole category of the catalogue, in brackets, such as `[OpAmp]`.
    Category(String),
}

/// One button on the bar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// What the registry calls it, such as `id_component_resistor`.
    pub id: String,
    /// The number the original knows the component by. Some are negative.
    pub code: i32,
    /// The class that handles it, such as `TResistor`.
    pub handler: String,
    /// Where its parts come from.
    pub source: Source,
    /// Which icon it draws.
    pub icon: u32,
    /// Where that icon lives, such as `basic/resistor`.
    pub icon_path: String,
}

impl Entry {
    /// A concrete DLL component uses its registry code in `DEVICES.DDB`.
    /// Negative codes select a family, and macro paths are not DDB numbers.
    #[must_use]
    pub fn identity(&self) -> Option<Identity> {
        let Source::Library(library) = &self.source else {
            return None;
        };
        let symbol = if self.code > 0 && library.to_ascii_lowercase().ends_with(".dll") {
            crate::device_catalogue::Symbol::Default(self.code.to_string())
        } else if self.handler == "TMacroHandler" {
            let relative = library.strip_prefix("$TINA\\")?.replace('\\', "/");
            let _ = crate::macro_symbol::file_in(Path::new("."), &relative)?;
            crate::device_catalogue::Symbol::Macro(relative)
        } else {
            return None;
        };
        Some(Identity {
            id: self.id.clone(),
            name: self.caption(),
            code: self.code,
            handler: self.handler.clone(),
            library: library.clone(),
            symbol,
            designator: String::new(),
        })
    }

    /// What the button is called, in words.
    ///
    /// The registry holds no caption - the original looks one up - so the
    /// name comes from the end of the icon path, which is the same word,
    /// and from the id where there is no path.
    #[must_use]
    pub fn caption(&self) -> String {
        let stem = self
            .icon_path
            .rsplit('/')
            .next()
            .filter(|last| !last.is_empty())
            .unwrap_or_else(|| self.id.trim_start_matches("id_component_"));
        in_words(stem)
    }
}

/// One tab of the bar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    /// What the registry calls it, such as `id_group_basic`.
    pub id: String,
    /// Whether the bar shows it.
    pub shown: bool,
    /// Where its own icon lives, where it names one.
    pub icon_path: Option<String>,
    /// The buttons on it, in the order the bar draws them.
    pub entries: Vec<Entry>,
}

impl Group {
    /// What the tab is called, from its id.
    ///
    /// The bar's own captions are looked up by the original and are not in
    /// the file, so this is the id in words - which is right for most of
    /// them and close for the rest.
    #[must_use]
    pub fn caption(&self) -> String {
        in_words(self.id.trim_start_matches("id_group_"))
    }
}

/// The whole bar.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Registry {
    groups: Vec<Group>,
    keys: keys::Index,
}

impl Registry {
    /// Reads a registry, and every registry it reads in.
    ///
    /// A file that cannot be read gives nothing rather than failing: a bar
    /// with no buttons is what an installation that is not there looks
    /// like.
    #[must_use]
    pub fn read(path: &Path) -> Self {
        let mut groups = Vec::new();
        let mut seen = BTreeSet::new();
        read_into(path, &mut groups, &mut seen);
        Self::holding(groups)
    }

    /// A registry made of groups already read, which is what a test uses.
    #[must_use]
    pub fn holding(groups: Vec<Group>) -> Self {
        let keys = keys::Index::for_groups(&groups);
        Self { groups, keys }
    }

    /// Whether anything was found.
    #[must_use]
    pub const fn is_loaded(&self) -> bool {
        !self.groups.is_empty()
    }

    /// Every group, shown or not.
    #[must_use]
    pub fn groups(&self) -> &[Group] {
        &self.groups
    }

    /// The tabs the bar shows, in order.
    #[must_use]
    pub fn tabs(&self) -> Vec<&Group> {
        self.groups.iter().filter(|group| group.shown).collect()
    }

    /// How many buttons there are altogether.
    #[must_use]
    pub fn buttons(&self) -> usize {
        self.groups.iter().map(|group| group.entries.len()).sum()
    }
}

/// The registry inside an installation.
#[must_use]
pub fn file_in(installation: &Path) -> PathBuf {
    installation.join(REGISTRY_FILE)
}

/// Reads one file into the groups, following what it reads in.
///
/// A file already read is not read again, so a registry that names itself -
/// directly or round a circle - stops rather than going on for ever.
fn read_into(path: &Path, groups: &mut Vec<Group>, seen: &mut BTreeSet<PathBuf>) {
    let full = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    if !seen.insert(full) {
        return;
    }
    let Ok(bytes) = std::fs::read(path) else {
        return;
    };
    for row in tcr::File::read_installed(&bytes).rows {
        match row {
            tcr::Row::Include(name) => {
                let beside = path.parent().unwrap_or_else(|| Path::new(".")).join(name);
                read_into(&beside, groups, seen);
            }
            tcr::Row::Header(header) => groups.push(map_group(&header)),
            tcr::Row::Button(button) => {
                if let Some(group) = groups.last_mut() {
                    group.entries.push(map_button(&button));
                }
            }
            tcr::Row::Other(_) => {}
        }
    }
}

fn map_group(h: &tcr::Header) -> Group {
    Group {
        id: h.id.clone(),
        shown: h.marker == '!',
        icon_path: h.icon.clone(),
        entries: Vec::new(),
    }
}
fn source(field: &str) -> Source {
    if field.starts_with('[') && field.ends_with(']') {
        Source::Category(field.to_owned())
    } else {
        Source::Library(field.to_owned())
    }
}
fn map_button(b: &tcr::Button) -> Entry {
    Entry {
        id: b.id.clone(),
        code: b.code,
        handler: b.handler.clone(),
        source: source(&b.source),
        icon: b.icon,
        icon_path: b.path.clone().unwrap_or_default(),
    }
}

#[cfg(test)]
fn read_group(line: &str) -> Option<Group> {
    tcr::Header::parse(line).as_ref().map(map_group)
}
#[cfg(test)]
fn read_entry(line: &str) -> Option<Entry> {
    if let tcr::Row::Button(b) = tcr::Row::installed(line) {
        Some(map_button(&b))
    } else {
        None
    }
}

/// Standalone registry conversion. Trusted installation paths are resolved only
/// by [`Registry::read`] and [`Registry::from_catalogues`].
pub struct Tcr;
impl ImportMapper<tcr::File, Registry> for Tcr {
    type Error = Error;
    fn to_model(&self, file: &tcr::File) -> Result<Registry> {
        let mut groups = Vec::new();
        for row in &file.rows {
            match row {
                tcr::Row::Include(_) => {
                    return Err(Error::other(
                        "A registry include requires a source directory",
                    ));
                }
                tcr::Row::Header(h) => groups.push(map_group(h)),
                tcr::Row::Button(b) => {
                    let group = groups
                        .last_mut()
                        .ok_or_else(|| Error::other("TCR button precedes its group"))?;
                    group.entries.push(map_button(b));
                }
                tcr::Row::Other(_) => {}
            }
        }
        Ok(Registry::holding(groups))
    }
}
impl ExportMapper<Registry, tcr::File> for Tcr {
    type Error = Error;
    fn to_record(&self, registry: &Registry) -> Result<tcr::File> {
        let mut rows = Vec::new();
        for group in registry.groups() {
            rows.push(tcr::Row::Header(tcr::Header {
                marker: if group.shown { '!' } else { '$' },
                id: group.id.clone(),
                icon: group.icon_path.clone(),
                before_icon: if group.icon_path.is_some() {
                    ":".into()
                } else {
                    String::new()
                },
                after_icon: String::new(),
            }));
            for entry in &group.entries {
                let (Source::Category(field) | Source::Library(field)) = &entry.source;
                if source(field) != entry.source {
                    return Err(Error::other("Ambiguous registry source"));
                }
                rows.push(tcr::Row::Button(tcr::Button {
                    id: entry.id.clone(),
                    code: entry.code,
                    handler: entry.handler.clone(),
                    source: field.clone(),
                    icon: entry.icon,
                    path: (!entry.icon_path.is_empty()).then(|| entry.icon_path.clone()),
                    extra: Vec::new(),
                }));
            }
        }
        Ok(tcr::File::new(rows))
    }
}
impl Import<Registry> for Tcr {
    type Error = Error;
    fn import(&self, bytes: &[u8]) -> Result<Registry> {
        self.to_model(&tcr::File::parse(bytes)?)
    }
}
impl Export<Registry> for Tcr {
    type Error = Error;
    fn export(&self, model: &Registry, out: &mut dyn Write) -> Result<()> {
        out.write_all(&self.to_record(model)?.encode()?)
    }
}

/// An identifier as words: underscores become spaces and each word is
/// capitalised.
fn in_words(id: &str) -> String {
    let mut out = String::with_capacity(id.len());
    let mut starting = true;
    for letter in id.chars() {
        if letter == '_' {
            out.push(' ');
            starting = true;
            continue;
        }
        if starting {
            out.extend(letter.to_uppercase());
            starting = false;
        } else {
            out.push(letter);
        }
    }
    out
}

#[cfg(test)]
#[path = "component_registry_tests.rs"]
mod component_registry_tests;
