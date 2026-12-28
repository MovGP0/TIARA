//! Runtime PCB assignment is a view of the current catalogue. No electrical
//! terminal, edit history or document content changes when the catalogue changes.

use std::{
    cell::RefCell,
    collections::BTreeMap,
    fs,
    io::Read,
    path::{Path, PathBuf},
};

use tiara_circuit::{
    package::{Package, PackageSelection},
    schematic_document::{Part, Pin},
    stock_components::{CURRENT_ARROW_TAG, OP_AMP_TAG, VOLTAGE_TAP_TAG},
    symbol_library::{D_FLIP_FLOP_TAG, JK_FLIP_FLOP_TAG, LATCH_TAG},
};
use tiara_format_pdb::{
    Pdb, SectionKind,
    codec::{Document, MAX_BYTES},
    mapper::PackageMapper,
};
use tiara_formats::application_paths::{catalogue_directory, user_data_directory};

use super::{Snapshot, Workspace};

type Key = (SectionKind, PackageSelection);

#[derive(Default, Debug)]
pub(in crate::editor) struct Libraries {
    #[cfg(feature = "desktop")]
    name: Option<String>,
    folders: Vec<PathBuf>,
    cache: RefCell<BTreeMap<Key, Option<Package>>>,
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
            let Some(Some(package)) = cache.get(&key) else {
                continue;
            };
            symbol.package_pads = pads_for(&part.pins, symbol.class, key.0, package);
        }
    }

    fn load(&self, keys: impl IntoIterator<Item = Key>) {
        let mut cache = self.cache.borrow_mut();
        if cache.len() > 2048 {
            cache.clear();
        }
        let mut pending = BTreeMap::<String, Vec<Key>>::new();
        for key in keys {
            if let std::collections::btree_map::Entry::Vacant(slot) = cache.entry(key) {
                let (stem, _) = library_key(&slot.key().1.id.component);
                pending
                    .entry(stem.to_ascii_uppercase())
                    .or_default()
                    .push(slot.key().clone());
                slot.insert(None);
            }
        }
        // Decode each requested database once on cache misses, including
        // misses for unavailable libraries. Changing or reloading clears both.
        for (stem, keys) in pending {
            let Some(bytes) = self.read(&stem) else {
                continue;
            };
            let Ok(database) = Document::parse(&bytes) else {
                continue;
            };
            for key in keys {
                let selected = &key.1;
                let id = &selected.id;
                let (_, component) = library_key(&id.component);
                let request = Pdb {
                    section: key.0,
                    component,
                    footprint: &id.footprint,
                    unit: id.unit,
                };
                let package = PackageMapper(request)
                    .with_permutations(&database, &selected.permutations)
                    .ok();
                cache.insert(key, package);
            }
        }
    }

    #[cfg(feature = "desktop")]
    pub(super) fn name(&self) -> &str {
        self.name.as_deref().unwrap_or("ALTIUM")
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
            let package = cache.get(&key).and_then(Option::as_ref).ok_or_else(|| {
                format!(
                    "Cannot verify footprint '{}' in the {} PCB library.",
                    key.1.id.footprint,
                    self.name()
                )
            })?;
            Ok(pads_for(&part.pins, class, key.0, package))
        })
    }

    fn read(&self, stem: &str) -> Option<Vec<u8>> {
        // Match a leaf of an installed catalogue. Never interpret a document
        // string as a path or follow links to a file outside that catalogue.
        for folder in &self.folders {
            let Ok(entries) = fs::read_dir(folder) else {
                continue;
            };
            let mut candidates = entries.flatten().filter(|entry| {
                let path = entry.path();
                path.extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("pdb"))
                    && path
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .is_some_and(|s| s.eq_ignore_ascii_case(stem))
            });
            let Some(entry) = candidates.next() else {
                continue;
            };
            if candidates.next().is_some() || !entry.file_type().ok()?.is_file() {
                return None;
            }
            let mut bytes = Vec::new();
            fs::File::open(entry.path())
                .ok()?
                .take(MAX_BYTES as u64 + 1)
                .read_to_end(&mut bytes)
                .ok()?;
            return (bytes.len() <= MAX_BYTES).then_some(bytes);
        }
        None
    }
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
