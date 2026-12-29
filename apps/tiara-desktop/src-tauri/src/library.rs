//! Runtime component inventory. Paths and installed data stay in Rust.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tiara_circuit::component_registry::{self, Registry, Source};
use tiara_circuit::device_catalogue::{self, Catalogue};
use tiara_circuit::symbol_library::{DEFAULT_LIBRARY, SymbolLibrary};
use tiara_formats::application_paths::{
    MIGRATED_SPICE_FOLDER, catalogue_directory, user_data_directory,
};

#[cfg(any(feature = "desktop", test))]
pub mod component_bar;
mod digital;
mod finder;
mod identity;
mod last_component;
#[cfg(test)]
mod registration_tests;
#[cfg(any(feature = "desktop", test))]
pub mod spice_index;
pub use finder::{FinderInventory, FinderTarget};

const PAGE_SIZE: usize = 100;
pub const DRAFT_METERS: [(&str, &str); 4] = [
    ("Voltmeter", "Voltmeter"),
    ("Ammeter", "Ammeter"),
    ("Ohmmeter", "Ohmmeter"),
    ("ImpedanceMeter", "Impedance meter"),
];

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibrarySnapshot {
    pub revision: String,
    pub installed: bool,
    pub total_models: usize,
    pub categories: Vec<String>,
    pub groups: Vec<ComponentGroup>,
}

#[derive(Debug, Serialize)]
pub struct ComponentGroup {
    pub id: String,
    pub name: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub imported: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub registration: Option<String>,
    pub entries: Vec<ComponentEntry>,
}

#[derive(Debug, Serialize)]
pub struct ComponentEntry {
    pub id: String,
    #[serde(rename = "semanticId", skip_serializing_if = "Option::is_none")]
    pub semantic_id: Option<String>,
    pub key: String,
    pub name: String,
    pub kind: Option<&'static str>,
    #[serde(rename = "nativeKind", skip_serializing_if = "Option::is_none")]
    pub native_kind: Option<&'static str>,
    pub category: Option<String>,
    pub variants: Vec<Self>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CatalogueQuery {
    pub text: String,
    pub category: String,
    pub offset: usize,
}

#[derive(Debug, Serialize)]
pub struct CataloguePage {
    pub total: usize,
    pub offset: usize,
    pub limit: usize,
    pub entries: Vec<ModelEntry>,
}

#[derive(Debug, Serialize)]
pub struct ModelEntry {
    pub id: usize,
    pub name: String,
    pub maker: String,
    pub category: String,
    pub kind: &'static str,
    pub pins: Vec<String>,
    pub reason: &'static str,
}

/// Reads the same external registry and catalogue as the reference editor.
#[derive(Debug, Default)]
pub struct ComponentLibrary {
    root: Option<PathBuf>,
    user_catalogue: Option<PathBuf>,
    registry: Registry,
    catalogue: Catalogue,
    variant_symbols: BTreeMap<i32, (String, usize)>,
    identity: identity::Identity,
}

impl ComponentLibrary {
    #[cfg(feature = "desktop")]
    pub(crate) fn describe_macro_shapes(&self, shapes: &mut [crate::editor::macro_wizard::Shape]) {
        use tiara_circuit::{device_catalogue::Symbol, symbol_library::DEFAULT_LIBRARY};
        let mut keys = BTreeMap::new();
        for shape in shapes {
            let library = shape.library.as_deref().unwrap_or(DEFAULT_LIBRARY);
            keys.entry(library.to_ascii_lowercase())
                .or_insert_with(BTreeMap::new)
                .insert(shape.device.as_str(), &mut shape.functions);
        }
        let mut add = |library: &str, device: &str, function: &str| {
            if !function.is_empty()
                && let Some(devices) = keys.get_mut(&library.to_ascii_lowercase())
                && let Some(matches) = devices.get_mut(device)
                && !matches.iter().any(|name| name == function)
            {
                matches.push(function.to_owned());
            }
        };
        for entry in self.catalogue.parts() {
            match &entry.symbol {
                Symbol::Default(device) => add(DEFAULT_LIBRARY, device, entry.group()),
                Symbol::Stored { library, device } => add(library, device, entry.group()),
                _ => {}
            }
        }
        for group in self.registry.groups().iter().filter(|group| group.shown) {
            for entry in &group.entries {
                if entry.code > 0 && matches!(entry.source, Source::Library(_)) {
                    add(DEFAULT_LIBRARY, &entry.code.to_string(), &entry.caption());
                }
            }
        }
    }

    #[cfg(test)]
    pub(crate) fn holding_catalogue(catalogue: Catalogue) -> Self {
        Self {
            catalogue,
            ..Self::default()
        }
    }

    #[cfg(test)]
    pub(crate) fn holding_registry(registry: Registry) -> Self {
        Self {
            registry,
            ..Self::default()
        }
    }

