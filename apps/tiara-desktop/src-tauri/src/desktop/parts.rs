//! A session catalogue and persistent symbol libraries share an opaque ID space.
mod database;
mod files;
pub(super) mod footprint_edit;
pub(super) mod http;
mod models;
mod native;
pub(super) mod pcb_component;
pub(super) mod pcb_footprints;
mod persistence;
mod placement_footprint;
mod reference;
pub(super) mod resources;
mod simulation;
mod store;
pub use placement_footprint::PlacementFootprint;
use serde::Serialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};
pub use store::Store;

use tiara_circuit::spice_netlist::{LocalModel, LocalSubcircuit};
use tiara_format_kicad_symbol::FootprintFilters;
use tiara_parts::{Component, Footprint, LibrarySource};

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(untagged)]
pub enum Selection {
    Device(LocalModel),
    Subcircuit(LocalSubcircuit),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
enum Kind {
    Symbol,
    Footprint,
    Source,
    Database,
    Http,
}

#[derive(Clone, Serialize)]
#[serde(tag = "kind", content = "data", rename_all = "camelCase")]
enum Asset {
    Symbol(Component),
    Footprint(Footprint),
    UnavailableFootprint(UnavailableFootprint),
    Source(LibrarySource, Kind),
    Database(std::sync::Arc<database::Database>),
    Http(std::sync::Arc<http::Library>),
}

#[derive(Clone, Serialize)]
struct UnavailableFootprint {
    name: String,
    description: String,
    tags: String,
    pad_count: usize,
    reason: String,
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Key {
    Named(Kind, String, String),
    Board(PathBuf, usize),
    Fpl(PathBuf, usize),
}

#[derive(Clone)]
struct Item {
    fpl_library: Option<Box<footprint_edit::fpl::Original>>,
    footprint_source: Option<footprint_edit::Source>,
    resources: std::sync::Arc<[tiara_format_kicad_embedded::Resource]>,
    record: Option<usize>,
    root: PathBuf,
    library: String,
    name: String,
    kind: Kind,
    search: String,
    asset: Asset,
}
impl Item {
    fn key(&self) -> Key {
        if let Some(source) = &self.footprint_source
            && source.board()
        {
            return Key::Board(self.root.join(&self.library), source.slot);
        }
        self.record.map_or_else(
            || Key::Named(self.kind, self.library.clone(), self.name.clone()),
            |index| Key::Fpl(self.root.join(&self.library), index),
        )
    }

