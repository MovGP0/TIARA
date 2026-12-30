//! Runtime PCB assignment is a view of the current catalogue. No electrical
//! terminal, edit history or document content changes when the catalogue changes.

use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
};

use tiara_circuit::{
    package::{Package, PackageSelection},
    schematic_document::{Part, Pin},
    schematic_file::MACRO_RECORD_TAG,
    stock_components::{CURRENT_ARROW_TAG, OP_AMP_TAG, VOLTAGE_TAP_TAG},
    symbol_library::{D_FLIP_FLOP_TAG, JK_FLIP_FLOP_TAG, LATCH_TAG},
};
use tiara_format_pdb::{
    Pdb, SectionKind,
    codec::{Document, MAX_BYTES},
    mapper::{CheckedPackage, PackageMapper},
};
use tiara_formats::application_paths::{catalogue_directory, user_data_directory};

use super::{Snapshot, Workspace};

type Key = (SectionKind, PackageSelection);

#[derive(Default, Debug)]
pub(in crate::editor) struct Libraries {
    #[cfg(feature = "desktop")]
    name: Option<String>,
    folders: Vec<PathBuf>,
    cache: RefCell<BTreeMap<Key, Result<Package, String>>>,
}

impl Workspace {
    /// Set the presentation catalogue for existing and future tabs.
    /// The persisted name is accepted only from the editor's library table.
    pub fn configure_pcb_library(&mut self, name: &str) {
        self.set_packages(Libraries::at(
            name,
            std::env::var_os("TIARA_TINA_HOME")
                .map(PathBuf::from)
                .as_deref(),
            &catalogue_directory(&user_data_directory()),
        ));
    }

    pub(super) fn set_packages(&mut self, packages: Libraries) {
        self.packages = packages;
        for document in &mut self.open {
            document.editor.printing = None;
        }
    }
}

impl Libraries {
    pub(super) fn at(name: &str, home: Option<&Path>, catalogue: &Path) -> Self {
        let mut result = Self {
            #[cfg(feature = "desktop")]
            name: Some(name.into()),
            folders: Vec::new(),
            cache: RefCell::default(),
        };
        if tiara_core::editor_settings::PCB_LIBRARIES
            .iter()
            .any(|(_, id)| *id == name)
        {
            if let Some(home) = home {
                result.folders.push(home.join(format!("{name}.PCB")));
            }
            if name == "TINA" {
                result.folders.push(catalogue.join("DATABASES"));
            }
        }
        result
    }

    pub(super) fn clear(&mut self) {
        self.cache.get_mut().clear();
    }

    pub(super) fn annotate(&self, snapshot: &mut Snapshot) {
        if self.folders.is_empty() || snapshot.symbols.is_empty() {
            return;
        }
        let parts: BTreeMap<_, _> = snapshot
            .parts
            .iter()
            .filter(|part| {
                !part.hidden && !part.pins.is_empty() && part.native_package_selection().is_some()
            })
            .map(|part| (part.id.number(), part))
            .collect();
        if parts.is_empty() {
            return;
        }
        self.load(
            snapshot
                .symbols
                .iter()
                .filter_map(|symbol| key_for(parts.get(&symbol.id)?, symbol)),
        );
        let cache = self.cache.borrow();
        for symbol in &mut snapshot.symbols {
            let Some(part) = parts.get(&symbol.id) else {
                continue;
            };
            let Some(key) = key_for(part, symbol) else {
                continue;
            };
            let Some(Ok(package)) = cache.get(&key) else {
                continue;
            };
            symbol.package_pads = if symbol.class == Some(MACRO_RECORD_TAG) {
                macro_pads(
                    part.native_macro_package_names().unwrap_or_default(),
                    package,
                )
            } else {
                pads_for(&part.pins, symbol.class, key.0, package)
            };
        }
    }

