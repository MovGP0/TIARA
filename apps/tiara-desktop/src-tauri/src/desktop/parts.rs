//! In-memory parts catalogue. The webview addresses loaded records only by ID.
mod database;
mod files;
pub(super) mod http;
mod models;
mod simulation;
use serde::Serialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    sync::Mutex,
};
use tiara_circuit::spice_netlist::{LocalModel, LocalSubcircuit};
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
    Fpl(PathBuf, usize),
}

struct Item {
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
    keys: BTreeMap<Key, usize>,
    // An embedded name can differ from the filename. None marks a collision.
    footprint_aliases: BTreeMap<(String, String), Option<usize>>,
    variables: BTreeMap<String, PathBuf>,
}
#[derive(Default)]
pub struct Store(Mutex<Catalogue>);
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
        if !s.enabled || !(is_database || is_http || s.plugin.eq_ignore_ascii_case("KiCad")) {
            return Err("Select an enabled KiCad source.".into());
        }
        let path = files::resolve(&item.root, &s.uri, &self.variables)?;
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
        let first = self.items.len();
        for item in items {
            // FPL names are aliases only. Each record keeps its own identity,
            // even if another entry of the same name failed physical mapping.
            let alias = match &item.asset {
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
        let text = query.to_lowercase();
        let terms = text.split_whitespace().collect::<Vec<_>>();
        let mut rows = Vec::new();
        let mut total = 0;
        for (id, item) in self.items.iter().enumerate() {
            let unavailable = matches!(item.asset, Asset::UnavailableFootprint(_));
            if footprints_only && (item.kind != Kind::Footprint || unavailable) {
                continue;
            }
            if terms.iter().all(|word| item.search.contains(word)) {
                if total >= offset && rows.len() < 100 {
                    rows.push(Row {
                        record: item.record,
                        unavailable,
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
        let Asset::Symbol(component) = &self.item(symbol)?.asset else {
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
        let item = self.item(id)?;
        let mut links = Vec::new();
        let mut check = |path: &str| {
            if !path.is_empty() {
                let status = match files::resolve(&item.root, path, &self.variables) {
                    Ok(p) if p.is_file() || p.is_dir() => "Available".to_owned(),
                    Ok(_) => "Unavailable".to_owned(),
                    Err(why) => why,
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
                    check(&sim.library);
                }
                let data = c.field("Datasheet");
                if data != "~" && !data.contains("://") {
                    check(data);
                }
            }
            Asset::Footprint(f) => {
                for model in &f.models {
                    check(&model.path);
                }
            }
            Asset::UnavailableFootprint(_) | Asset::Database(_) | Asset::Http(_) => {}
            Asset::Source(s, _) => check(&s.uri),
        }
        let footprint_check = match footprint_id.map(|fp| self.compare(id, fp)).transpose() {
            Ok(check) => check,
            Err(why) => {
                footprint_issue = Some(why);
                None
            }
        };
        Ok(Detail {
            library: item.library.clone(),
            record: item.record,
            asset: item.asset.clone(),
            footprint_id,
            footprint_issue,
            footprint_check,
            links,
        })
    }
}

impl Store {
    fn get(&self) -> Result<std::sync::MutexGuard<'_, Catalogue>, String> {
        self.0
            .lock()
            .map_err(|_| "Parts library is unavailable.".to_owned())
    }
}

#[tauri::command]
pub fn find_library_parts(
    store: tauri::State<'_, Store>,
    query: String,
    offset: usize,
    footprints_only: Option<bool>,
) -> Result<Page, String> {
    Ok(store
        .get()?
        .find(&query, offset, footprints_only.unwrap_or_default()))
}

#[tauri::command]
pub fn compare_library_footprint(
    store: tauri::State<'_, Store>,
    symbol: usize,
    footprint: usize,
) -> Result<FootprintComparison, String> {
    store.get()?.compare(symbol, footprint)
}

#[tauri::command]
pub async fn preview_footprint_model(
    store: tauri::State<'_, Store>,
    footprint: usize,
    model: usize,
) -> Result<tiara_parts::mesh::Mesh, String> {
    let (path, placement) = {
        let db = store.get()?;
        (
            db.model_path(footprint, model)?,
            db.model(footprint, model)?.clone(),
        )
    };
    tauri::async_runtime::spawn_blocking(move || models::preview(&path, &placement))
        .await
        .map_err(|_| "Model preview stopped unexpectedly.".to_owned())?
}

#[tauri::command]
pub async fn inspect_footprint_model(
    store: tauri::State<'_, Store>,
    footprint: usize,
    model: usize,
) -> Result<models::Inspection, String> {
    let path = store.get()?.model_path(footprint, model)?;
    tauri::async_runtime::spawn_blocking(move || models::inspect(&path))
        .await
        .map_err(|_| "Model inspection stopped unexpectedly.".to_owned())?
}

#[tauri::command]
pub fn library_part(store: tauri::State<'_, Store>, id: usize) -> Result<Detail, String> {
    store.get()?.detail(id)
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
                    "KiCad and TINA files",
                    &[
                        "kicad_sym",
                        "kicad_mod",
                        "kicad_dbl",
                        "kicad_httplib",
                        "fpl",
                    ],
                )
                .add_filter("TINA footprint libraries", &["fpl"])
                .add_filter(
                    "KiCad files",
                    &["kicad_sym", "kicad_mod", "kicad_dbl", "kicad_httplib"],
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
    let items = tauri::async_runtime::spawn_blocking(move || {
        files::load(
            &path,
            alias.as_ref().map(|(name, kind)| (name.as_str(), *kind)),
        )
    })
    .await
    .map_err(|e| e.to_string())??;
    store.get()?.add(items).map(Some)
}

#[cfg(test)]
mod tests;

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

fn configured_placement(
    item: &Item,
    unit: u16,
    style: u16,
    functions: &[(String, u16)],
) -> Result<tiara_circuit::device_catalogue::Entry, String> {
    use tiara_circuit::device_catalogue::{Entry, Kind as DeviceKind, Symbol};
    use tiara_parts::drawing::{Drawing, placement_grid_nm};
    let Asset::Symbol(component) = &item.asset else {
        return Err("Select a schematic symbol.".into());
    };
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
        // Hidden free pads have no schematic endpoint but remain available
        // for copper in the package map. A name like NC alone is insufficient.
        .filter(|pin| {
            !(pin.hidden
                && (pin.electrical == "no_connect"
                    || (pin.electrical == "free" && pin.functions.is_empty())))
        })
        .cloned()
        .partition(|p| component.power.is_some() || !(p.hidden && p.electrical == "power_in"));
    if component.power.is_some()
        && let [pin] = terminals.as_mut_slice()
    {
        // Older libraries hid the sole physical pin on a power symbol.
        pin.hidden = false;
    }
    let grid_nm = placement_grid_nm(&terminals)?;
    apply_pin_functions(&mut terminals, functions)?;
    let all = terminals.iter().chain(&supplies);
    let pins: Vec<_> = all.clone().map(|p| p.number.clone()).collect();
    let pin_names = all.map(|p| p.name.clone()).collect();
    let mut artwork = component.artwork.clone();
    artwork.graphics.retain(|g| selected(g.unit, g.style));
    let body = Drawing {
        style,
        style_name,
        grid_nm,
        bonds: placement_bonds(&component.bonds, &pins),
        package: component
            .package_bonds
            .iter()
            .flatten()
            .any(|(owner, _)| *owner == unit)
            .then(|| tiara_parts::drawing::Package {
                instance: 0,
                bonds: component.package_bonds.clone(),
            }),
        pins: terminals,
        supplies,
        power: component.power,
        artwork,
    };
    let mut seen = BTreeSet::new();
    let common = body.has_common_pad();
    if pins
        .iter()
        .any(|number| number.trim().is_empty() || (!common && !seen.insert(number)))
    {
        return Err("Each physical pin needs a distinct number.".into());
    }
    if !body.valid_connections() || !body.valid_package(unit) {
        return Err("Invalid power symbol, hidden supply or internal pad connection.".into());
    }
    let drawing = Some(Box::new(body));
    Ok(Entry {
        name: component.name.clone(),
        kind: DeviceKind::Model,
        symbol: Symbol::Library {
            unit,
            subcircuit: None,
            drawing,
            numbers: pins.clone(),
            pin_names,
            fields: component
                .fields
                .iter()
                .map(|f| (f.name.clone(), f.value.clone()))
                .collect(),
            exclude_from_sim: component.exclude_from_sim,
            include_in_bom: component.include_in_bom,
            on_board: component.on_board,
        },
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
pub fn place_library_part(
    state: super::EditorState<'_>,
    store: tauri::State<'_, Store>,
    id: usize,
    unit: u16,
    style: Option<u16>,
    functions: Option<Vec<(String, u16)>>,
    package: Option<PackageTarget>,
    model: Option<Selection>,
    at: tiara_circuit::schematic_document::Point,
) -> Result<super::Snapshot, String> {
    let mut entry = configured_placement(
        store.get()?.item(id)?,
        unit,
        style.unwrap_or(1),
        functions.as_deref().unwrap_or_default(),
    )?;
    if let Some(choice) = model {
        match choice {
            Selection::Device(model) => model.bind(&mut entry.symbol)?,
            Selection::Subcircuit(model) => model.bind(&mut entry.symbol)?,
        }
    }
    super::with_snapshot(&state, |editor| {
        if let Some(target) = package {
            if target.owner != editor.interactive_owner() {
                return Err("The selected package belongs to another sheet.".into());
            }
            select_package(&mut entry, target.instance)?;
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
    let entry = configured_placement(store.get()?.item(id)?, unit, style, &[])?;
    let Some(bytes) = pick_spice_file("Bind a local SPICE model").await? else {
        return Ok(None);
    };
    tauri::async_runtime::spawn_blocking(move || {
        if let tiara_circuit::device_catalogue::Symbol::Library { fields, .. } = &entry.symbol
            && fields
                .iter()
                .any(|(key, value)| key == "Sim.Device" && value.trim() == "SUBCKT")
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
    let Asset::Symbol(component) = store.get()?.item(id)?.asset.clone() else {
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