    fn symbol(root: &Path, alias: &str, c: Component) -> Self {
        let extra = c
            .fields
            .iter()
            .map(|f| f.value.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        let name = c.name.clone();
        let search = format!("{alias}\n{name}\n{extra}").to_lowercase();
        Self {
            fpl_library: None,
            footprint_source: None,
            resources: std::sync::Arc::default(),
            record: None,
            root: root.to_owned(),
            library: alias.into(),
            name,
            kind: Kind::Symbol,
            search,
            asset: Asset::Symbol(c),
        }
    }
    fn new(path: &Path, alias: &str, asset: Asset) -> Result<Self, String> {
        let root = path.parent().ok_or("Missing library folder.")?;
        let (kind, name, extra) = match asset {
            Asset::Symbol(c) => return Ok(Self::symbol(root, alias, c)),
            Asset::Http(ref server) => (
                Kind::Http,
                if server.profile.name.is_empty() {
                    alias.into()
                } else {
                    server.profile.name.clone()
                },
                server.profile.description.clone(),
            ),
            Asset::Database(ref db) => (
                Kind::Database,
                if db.profile.name.is_empty() {
                    alias.into()
                } else {
                    db.profile.name.clone()
                },
                db.profile.description.clone(),
            ),
            Asset::Footprint(ref f) => (
                Kind::Footprint,
                files::name(path)?,
                format!("{} {} {}", f.name, f.description, f.tags),
            ),
            Asset::UnavailableFootprint(ref f) => (
                Kind::Footprint,
                f.name.clone(),
                format!("{} {}", f.description, f.tags),
            ),
            Asset::Source(ref s, _) => (
                Kind::Source,
                s.nickname.clone(),
                format!("{} {}", s.description, s.uri),
            ),
        };
        let search = format!("{alias}\n{name}\n{extra}").to_lowercase();
        Ok(Self {
            fpl_library: None,
            footprint_source: None,
            resources: std::sync::Arc::default(),
            record: None,
            root: root.to_owned(),
            library: alias.into(),
            name,
            kind,
            search,
            asset,
        })
    }
}
#[derive(Default)]
struct Catalogue {
    items: Vec<Item>,
    pending_models: footprint_edit::attachments::Pending,
    keys: BTreeMap<Key, usize>,
    // An embedded name can differ from the filename. None marks a collision.
    footprint_aliases: BTreeMap<(String, String), Option<usize>>,
    variables: BTreeMap<String, PathBuf>,
}
const PAGE_SIZE: usize = 100;
#[derive(Serialize)]
pub struct Row {
    record: Option<usize>,
    unavailable: bool,
    id: usize,
    kind: Kind,
    library: String,
    name: String,
}
#[derive(Serialize)]
pub struct Page {
    total: usize,
    rows: Vec<Row>,
}
#[derive(Serialize)]
pub struct Detail {
    #[serde(rename = "disjointUnits")]
    disjoint_units: BTreeSet<u16>,
    #[serde(rename = "iecReference", skip_serializing_if = "Option::is_none")]
    iec_reference: Option<&'static str>,
    #[serde(rename = "editableFootprint")]
    editable_footprint: bool,
    #[serde(rename = "boardFootprint")]
    board_footprint: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    geometry: Option<tiara_format_kicad_footprint::geometry::Geometry>,
    #[serde(rename = "geometryIssue", skip_serializing_if = "Option::is_none")]
    geometry_issue: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    resources: Vec<resources::Description>,
    library: String,
    record: Option<usize>,
    asset: Asset,
    footprint_id: Option<usize>,
    footprint_issue: Option<String>,
    footprint_check: Option<FootprintComparison>,
    links: Vec<Link>,
}
#[derive(Serialize)]
pub struct FootprintComparison {
    record: Option<usize>,
    library: String,
    name: String,
    check: tiara_parts::PadCheck,
}
#[derive(Serialize)]
struct Link {
    path: String,
    status: String,
}

enum Load {
    File(PathBuf, String, Kind),
    Database(String, std::sync::Arc<database::Database>),
}

impl Store {
    /// Snapshot one standalone footprint. Board instances carry absolute pad
    /// angles, so they cannot be substituted for an unplaced package.
    pub(super) fn board_footprint(&self, name: &str) -> Result<pcb_footprints::Module, String> {
        let catalogue = self.get()?;
        let item = catalogue.item(catalogue.footprint(name)?)?.clone();
        drop(catalogue);
        match (item.asset, item.footprint_source) {
            (Asset::Footprint(footprint), Some(source)) if !source.board() => {
                Ok(pcb_footprints::Module {
                    footprint,
                    graphics: source.board_graphics()?,
                })
            }
            (Asset::UnavailableFootprint(info), _) => Err(info.reason),
            _ => Err(format!("Choose a standalone KiCad footprint for {name}.")),
        }
    }
}

impl Catalogue {
    fn source(&self, id: usize) -> Result<Load, String> {
        let item = self.item(id)?;
        if let Asset::Database(profile) = &item.asset {
            return Ok(Load::Database(item.library.clone(), profile.clone()));
        }
        let Asset::Source(s, kind) = &item.asset else {
            return Err("Expected a library table entry.".into());
        };
        let is_database = s.plugin.eq_ignore_ascii_case("Database") && *kind == Kind::Symbol;
        let is_http = s.plugin.eq_ignore_ascii_case("HTTP") && *kind == Kind::Symbol;
        let legacy = s.plugin.eq_ignore_ascii_case("Legacy");
        if !s.enabled
            || !(is_database || is_http || legacy || s.plugin.eq_ignore_ascii_case("KiCad"))
        {
            return Err("Select an enabled KiCad source.".into());
        }
        let path = files::resolve(&item.root, &s.uri, &self.variables)?;
        if legacy {
            let ext = if *kind == Kind::Symbol { "lib" } else { "mod" };
            if !path.is_file()
                || !path
                    .extension()
                    .is_some_and(|s| s.eq_ignore_ascii_case(ext))
            {
                return Err(format!(
                    "This Legacy library table entry requires a .{ext} file."
                ));
            }
        }
        if is_http
            != path
                .extension()
                .is_some_and(|s| s.eq_ignore_ascii_case("kicad_httplib"))
        {
            return Err("HTTP sources require a .kicad_httplib file.".into());
        }
        if is_database
            != path
                .extension()
                .is_some_and(|s| s.eq_ignore_ascii_case("kicad_dbl"))
        {
            return Err("Database sources require a .kicad_dbl file.".into());
        }
        Ok(Load::File(path, s.nickname.clone(), *kind))
    }

    fn add(&mut self, items: Vec<Item>) -> Result<usize, String> {
        self.add_after(items, || Ok(()))
    }