    fn load(&self, keys: impl IntoIterator<Item = Key>) {
        let mut cache = self.cache.borrow_mut();
        if cache.len() > 2048 {
            cache.clear();
        }
        let mut pending = BTreeMap::<String, BTreeSet<Key>>::new();
        for key in keys {
            if !cache.contains_key(&key) {
                let (stem, _) = library_key(&key.1.id.component);
                pending
                    .entry(stem.to_ascii_uppercase())
                    .or_default()
                    .insert(key);
            }
        }
        // Decode each requested database once on cache misses, including
        // misses for unavailable libraries. Changing or reloading clears both.
        for (stem, keys) in pending {
            self.resolve(&stem, keys, |key, result| {
                cache.insert(key, result.map(CheckedPackage::into_package));
            });
        }
    }

    // Resolve each alias independently, but always from one complete
    // definition. In particular a missing unit is not a missing package.
    fn resolve(
        &self,
        stem: &str,
        mut pending: BTreeSet<Key>,
        mut accept: impl FnMut(Key, Result<CheckedPackage, String>),
    ) {
        let mut reason = format!("Cannot find this footprint in {stem}.PDB.");
        for folder in &self.folders {
            if pending.is_empty() {
                break;
            }
            let bytes = match read_database(folder, stem) {
                Ok(None) => continue,
                Ok(Some(bytes)) => bytes,
                Err(why) => {
                    reason = format!(
                        "Cannot uniquely resolve {stem}.PDB in {}: {why}",
                        folder.display()
                    );
                    break;
                }
            };
            let database = match Document::parse(&bytes) {
                Ok(database) => database,
                Err(why) => {
                    reason = format!("Cannot read {stem}.PDB in {}: {why}", folder.display());
                    break;
                }
            };
            pending.retain(|key| {
                let selected = &key.1;
                let id = &selected.id;
                let (_, component) = library_key(&id.component);
                let request = Pdb {
                    section: key.0,
                    component,
                    footprint: &id.footprint,
                    unit: id.unit,
                };
                match PackageMapper(request).checked(&database, &selected.permutations) {
                    Err(why) if why.kind() == io::ErrorKind::NotFound => return true,
                    result => accept(
                        key.clone(),
                        result.map_err(|why| format!("{stem}.PDB in {}: {why}", folder.display())),
                    ),
                }
                false
            });
        }
        for key in pending {
            accept(key, Err(reason.clone()));
        }
    }

    #[cfg(feature = "desktop")]
    pub(super) fn name(&self) -> &str {
        self.name.as_deref().unwrap_or("ALTIUM")
    }

    #[cfg(feature = "desktop")]
    pub(super) fn same_catalogue(&self, other: &Self) -> bool {
        self.name() == other.name() && self.folders == other.folders
    }

    #[cfg(feature = "desktop")]
    pub(super) fn fpl_roots(&self) -> impl Iterator<Item = (&'static str, &Path)> {
        self.folders.iter().filter_map(|path| {
            if self.name() != "TINA" {
                return None;
            }
            let source = if path.ends_with("DATABASES") {
                "catalog"
            } else {
                "installation"
            };
            Some((source, path.parent()?))
        })
    }

    #[cfg(feature = "desktop")]
    pub(super) fn for_export(&self) -> Self {
        Self {
            name: self.name.clone(),
            folders: self.folders.clone(),
            cache: RefCell::default(),
        }
    }

    #[cfg(feature = "desktop")]
    pub(super) fn project(
        &self,
        doc: &tiara_circuit::schematic_document::Document,
    ) -> Result<tiara_circuit::pcb::Board, String> {
        use tiara_circuit::schematic_document::Document as Schematic;
        fn collect(doc: &Schematic, keys: &mut Vec<Key>) {
            for part in doc.parts() {
                if let Some(body) = doc.macro_body(part.id) {
                    collect(body, keys);
                } else if let Some(key) = doc
                    .native_component_class(part.id)
                    .and_then(|tag| key_for_class(part, tag))
                {
                    keys.push(key);
                }
            }
        }
        let mut keys = Vec::new();
        collect(doc, &mut keys);
        self.load(keys);
        let cache = self.cache.borrow();
        tiara_circuit::pcb::project(doc, |scope, part| {
            let class = scope.native_component_class(part.id);
            let key = class
                .and_then(|tag| key_for_class(part, tag))
                .ok_or("Unsupported component class or PCB package selection.")?;
            let package = cache
                .get(&key)
                .ok_or("Missing package lookup")?
                .as_ref()
                .map_err(|why| {
                    format!(
                        "Cannot verify footprint '{}' in the {} PCB library: {why}",
                        key.1.id.footprint,
                        self.name()
                    )
                })?;
            Ok(pads_for(&part.pins, class, key.0, package))
        })
    }
}

