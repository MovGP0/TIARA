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
//! Nothing here is committed. The registry is read from the installation at
//! run time, and the tests read files they write themselves.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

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

/// What the registry is called in the installation.
pub const REGISTRY_FILE: &str = "compregy.tcr";

/// What a line that reads in another registry starts with.
const INCLUDE_MARKER: char = '%';

/// What a line that starts a group starts with.
const GROUP_OPEN: char = '[';

/// The marker that says a group is shown on the bar.
const SHOWN_MARKER: char = '!';

/// What a comment starts with.
const COMMENT_MARKER: char = ';';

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
        Self { groups }
    }

    /// A registry made of groups already read, which is what a test uses.
    #[must_use]
    pub const fn holding(groups: Vec<Group>) -> Self {
        Self { groups }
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
    // The installed file is single-byte text, and Latin-1 cannot fail.
    let text: String = bytes.iter().map(|byte| char::from(*byte)).collect();

    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with(COMMENT_MARKER) {
            continue;
        }
        if let Some(named) = line.strip_prefix(INCLUDE_MARKER) {
            let beside = path
                .parent()
                .unwrap_or_else(|| Path::new("."))
                .join(named.trim());
            read_into(&beside, groups, seen);
            continue;
        }
        if line.starts_with(GROUP_OPEN) {
            if let Some(group) = read_group(line) {
                groups.push(group);
            }
            continue;
        }
        if let Some(entry) = read_entry(line)
            && let Some(group) = groups.last_mut()
        {
            group.entries.push(entry);
        }
    }
}

/// One group header.
fn read_group(line: &str) -> Option<Group> {
    let closed = line.find(']')?;
    let inside = line.get(1..closed)?;
    let marker = inside.chars().next()?;
    let id = inside.get(1..)?.trim().to_owned();
    if id.is_empty() {
        return None;
    }

    let icon_path = line
        .get(closed + 1..)
        .and_then(|rest| rest.split_once('{'))
        .and_then(|(_, rest)| rest.split_once('}'))
        .map(|(inside, _)| inside.to_owned());

    Some(Group {
        id,
        shown: marker == SHOWN_MARKER,
        icon_path,
        entries: Vec::new(),
    })
}

/// One button.
fn read_entry(line: &str) -> Option<Entry> {
    let fields: Vec<&str> = line.split(',').map(str::trim).collect();
    // Six fields, or five where the button names no icon path.
    if fields.len() < 5 {
        return None;
    }
    let id = fields[0].to_owned();
    if id.is_empty() {
        return None;
    }
    let code = fields[1].parse().ok()?;
    let handler = fields[2].to_owned();
    let fourth = fields[3];
    let source = if fourth.starts_with('[') && fourth.ends_with(']') {
        Source::Category(fourth.to_owned())
    } else {
        Source::Library(fourth.to_owned())
    };
    let icon = fields[4].parse().unwrap_or_default();
    let icon_path = fields.get(5).copied().unwrap_or_default().to_owned();

    Some(Entry {
        id,
        code,
        handler,
        source,
        icon,
        icon_path,
    })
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