    // Keep the catalogue locked across the final no-overwrite rename. A
    // rejected library entry must never leave a new file on disk, and a
    // failed file write must never expose an unsaved entry in the session.
    fn add_after(
        &mut self,
        items: Vec<Item>,
        publish: impl FnOnce() -> Result<(), String>,
    ) -> Result<usize, String> {
        if items.is_empty() {
            return Err("No library entries found.".into());
        }
        if self.items.len() + items.len() > 50_000 {
            return Err("Library limit of 50,000 entries exceeded.".into());
        }
        let mut keys = BTreeSet::new();
        for item in &items {
            let key = item.key();
            if self.keys.contains_key(&key) || !keys.insert(key) {
                return Err(format!(
                    "Already loaded or duplicate entry {}:{}",
                    item.library, item.name
                ));
            }
        }
        publish()?;
        let first = self.items.len();
        for item in items {
            // FPL names are aliases only. Each record keeps its own identity,
            // even if another entry of the same name failed physical mapping.
            let alias = match &item.asset {
                Asset::Footprint(_)
                    if item
                        .footprint_source
                        .as_ref()
                        .is_some_and(footprint_edit::Source::board) =>
                {
                    None
                }
                Asset::Footprint(f) if item.record.is_some() || f.name != item.name => {
                    Some(&f.name)
                }
                Asset::UnavailableFootprint(f) => Some(&f.name),
                _ => None,
            };
            if let Some(name) = alias {
                self.footprint_aliases
                    .entry((item.library.clone(), name.clone()))
                    .and_modify(|id| *id = None)
                    .or_insert(Some(self.items.len()));
            }
            self.keys.insert(item.key(), self.items.len());
            self.items.push(item);
        }
        Ok(first)
    }

    fn find(&self, query: &str, offset: usize, footprints_only: bool) -> Page {
        self.search(query, offset, |item| {
            !footprints_only || matches!(item.asset, Asset::Footprint(_))
        })
    }

    fn filtered_footprints(&self, query: &str, offset: usize, filters: &FootprintFilters) -> Page {
        self.search(query, offset, |item| {
            let Asset::Footprint(package) = &item.asset else {
                return false;
            };
            filters.matches(&item.library, &item.name)
                || (item.name != package.name && filters.matches(&item.library, &package.name))
        })
    }

    fn search(&self, query: &str, offset: usize, accept: impl Fn(&Item) -> bool) -> Page {
        let text = query.to_lowercase();
        let terms = text.split_whitespace().collect::<Vec<_>>();
        let mut rows = Vec::new();
        let mut total = 0;
        for (id, item) in self.items.iter().enumerate() {
            if terms.iter().all(|word| item.search.contains(word)) && accept(item) {
                if total >= offset && rows.len() < PAGE_SIZE {
                    rows.push(Row {
                        record: item.record,
                        unavailable: matches!(item.asset, Asset::UnavailableFootprint(_)),
                        id,
                        kind: item.kind,
                        name: item.name.clone(),
                        library: item.library.clone(),
                    });
                }
                total += 1;
            }
        }
        Page { total, rows }
    }

    fn item(&self, id: usize) -> Result<&Item, String> {
        self.items
            .get(id)
            .ok_or_else(|| "Select a loaded library entry.".into())
    }

    fn footprint(&self, reference: &str) -> Result<usize, String> {
        let (library, name) = reference
            .split_once(':')
            .filter(|(l, n)| !l.is_empty() && !n.is_empty() && !n.contains(':'))
            .ok_or_else(|| {
                format!("Invalid footprint reference “{reference}”. Expected Library:Name.")
            })?;
        if let Some(id) = self
            .keys
            .get(&Key::Named(Kind::Footprint, library.into(), name.into()))
        {
            return Ok(*id);
        }
        match self.footprint_aliases.get(&(library.into(), name.into())) {
            Some(Some(id)) => Ok(*id),
            Some(None) => Err(format!(
                "Multiple footprints use the name “{reference}”. Select an entry to compare."
            )),
            None => Err(format!("Footprint “{reference}” is not loaded.")),
        }
    }

    fn compare(&self, symbol: usize, footprint: usize) -> Result<FootprintComparison, String> {
        self.compare_item(self.item(symbol)?, footprint)
    }

    fn compare_item(&self, symbol: &Item, footprint: usize) -> Result<FootprintComparison, String> {
        let Asset::Symbol(component) = &symbol.asset else {
            return Err("Select a symbol.".into());
        };
        let item = self.item(footprint)?;
        if let Asset::UnavailableFootprint(info) = &item.asset {
            return Err(info.reason.clone());
        }
        let Asset::Footprint(package) = &item.asset else {
            return Err("Select a footprint.".into());
        };
        Ok(FootprintComparison {
            record: item.record,
            library: item.library.clone(),
            name: item.name.clone(),
            check: component.check_pads(package),
        })
    }

    fn detail(&self, id: usize) -> Result<Detail, String> {
        Ok(self.detail_item(self.item(id)?))
    }