fn regular(info: &fs::Metadata, directory: bool) -> io::Result<()> {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
        if info.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Err(io::Error::other(
                "Junctions and links are not catalogue entries.",
            ));
        }
    }
    let valid = if directory {
        info.is_dir()
    } else {
        info.is_file()
    };
    if !valid {
        return Err(io::Error::other("Expected a regular catalogue entry."));
    }
    Ok(())
}

// Never join a component-supplied filename onto the catalogue path.
// Check every matching directory entry, even on case-sensitive systems.
fn child(parent: &Path, name: &str, directory: bool) -> io::Result<Option<PathBuf>> {
    match fs::symlink_metadata(parent) {
        Ok(info) => regular(&info, true)?,
        Err(why) if why.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(why) => return Err(why),
    }
    let mut found = None;
    for candidate in fs::read_dir(parent)? {
        let entry = candidate?;
        if !entry.file_name().eq_ignore_ascii_case(name) {
            continue;
        }
        if found.is_some() {
            return Err(io::Error::other(format!("Duplicate {name} entries.")));
        }
        let path = entry.path();
        regular(&fs::symlink_metadata(&path)?, directory)?;
        found = Some(path);
    }
    Ok(found)
}

fn read_database(folder: &Path, stem: &str) -> io::Result<Option<Vec<u8>>> {
    let dir = folder
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| io::Error::other("Missing catalogue name."))?;
    let base = folder
        .parent()
        .ok_or_else(|| io::Error::other("Missing catalogue parent."))?;
    let root = if dir == "DATABASES"
        && base
            .file_name()
            .is_some_and(|n| n.eq_ignore_ascii_case("Catalog"))
    {
        let parent = base
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        let Some(catalogue) = child(parent, "Catalog", true)? else {
            return Ok(None);
        };
        catalogue
    } else {
        base.to_path_buf()
    };
    let Some(directory) = child(&root, dir, true)? else {
        return Ok(None);
    };
    let Some(path) = child(&directory, &format!("{stem}.PDB"), false)? else {
        return Ok(None);
    };
    let mut options = fs::OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        use windows_sys::Win32::Storage::FileSystem::FILE_FLAG_OPEN_REPARSE_POINT;
        options.custom_flags(FILE_FLAG_OPEN_REPARSE_POINT);
    }
    let file = options.open(path)?;
    regular(&file.metadata()?, false)?;
    let mut bytes = Vec::new();
    file.take(MAX_BYTES as u64 + 1).read_to_end(&mut bytes)?;
    if bytes.len() > MAX_BYTES {
        return Err(io::Error::other("Package database exceeds 16 MiB."));
    }
    Ok(Some(bytes))
}

// A macro's drawing order can differ from its declaration order, and its
// package names can differ from its pin captions. Use the verified names in
// drawing order, requiring a bijection even for terminals with several pads.
fn macro_pads(names: &[String], package: &Package) -> Vec<Vec<String>> {
    if names.len() != package.terminal_count() {
        return Vec::new();
    }
    let mut seen = BTreeSet::new();
    let mut pads = Vec::with_capacity(names.len());
    for name in names {
        let labels = package.pads_by_name(name);
        if labels.is_empty() || !seen.insert(name) {
            return Vec::new();
        }
        pads.push(labels.to_vec());
    }
    pads
}