    /// Resolves a registry selection key from the current Rust-owned inventory.
    ///
    /// # Errors
    /// Refuses unknown IDs without accepting paths or symbol codes from the UI.
    pub fn component(&self, id: &str) -> Result<component_registry::Entry, String> {
        self.component_entry(self.identity.raw_component(id)?)
    }

    fn component_entry(&self, id: &str) -> Result<component_registry::Entry, String> {
        let (family_id, code) = id
            .rsplit_once('@')
            .map_or((id, None), |(id, code)| (id, code.parse::<i32>().ok()));
        let family = self
            .registry
            .entry_for_key(family_id)
            .ok_or("This registry component is no longer available.")?;
        if id == family_id {
            return Ok(family.clone());
        }
        code.and_then(|code| tiara_core::registry_variants::entry(family, code))
            .map(|mut entry| {
                if let Some((designator, _)) = self.variant_symbols.get(&entry.code) {
                    entry.icon_path = format!("{} {designator}", family.caption());
                }
                entry
            })
            .ok_or_else(|| "This component variant is not in the registered family.".into())
    }

    /// Resolves an inventory ID without accepting a path or model from the UI.
    ///
    /// # Errors
    /// Refuses missing and internal catalogue entries.
    pub fn model(&self, id: usize) -> Result<&device_catalogue::Entry, String> {
        let index = id.checked_sub(self.identity.model_start(self.catalogue.entries().len())?);
        index
            .and_then(|index| self.catalogue.entries().get(index))
            .filter(|entry| !entry.is_internal())
            .ok_or_else(|| {
                "This catalogue selection is no longer available. Select the model again.".into()
            })
    }

    fn model_id(&self, index: usize) -> Result<usize, String> {
        self.identity
            .model_start(self.catalogue.entries().len())?
            .checked_add(index)
            .ok_or_else(|| "The model selection ID is out of range.".into())
    }

    #[must_use]
    pub fn from_environment() -> Self {
        let root = std::env::var_os("TIARA_TINA_HOME").map(PathBuf::from);
        Self::with_user_catalogue(
            root.as_deref(),
            &catalogue_directory(&user_data_directory()),
        )
    }

    pub(crate) fn with_user_catalogue(root: Option<&Path>, folder: &Path) -> Self {
        let mut library = Self::load(root, Some(folder.to_path_buf()));
        library
            .catalogue
            .add_user_catalogue(&folder.join(MIGRATED_SPICE_FOLDER));
        library
    }

    #[must_use]
    pub fn at(root: Option<&Path>) -> Self {
        Self::load(root, None)
    }

    fn load(root: Option<&Path>, user_catalogue: Option<PathBuf>) -> Self {
        let mut result = Self {
            registry: Registry::from_catalogues(root, user_catalogue.as_deref()),
            root: root.map(Path::to_path_buf),
            user_catalogue,
            ..Self::default()
        };
        result.variant_symbols = result
            .symbols()
            .drawings_in(DEFAULT_LIBRARY)
            .iter()
            .filter_map(|(name, drawing)| {
                name.parse::<i32>()
                    .ok()
                    .map(|code| (code, (drawing.designator.clone(), drawing.pins.len())))
            })
            .collect();
        if let Some(root) = root {
            result.catalogue = Catalogue::read_installation(root);
            for (code, definition) in
                tiara_circuit::component_catalogue::read(&root.join("clcf.cat")).unwrap_or_default()
            {
                if let Some(drawing) = definition.drawing {
                    result
                        .variant_symbols
                        .entry(i32::from(code))
                        .or_insert((definition.name, drawing.pins.len()));
                }
            }
        }
        result
    }

    pub(crate) fn symbols(&self) -> SymbolLibrary {
        self.user_catalogue.as_ref().map_or_else(
            || SymbolLibrary::at(self.root()),
            |directory| SymbolLibrary::with_user_catalogue(self.root(), directory.clone()),
        )
    }

    #[must_use]
    pub(crate) fn root(&self) -> Option<PathBuf> {
        self.root.clone()
    }