    fn detail_item(&self, item: &Item) -> Detail {
        let mut links = Vec::new();
        let mut check = |path: &str, kind: &str| {
            if !path.is_empty() {
                let status = if tiara_format_kicad_embedded::is_embedded(path) {
                    resources::find(&item.resources, path, kind)
                        .map_or_else(|why| why, |_| "Embedded".to_owned())
                } else {
                    match files::resolve(&item.root, path, &self.variables) {
                        Ok(p) if p.is_file() || p.is_dir() => "Available".to_owned(),
                        Ok(_) => "Unavailable".to_owned(),
                        Err(why) => why,
                    }
                };
                links.push(Link {
                    path: path.to_owned(),
                    status,
                });
            }
        };
        let mut footprint_id = None;
        let mut footprint_issue = None;
        match &item.asset {
            Asset::Symbol(c) => {
                let reference = c.field("Footprint");
                if !matches!(reference, "" | "~") {
                    match self.footprint(reference) {
                        Ok(index) => footprint_id = Some(index),
                        Err(why) => footprint_issue = Some(why),
                    }
                }
                if let Some(sim) = &c.simulation {
                    check(&sim.library, "other");
                }
                let data = c.field("Datasheet");
                if data != "~"
                    && (!data.contains("://") || tiara_format_kicad_embedded::is_embedded(data))
                {
                    check(data, "datasheet");
                }
            }
            Asset::Footprint(f) => {
                for model in &f.models {
                    check(&model.path, "model");
                }
            }
            Asset::UnavailableFootprint(_) | Asset::Database(_) | Asset::Http(_) => {}
            Asset::Source(s, _) => check(&s.uri, "other"),
        }
        let footprint_check = match footprint_id
            .map(|fp| self.compare_item(item, fp))
            .transpose()
        {
            Ok(check) => check,
            Err(why) => {
                footprint_issue = Some(why);
                None
            }
        };
        Detail {
            disjoint_units: match &item.asset {
                Asset::Symbol(component) => placement_footprint::disjoint_units(component),
                _ => BTreeSet::new(),
            },
            iec_reference: match &item.asset {
                Asset::Symbol(component) => reference::iec_prefix(component),
                _ => None,
            },
            editable_footprint: item.footprint_source.is_some(),
            board_footprint: item
                .footprint_source
                .as_ref()
                .is_some_and(footprint_edit::Source::board),
            geometry: None,
            geometry_issue: None,
            resources: item
                .resources
                .iter()
                .map(resources::Description::from)
                .collect(),
            library: item.library.clone(),
            record: item.record,
            asset: item.asset.clone(),
            footprint_id,
            footprint_issue,
            footprint_check,
            links,
        }
    }
}

#[tauri::command]
pub async fn find_library_parts(
    store: tauri::State<'_, Store>,
    query: String,
    offset: usize,
    footprints_only: Option<bool>,
    symbols_only: Option<bool>,
    library: Option<String>,
    filter_symbol: Option<usize>,
) -> Result<Page, String> {
    store
        .blocking(move |catalogue| {
            if let Some(id) = filter_symbol {
                if footprints_only != Some(true) || symbols_only == Some(true) || library.is_some()
                {
                    return Err("Symbol filters apply only to footprint searches.".into());
                }
                return catalogue.filtered_footprints(&query, offset, id);
            }
            catalogue.find(
                &query,
                offset,
                footprints_only.unwrap_or_default(),
                symbols_only.unwrap_or_default(),
                library.as_deref(),
            )
        })
        .await
}

#[tauri::command]
pub async fn symbol_libraries(
    store: tauri::State<'_, Store>,
) -> Result<Vec<persistence::Library>, String> {
    store
        .blocking(|catalogue| catalogue.symbols()?.libraries())
        .await
}

#[derive(serde::Deserialize)]
#[serde(tag = "action", rename_all = "lowercase", deny_unknown_fields)]
pub(super) enum Edit {
    Replace {
        id: usize,
        text: String,
        fields: Option<Vec<tiara_parts::Field>>,
    },
    Add {
        text: String,
    },
    Delete {
        id: usize,
    },
    Rename {
        name: String,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum LibraryFormat {
    #[serde(rename = "kicad_sym")]
    KiCad,
    SchLib,
    IntLib,
    Ddb,
    Tld,
}

impl LibraryFormat {
    fn parse(value: &str) -> Result<Self, String> {
        use serde::de::value::{Error, StrDeserializer};
        serde::Deserialize::deserialize(StrDeserializer::<Error>::new(value))
            .map_err(|_| format!("Unsupported library format: {value}"))
    }

    const fn extension(self) -> &'static str {
        match self {
            Self::KiCad => "kicad_sym",
            Self::SchLib => "schlib",
            Self::IntLib => "intlib",
            Self::Ddb => "ddb",
            Self::Tld => "tld",
        }
    }
}

#[derive(Serialize)]
pub(super) struct Definition {
    text: String,
    fields: Vec<tiara_parts::Field>,
}

#[derive(Serialize)]
pub(super) struct ChangedLibrary {
    name: String,
    id: usize,
}

#[tauri::command]
pub(super) async fn library_definition(
    store: tauri::State<'_, Store>,
    id: usize,
) -> Result<Definition, String> {
    store
        .blocking(move |catalogue| catalogue.definition(id))
        .await
}

#[tauri::command]
pub(super) async fn change_symbol_library(
    store: tauri::State<'_, Store>,
    library: String,
    revision: usize,
    edit: Edit,
) -> Result<ChangedLibrary, String> {
    store
        .blocking(move |catalogue| catalogue.change(&library, revision, &edit))
        .await
}

#[tauri::command]
pub(super) async fn preview_library_conversion(
    store: tauri::State<'_, Store>,
    library: String,
    revision: usize,
    format: LibraryFormat,
) -> Result<persistence::ConversionPreview, String> {
    store
        .blocking(move |catalogue| catalogue.symbols()?.preview(&library, revision, format))
        .await
}

#[tauri::command]
pub(super) async fn export_symbol_library(
    store: tauri::State<'_, Store>,
    library: String,
    revision: usize,
    format: Option<LibraryFormat>,
    accept_loss: Option<bool>,
) -> Result<Option<String>, String> {
    let selected = library.clone();
    let native = store
        .blocking(move |s| s.symbols()?.format(&selected, revision))
        .await?;
    let format = format.unwrap_or(native);
    let description = match format {
        LibraryFormat::SchLib => "Altium schematic library",
        LibraryFormat::IntLib => "Altium integrated library",
        LibraryFormat::Ddb => "TINA device library",
        LibraryFormat::Tld => "TINA model catalogue",
        LibraryFormat::KiCad => "KiCad symbol library",
    };
    let Some(file) = rfd::AsyncFileDialog::new()
        .set_title(format!("Export a new {description}"))
        .set_file_name(files::export_name(&library, format.extension()))
        .add_filter(description, &[format.extension()])
        .save_file()
        .await
    else {
        return Ok(None);
    };
    let destination = files::export_destination(file.path(), format.extension())?;
    store
        .blocking(move |catalogue| {
            let db = catalogue.symbols()?;
            if native == format {
                db.export(&library, revision, &destination)?;
            } else {
                db.export_as(
                    &library,
                    revision,
                    &destination,
                    Some((format, accept_loss.unwrap_or(false))),
                )?;
            }
            Ok(Some(destination.display().to_string()))
        })
        .await
}

#[tauri::command]
pub async fn remove_symbol_library(
    store: tauri::State<'_, Store>,
    library: String,
    revision: usize,
) -> Result<(), String> {
    store
        .blocking(move |catalogue| catalogue.remove(&library, revision))
        .await
}

#[tauri::command]
pub async fn library_part_offset(
    store: tauri::State<'_, Store>,
    id: usize,
) -> Result<usize, String> {
    store.blocking(move |catalogue| catalogue.offset(id)).await
}

#[tauri::command]
pub async fn compare_library_footprint(
    store: tauri::State<'_, Store>,
    symbol: usize,
    footprint: usize,
) -> Result<FootprintComparison, String> {
    store
        .blocking(move |catalogue| catalogue.compare(symbol, footprint))
        .await
}

#[tauri::command]
pub async fn preview_footprint_model(
    store: tauri::State<'_, Store>,
    footprint: usize,
    model: usize,
) -> Result<tiara_parts::mesh::Mesh, String> {
    let (source, placement) = {
        let db = store.get()?;
        (
            db.model_path(footprint, model)?,
            db.model(footprint, model)?.clone(),
        )
    };
    tauri::async_runtime::spawn_blocking(move || models::preview(&source, &placement))
        .await
        .map_err(|_| "Model preview stopped unexpectedly.".to_owned())?
}

#[tauri::command]
pub async fn inspect_footprint_model(
    store: tauri::State<'_, Store>,
    footprint: usize,
    model: usize,
) -> Result<models::Inspection, String> {
    let source = store.get()?.model_path(footprint, model)?;
    tauri::async_runtime::spawn_blocking(move || models::inspect(&source))
        .await
        .map_err(|_| "Model inspection stopped unexpectedly.".to_owned())?
}

#[tauri::command]
pub async fn library_part(store: tauri::State<'_, Store>, id: usize) -> Result<Detail, String> {
    store.blocking(move |catalogue| catalogue.detail(id)).await
}

#[tauri::command]
pub async fn add_part_library(
    store: tauri::State<'_, Store>,
    folder: bool,
    source: Option<usize>,
    variable: Option<String>,
) -> Result<Option<usize>, String> {
    let (path, alias) = if let Some(id) = source {
        let request = store.get()?.source(id)?;
        match request {
            Load::File(path, name, kind) => (path, Some((name, kind))),
            Load::Database(name, profile) => return database::load(&store, name, profile).await,
        }
    } else {
        let dialog = rfd::AsyncFileDialog::new();
        let file = if folder || variable.is_some() {
            dialog
                .set_title("Select a KiCad symbol library, footprint library or asset folder")
                .pick_folder()
                .await
        } else {
            dialog
                .set_title("Open a parts library, footprint or library table")
                .add_filter(
                    "KiCad, TINA and Altium files",
                    &[
                        "kicad_sym",
                        "kicad_mod",
                        "kicad_pcb",
                        "kicad_dbl",
                        "kicad_httplib",
                        "lib",
                        "dcm",
                        "mod",
                        "fpl",
                        "ddb",
                        "tld",
                        "schlib",
                        "intlib",
                    ],
                )
                .add_filter("Altium symbol libraries", &["schlib", "intlib"])
                .add_filter("TINA device libraries", &["ddb", "tld"])
                .add_filter("TINA footprint libraries", &["fpl"])
                .add_filter("Legacy KiCad libraries", &["lib", "dcm", "mod"])
                .add_filter("KiCad board footprints", &["kicad_pcb"])
                .add_filter(
                    "KiCad files",
                    &[
                        "kicad_sym",
                        "kicad_mod",
                        "kicad_pcb",
                        "kicad_dbl",
                        "kicad_httplib",
                        "lib",
                        "dcm",
                        "mod",
                    ],
                )
                .add_filter("All files (including library tables)", &["*"])
                .pick_file()
                .await
        };
        let Some(file) = file else {
            return Ok(None);
        };
        let path = file.path().canonicalize().map_err(|e| e.to_string())?;
        if let Some(key) = variable {
            if key.is_empty()
                || key == "KIPRJMOD"
                || !key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
            {
                return Err("Invalid library variable.".into());
            }
            store.get()?.variables.insert(key, path);
            return Ok(None);
        }
        (path, None)
    };
    store
        .blocking(move |catalogue| {
            catalogue
                .import(
                    &path,
                    alias.as_ref().map(|(name, kind)| (name.as_str(), *kind)),
                )
                .map(Some)
        })
        .await
}

#[cfg(test)]
pub(super) mod tests;

#[cfg(test)]
fn placement(
    item: &Item,
    unit: u16,
    style: u16,
) -> Result<tiara_circuit::device_catalogue::Entry, String> {
    configured_placement(item, unit, style, &[])
}

fn placement_bonds(bonds: &[Vec<String>], pins: &[String]) -> Vec<Vec<String>> {
    // For a shared supply, only the selected unit's local taps exist
    // on this placement. Keep the common endpoint first for ERC.
    bonds
        .iter()
        .map(|group| {
            group
                .iter()
                .filter(|pad| pins.contains(pad))
                .cloned()
                .collect::<Vec<_>>()
        })
        .filter(|group| group.len() >= 2)
        .collect()
}

fn apply_pin_functions(
    terminals: &mut [tiara_parts::Terminal],
    functions: &[(String, u16)],
) -> Result<(), String> {
    let mut assigned = BTreeSet::new();
    for (number, choice) in functions {
        if !assigned.insert(number) {
            return Err("Duplicate pin function assignment.".into());
        }
        tiara_parts::select_function(terminals, number, *choice)?;
    }
    Ok(())
}

fn placeable_symbol(item: &Item) -> Result<&Component, String> {
    let Asset::Symbol(component) = &item.asset else {
        return Err("Select a schematic symbol.".into());
    };
    if component.body_styles.is_empty() && !component.field("TINA.Unavailable").is_empty() {
        return Err(component.field("TINA.Unavailable").to_owned());
    }
    Ok(component)
}

pub(super) fn embedded_placement(
    library: &str,
    component: Component,
    unit: u16,
    style: u16,
) -> Result<tiara_circuit::device_catalogue::Entry, String> {
    let item = Item::symbol(Path::new(""), library, component);
    configured_placement(&item, unit, style, &[])
}

// A hidden unused pad has no projected contact. Never infer this from its name.
fn projects_pin(pin: &tiara_parts::Terminal) -> bool {
    !(pin.hidden
        && (pin.electrical == "no_connect"
            || (pin.electrical == "free" && pin.functions.is_empty())))
}

fn configured_placement(
    item: &Item,
    unit: u16,
    style: u16,
    functions: &[(String, u16)],
) -> Result<tiara_circuit::device_catalogue::Entry, String> {
    use tiara_circuit::device_catalogue::{Entry, Kind as DeviceKind, Symbol};
    use tiara_parts::drawing::{Drawing, placement_grid_nm};
    let component = placeable_symbol(item)?;
    let selected = |u, s| (u == 0 || u == unit) && (s == 0 || s == style);
    let members = component
        .pins
        .iter()
        .map(|p| (p.unit, p.style))
        .chain(component.artwork.graphics.iter().map(|g| (g.unit, g.style)));
    let style_name = component
        .body_styles
        .get(usize::from(style).wrapping_sub(1))
        .ok_or("Unknown symbol body style.")?
        .clone();
    if unit == 0
        || (!members.clone().any(|(u, s)| selected(u, s) && u == unit)
            && (unit != 1 || members.clone().any(|(u, _)| u != 0)))
    {
        return Err("Select an available symbol unit and body style.".into());
    }
    let (mut terminals, supplies): (Vec<_>, Vec<_>) = component
        .pins
        .iter()
        .filter(|pin| selected(pin.unit, pin.style))
        .filter(|pin| projects_pin(pin))
        .cloned()
        .partition(|p| component.power.is_some() || !(p.hidden && p.electrical == "power_in"));
    if component.power.is_some()
        && let [pin] = terminals.as_mut_slice()
    {
        // Older libraries hid the sole physical pin on a power symbol.
        pin.hidden = false;
    }
    // A module may put its passive mounting contacts on a separate unit.
    // Inspect unfiltered pins across all styles so a missing lead, a shared
    // pin or an empty electrical style cannot masquerade as board hardware.
    let grid_nm =
        if component.pins.iter().all(|pin| {
            pin.unit != 0 && pin.unit != unit && !pin.hidden && pin.electrical == "passive"
        }) && component.bonds.is_empty()
            && component.package_bonds.is_empty()
        {
            tiara_circuit::library_symbol::MECHANICAL_GRID_NM
        } else {
            placement_grid_nm(&terminals)?
        };
    apply_pin_functions(&mut terminals, functions)?;
    let all = terminals.iter().chain(&supplies);
    let pins: Vec<_> = all.clone().map(|p| p.number.clone()).collect();
    let pin_names = all.map(|p| p.name.clone()).collect();
    let mut artwork = component.artwork.clone();
    artwork.graphics.retain(|g| selected(g.unit, g.style));
    let fields = reference::placement_fields(component, &style_name);
    let body = Drawing {
        style,
        style_name,
        grid_nm,
        bonds: placement_bonds(&component.bonds, &pins),
        package: (component
            .package_bonds
            .iter()
            .flatten()
            .any(|(owner, _)| *owner == unit)
            || placement_footprint::disjoint_units(component).contains(&unit))
        .then(|| tiara_parts::drawing::Package {
            instance: 0,
            bonds: component.package_bonds.clone(),
        }),
        pins: terminals,
        supplies,
        power: component.power,
        artwork,
    };
    if pins.iter().any(|number| number.trim().is_empty()) {
        return Err("Each physical pin needs a number.".into());
    }
    let valid = body.valid_connections() && body.valid_package(unit);
    let symbol = Symbol::Library {
        unit,
        subcircuit: None,
        drawing: Some(Box::new(body)),
        numbers: pins.clone(),
        pin_names,
        fields,
        exclude_from_sim: component.exclude_from_sim,
        include_in_bom: component.include_in_bom,
        on_board: component.on_board,
    };
    if !valid && !tiara_circuit::library_symbol::is_mechanical(&symbol) {
        return Err(
            "Invalid power symbol, hidden supply, duplicate pin or internal pad connection.".into(),
        );
    }
    Ok(Entry {
        name: component.name.clone(),
        kind: DeviceKind::Model,
        symbol,
        pins,
        category: item.library.clone(),
        maker: component.field("Manufacturer").to_owned(),
        source: PathBuf::from(format!("{}.kicad_sym", item.library)),
    })
}

#[derive(serde::Deserialize)]
pub struct PackageTarget {
    instance: u32,
    owner: String,
}

fn select_package(
    entry: &mut tiara_circuit::device_catalogue::Entry,
    instance: u32,
) -> Result<(), String> {
    if let tiara_circuit::device_catalogue::Symbol::Library {
        drawing: Some(body),
        ..
    } = &mut entry.symbol
        && let Some(package) = &mut body.package
        && instance != 0
    {
        package.instance = instance;
        return Ok(());
    }
    Err("This unit has no matching package connections.".into())
}

#[tauri::command]
#[expect(
    clippy::too_many_arguments,
    reason = "Keep the existing placement IPC fields compatible when package is omitted"
)]
pub async fn place_library_part(
    state: super::EditorState<'_>,
    store: tauri::State<'_, Store>,
    id: usize,
    unit: u16,
    style: Option<u16>,
    functions: Option<Vec<(String, u16)>>,
    package: Option<PackageTarget>,
    footprint: Option<PlacementFootprint>,
    model: Option<Selection>,
    at: tiara_circuit::schematic_document::Point,
) -> Result<super::Snapshot, String> {
    let owner = super::with_editor(&state, |editor| Ok(editor.interactive_owner()))?;
    let explicit_footprint = footprint.is_some();
    let mut entry = store
        .blocking(move |catalogue| {
            catalogue.placement(
                id,
                unit,
                style.unwrap_or(1),
                functions.as_deref().unwrap_or_default(),
                footprint.as_ref(),
            )
        })
        .await?;
    if let Some(choice) = model {
        match choice {
            Selection::Device(model) => model.bind(&mut entry.symbol)?,
            Selection::Subcircuit(model) => model.bind(&mut entry.symbol)?,
        }
    }
    super::with_snapshot(&state, |editor| {
        if owner != editor.interactive_owner() {
            return Err("The active circuit changed while loading this symbol.".into());
        }
        if let Some(target) = package {
            if target.owner != editor.interactive_owner() {
                return Err("The selected package belongs to another sheet.".into());
            }
            select_package(&mut entry, target.instance)?;
            editor.inherit_footprint(&mut entry, target.instance, explicit_footprint)?;
        }
        editor.place_model(&entry, at)
    })
}

async fn pick_spice_file(title: &str) -> Result<Option<Vec<u8>>, String> {
    let Some(file) = rfd::AsyncFileDialog::new()
        .set_title(title)
        .add_filter(
            "SPICE model library",
            &["lib", "mod", "cir", "sub", "sp", "spi"],
        )
        .pick_file()
        .await
    else {
        return Ok(None);
    };
    tauri::async_runtime::spawn_blocking(move || {
        super::library_files::read(file.path(), tiara_format_spice_library::MAX_BYTES).map(Some)
    })
    .await
    .map_err(|why| why.to_string())?
}

#[tauri::command]
pub async fn select_part_model(
    store: tauri::State<'_, Store>,
    id: usize,
    unit: u16,
    style: u16,
    name: String,
) -> Result<Option<Selection>, String> {
    let entry = store
        .blocking(move |catalogue| configured_placement(&catalogue.item(id)?, unit, style, &[]))
        .await?;
    let Some(bytes) = pick_spice_file("Bind a local SPICE model").await? else {
        return Ok(None);
    };
    tauri::async_runtime::spawn_blocking(move || {
        if let tiara_circuit::device_catalogue::Symbol::Library { fields, .. } = &entry.symbol
            && fields.iter().any(|(key, value)| {
                (key == "Sim.Device" && value.trim() == "SUBCKT")
                    || (key == "Spice_Primitive" && value.trim().eq_ignore_ascii_case("X"))
            })
        {
            LocalSubcircuit::select(&entry.symbol, &bytes, &name)
                .map(Selection::Subcircuit)
                .map(Some)
        } else {
            LocalModel::select(&entry.symbol, &bytes, &name)
                .map(Selection::Device)
                .map(Some)
        }
    })
    .await
    .map_err(|why| why.to_string())?
}

#[tauri::command]
pub async fn check_part_subcircuit(
    store: tauri::State<'_, Store>,
    id: usize,
) -> Result<Option<simulation::Mapping>, String> {
    let Asset::Symbol(component) = store
        .blocking(move |catalogue| catalogue.item(id))
        .await?
        .asset
    else {
        return Err("Select a schematic symbol.".into());
    };
    let Some(bytes) =
        pick_spice_file("Check the symbol against a SPICE subcircuit library").await?
    else {
        return Ok(None);
    };
    tauri::async_runtime::spawn_blocking(move || simulation::check(&component, &bytes).map(Some))
        .await
        .map_err(|why| why.to_string())?
}

#[cfg(test)]
#[test]
fn library_wire_variants() -> Result<(), serde_json::Error> {
    use serde_json::{from_value, json, to_value};
    for format in ["kicad_sym", "schlib", "intlib", "ddb", "tld"] {
        let parsed = from_value::<LibraryFormat>(json!(format))?;
        assert_eq!(to_value(parsed)?, format);
        assert_eq!(parsed.extension(), format);
    }
    for edit in [
        json!({"action":"add","text":"x"}),
        json!({"action":"replace","text":"x","id":0}),
        json!({"action":"delete","id":1}),
        json!({"action":"rename","name":"y"}),
    ] {
        from_value::<Edit>(edit)?;
    }
    for invalid in [
        json!({"action":"replace","text":"x"}),
        json!({"action":"delete","id":1,"text":"x"}),
        json!({"action":"rename"}),
    ] {
        assert!(from_value::<Edit>(invalid).is_err());
    }
    Ok(())
}
