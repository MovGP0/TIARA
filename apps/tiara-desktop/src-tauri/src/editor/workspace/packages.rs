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
    schematic_document::Part,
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
pub(super) struct Libraries {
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

    fn set_packages(&mut self, packages: Libraries) {
        self.packages = packages;
        for document in &mut self.open {
            document.editor.printing = None;
        }
    }
}

impl Libraries {
    fn at(name: &str, home: Option<&Path>, catalogue: &Path) -> Self {
        let mut result = Self::default();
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
        let mut cache = self.cache.borrow_mut();
        if cache.len() > 2048 {
            cache.clear();
        }
        let mut pending = BTreeMap::<String, Vec<Key>>::new();
        for symbol in &snapshot.symbols {
            let Some(part) = parts.get(&symbol.id) else {
                continue;
            };
            let Some(key) = key_for(part, symbol) else {
                continue;
            };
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
            let pads: Vec<_> = part
                .pins
                .iter()
                .enumerate()
                .map(|(index, pin)| {
                    if key.0 == SectionKind::DigitalIcs {
                        // Native logical order is verified by the matching DDB
                        // drawing. Visible names on gates may be zero-based.
                        package.pads_by_number(u32::try_from(index + 1).unwrap_or_default())
                    } else {
                        package.pads_by_name(&pin.name)
                    }
                    .to_vec()
                })
                .collect();
            if pads.iter().any(|p| !p.is_empty()) {
                symbol.package_pads = pads;
            }
        }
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

fn library_key(component: &str) -> (&str, &str) {
    component.split_once(':').unwrap_or(("TINA", component))
}

fn key_for(part: &Part, symbol: &super::super::PartSymbol) -> Option<Key> {
    if !symbol.available {
        return None;
    }
    let tag = symbol.class?;
    let section = if tiara_circuit::stock_components::kind_for_native_tag(tag).is_some() {
        SectionKind::Mixed
    } else if tiara_circuit::symbol_library::stock_symbol_for_native_tag(tag).is_some()
        && !matches!(tag, 0x05ed | 0x05ff)
    {
        // Of the verified digital symbols, pulse and clock are sources.
        SectionKind::DigitalIcs
    } else {
        return None;
    };
    Some((section, part.native_package_selection()?.clone()))
}

#[cfg(test)]
#[path = "package_tests.rs"]
mod tests;