    #[must_use]
    pub fn snapshot(&self) -> LibrarySnapshot {
        LibrarySnapshot {
            revision: self.identity.revision.clone(),
            installed: self.registry.is_loaded() || self.catalogue.is_loaded(),
            total_models: self
                .catalogue
                .entries()
                .iter()
                .filter(|entry| !entry.is_internal())
                .count(),
            categories: self
                .catalogue
                .categories()
                .into_iter()
                .map(|category| category.trim_matches(['[', ']']).to_owned())
                .collect(),
            groups: self
                .registry
                .groups()
                .iter()
                .enumerate()
                .filter(|(_, group)| group.shown)
                .map(|(i, group)| ComponentGroup {
                    id: self.registry.group_key(i),
                    imported: self.registry.imported(i),
                    registration: self.registry.registration(i).map(str::to_owned),
                    name: group.caption(),
                    entries: group
                        .entries
                        .iter()
                        .enumerate()
                        .map(|(j, entry)| {
                            let id = self.registry.entry_key(i, j);
                            ComponentEntry {
                                semantic_id: (id != entry.id).then(|| entry.id.clone()),
                                key: self.identity.component(&id),
                                name: entry.caption(),
                                kind: basic_kind(entry),
                                native_kind: native_registry_kind(entry),
                                category: match &entry.source {
                                    Source::Category(category) => {
                                        Some(category.trim_matches(['[', ']']).to_owned())
                                    }
                                    Source::Library(_) => None,
                                },
                                variants: tiara_core::registry_variants::codes(entry)
                                    .into_iter()
                                    .filter(|code| self.variant_symbols.contains_key(code))
                                    .map(|code| ComponentEntry {
                                        semantic_id: (id != entry.id)
                                            .then(|| format!("{}@{code}", entry.id)),
                                        id: format!("{id}@{code}"),
                                        key: self.identity.component(&format!("{id}@{code}")),
                                        name: self.component_variant_name(code),
                                        kind: None,
                                        native_kind: None,
                                        category: None,
                                        variants: Vec::new(),
                                    })
                                    .collect(),
                                id,
                            }
                        })
                        .collect(),
                })
                .collect(),
        }
    }

    fn component_variant_name(&self, code: i32) -> String {
        self.variant_symbols.get(&code).map_or_else(
            || format!("Variant {code}"),
            |(designator, pins)| format!("{designator} · {pins} terminals ({code})"),
        )
    }

    /// Returns one bounded page without exposing installation paths.
    ///
    /// # Errors
    /// Refuses oversized search text before inspecting the catalogue.
    pub fn search(&self, query: &CatalogueQuery) -> Result<CataloguePage, String> {
        if query.text.len() > 256 || query.category.len() > 128 {
            return Err("Use a shorter component search.".into());
        }
        let text = query.text.trim().to_lowercase();
        let matching: Vec<_> = self
            .catalogue
            .entries()
            .iter()
            .enumerate()
            .filter(|(_, entry)| {
                !entry.is_internal()
                    && (query.category.is_empty()
                        || entry.group().eq_ignore_ascii_case(&query.category))
                    && (text.is_empty()
                        || [&entry.name, &entry.maker, &entry.category]
                            .into_iter()
                            .any(|field| field.to_lowercase().contains(&text)))
            })
            .collect();
        let total = matching.len();
        let offset = query.offset.min(total.saturating_sub(1)) / PAGE_SIZE * PAGE_SIZE;
        let entries = matching
            .into_iter()
            .skip(offset)
            .take(PAGE_SIZE)
            .map(|(id, entry)| {
                Ok(ModelEntry {
                    id: self.model_id(id)?,
                    name: entry.name.clone(),
                    maker: entry.maker.clone(),
                    category: entry.category.clone(),
                    kind: entry.kind.word(),
                    pins: entry.pins.clone(),
                    reason: if entry.is_unresolved() {
                        "The installed catalogue has no resolved pinout."
                    } else {
                        ""
                    },
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        Ok(CataloguePage {
            total,
            offset,
            limit: PAGE_SIZE,
            entries,
        })
    }
}

pub fn native_registry_kind(entry: &component_registry::Entry) -> Option<&'static str> {
    let kind = match (entry.id.as_str(), entry.handler.as_str()) {
        // For generators the stock device code and DLL-backed default drawing
        // identify the native source, independent of the installed handler name.
        ("id_component_voltage_generator", _) => "VG",
        ("id_component_current_generator", _) => "IG",
        ("id_component_speaker", "TSpeaker") => "Speaker",
        ("id_component_nodeset1", "TNodeset1") => "Nodeset1",
        ("id_component_charged_capacitor", "TEnergyCap") => "ChargedCapacitor",
        ("id_component_energy_storing_inductor", "TEnergyInd") => "EnergyStoringInductor",
        _ => return None,
    };
    let code = u16::try_from(entry.code).ok()?;
    (tiara_circuit::stock_components::code_for_name(kind) == Some(code)
        && matches!(
            entry.identity()?.symbol,
            tiara_circuit::device_catalogue::Symbol::Default(_)
        ))
    .then_some(kind)
}

fn basic_kind(entry: &component_registry::Entry) -> Option<&'static str> {
    use component_registry::LinearModel;
    if !matches!(&entry.source, Source::Library(_)) {
        return None;
    }
    match (entry.id.as_str(), entry.code) {
        ("id_component_current_source", 13) => Some("I"),
        ("id_component_voltage_source", 14) => Some("V"),
        _ => entry.identity()?.linear_model().map(|model| match model {
            LinearModel::Ground => "GND",
            LinearModel::Resistor => "R",
            LinearModel::Capacitor => "C",
            LinearModel::Inductor => "L",
        }),
    }
}

#[cfg(test)]
#[path = "library_tests.rs"]
mod library_tests;