fn pads_for(
    pins: &[Pin],
    class: Option<u16>,
    section: SectionKind,
    package: &Package,
) -> Vec<Vec<String>> {
    let names = || pins.iter().map(|pin| pin.name.as_str());
    match class {
        Some(CURRENT_ARROW_TAG | VOLTAGE_TAP_TAG) => {
            let arrow = class == Some(CURRENT_ARROW_TAG);
            // The TCurrentArrow symbol points from terminal 1 to 2. Amet
            // declares that pair by polarity, unlike the numbered drawing.
            let expected = if arrow { ["1", "2"] } else { ["+", "-"] };
            if names().ne(expected) {
                return Vec::new();
            }
            let pair = |keys: [&str; 2]| keys.map(|name| package.pads_by_name(name));
            let polar = pair(["+", "-"]);
            let numbered = pair(["1", "2"]);
            let pads = if arrow && polar.iter().all(|p| p.is_empty()) {
                numbered
            } else if numbered.iter().all(|p| p.is_empty()) {
                polar
            } else {
                return Vec::new();
            };
            if pads.iter().any(|p| p.is_empty()) {
                return Vec::new();
            }
            return pads.map(<[String]>::to_vec).into();
        }
        Some(OP_AMP_TAG) if names().ne(["In+", "In-", "Out", "V+", "V-"]) => {
            return Vec::new();
        }
        // A 74100 drawing is one bit. Its DIP24 entry describes two
        // four-bit banks with a shared enable per bank. The first three
        // ordinal terminals are three data inputs, not D, E and Q.
        Some(LATCH_TAG) => return Vec::new(),
        // The two outputs have different polarity. A substituted drawing
        // with reordered pins must not inherit the storage terminal order.
        Some(JK_FLIP_FLOP_TAG) if names().ne(["J", ">", "K", "~C~", "~Q~", "Q", "~P~"]) => {
            return Vec::new();
        }
        Some(D_FLIP_FLOP_TAG) if names().ne(["D", ">", "~C~", "~Q~", "Q", "~P~"]) => {
            return Vec::new();
        }
        _ => {}
    }
    let pads: Vec<_> = names()
        .enumerate()
        .map(|(index, name)| {
            if section == SectionKind::DigitalIcs {
                // Visible gate names may be zero-based.
                package.pads_by_number(u32::try_from(index + 1).unwrap_or_default())
            } else {
                package.pads_by_name(name)
            }
            .to_vec()
        })
        .collect();
    if pads.iter().all(Vec::is_empty)
        || (matches!(class, Some(D_FLIP_FLOP_TAG | JK_FLIP_FLOP_TAG | OP_AMP_TAG))
            && pads.iter().any(Vec::is_empty))
    {
        Vec::new()
    } else {
        pads
    }
}

fn library_key(component: &str) -> (&str, &str) {
    component.split_once(':').unwrap_or(("TINA", component))
}

fn key_for(part: &Part, symbol: &super::super::PartSymbol) -> Option<Key> {
    if !symbol.available {
        return None;
    }
    // Display only. A macro's outer package does not identify its PCB contents.
    if symbol.class == Some(MACRO_RECORD_TAG) {
        if part.native_macro_drawing()?.pins != part.pins
            || part.native_macro_package_names()?.len() != part.pins.len()
        {
            return None;
        }
        let section = if part.native_macro_is_spice() {
            SectionKind::Spice
        } else {
            SectionKind::Mixed
        };
        return Some((section, part.native_package_selection()?.clone()));
    }
    key_for_class(part, symbol.class?)
}

fn key_for_class(part: &Part, tag: u16) -> Option<Key> {
    let selected = part.native_package_selection()?;
    let section = if tag == OP_AMP_TAG {
        // This analog part is filed under DigitalICs with ordinal terminals.
        // Do not infer the section for a different op-amp from the drawing.
        let (_, component) = library_key(&selected.id.component);
        if !component.eq_ignore_ascii_case("UA741") {
            return None;
        }
        SectionKind::DigitalIcs
    } else if tiara_circuit::stock_components::kind_for_native_tag(tag).is_some() {
        SectionKind::Mixed
    } else if tiara_circuit::symbol_library::stock_symbol_for_native_tag(tag).is_some()
        && !tiara_circuit::schematic_file::digital::single_terminal(tag)
        && !matches!(tag, 0x05ed | 0x05ff)
    {
        // Of the verified digital symbols, pulse and clock are sources.
        SectionKind::DigitalIcs
    } else {
        return None;
    };
    Some((section, selected.clone()))
}

#[cfg(test)]
#[path = "package_tests.rs"]
mod tests;

#[path = "package_replacements.rs"]
mod replacements;
