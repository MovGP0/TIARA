//! In-memory parts catalogue. The webview addresses loaded records only by ID.
mod files;
mod simulation;
use serde::Serialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    sync::Mutex,
};
use tiara_parts::{Component, Footprint, LibrarySource};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
enum Kind {
    Symbol,
    Footprint,
    Source,
}

#[derive(Clone, Serialize)]
#[serde(tag = "kind", content = "data", rename_all = "camelCase")]
enum Asset {
    Symbol(Component),
    Footprint(Footprint),
    Source(LibrarySource, Kind),
}

struct Item {
    root: PathBuf,
    library: String,
    name: String,
    kind: Kind,
    search: String,
    asset: Asset,
}
impl Item {
    fn new(path: &Path, alias: &str, asset: Asset) -> Result<Self, String> {
        let (kind, name, extra) = match &asset {
            Asset::Symbol(c) => (
                Kind::Symbol,
                c.name.clone(),
                c.fields
                    .iter()
                    .map(|f| f.value.as_str())
                    .collect::<Vec<_>>()
                    .join("\n"),
            ),
            Asset::Footprint(f) => (
                Kind::Footprint,
                f.name.clone(),
                format!("{} {}", f.description, f.tags),
            ),
            Asset::Source(s, _) => (
                Kind::Source,
                s.nickname.clone(),
                format!("{} {}", s.description, s.uri),
            ),
        };
        let search = format!("{alias}\n{name}\n{extra}").to_lowercase();
        Ok(Self {
            root: path.parent().ok_or("Missing library folder.")?.to_owned(),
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
    keys: BTreeMap<(Kind, String, String), usize>,
    variables: BTreeMap<String, PathBuf>,
}
#[derive(Default)]
pub struct Store(Mutex<Catalogue>);
#[derive(Serialize)]
pub struct Row {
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
    asset: Asset,
    footprint_id: Option<usize>,
    links: Vec<Link>,
}
#[derive(Serialize)]
struct Link {
    path: String,
    status: String,
}

impl Catalogue {
    fn add(&mut self, items: Vec<Item>) -> Result<usize, String> {
        if items.is_empty() {
            return Err("No library entries found.".into());
        }
        if self.items.len() + items.len() > 50_000 {
            return Err("Library limit of 50,000 entries exceeded.".into());
        }
        let mut keys = BTreeSet::new();
        for item in &items {
            let key = (item.kind, item.library.clone(), item.name.clone());
            if self.keys.contains_key(&key) || !keys.insert(key) {
                return Err(format!(
                    "Already loaded or duplicate entry {}:{}",
                    item.library, item.name
                ));
            }
        }
        let first = self.items.len();
        for item in items {
            self.keys.insert(
                (item.kind, item.library.clone(), item.name.clone()),
                self.items.len(),
            );
            self.items.push(item);
        }
        Ok(first)
    }

    fn find(&self, query: &str, offset: usize) -> Page {
        let text = query.to_lowercase();
        let terms = text.split_whitespace().collect::<Vec<_>>();
        let mut rows = Vec::new();
        let mut total = 0;
        for (id, item) in self.items.iter().enumerate() {
            if terms.iter().all(|word| item.search.contains(word)) {
                if total >= offset && rows.len() < 100 {
                    rows.push(Row {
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
        match &item.asset {
            Asset::Symbol(c) => {
                if let Some((library, name)) = c.field("Footprint").split_once(':') {
                    footprint_id = self
                        .keys
                        .get(&(Kind::Footprint, library.into(), name.into()))
                        .copied();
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
            Asset::Source(s, _) => check(&s.uri),
        }
        Ok(Detail {
            asset: item.asset.clone(),
            footprint_id,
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
) -> Result<Page, String> {
    Ok(store.get()?.find(&query, offset))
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
        let db = store.get()?;
        let item = db.item(id)?;
        let Asset::Source(s, kind) = &item.asset else {
            return Err("Expected a library table entry.".into());
        };
        if !s.enabled || !s.plugin.eq_ignore_ascii_case("KiCad") {
            return Err("Select an enabled KiCad source.".into());
        }
        (
            files::resolve(&item.root, &s.uri, &db.variables)?,
            Some((s.nickname.clone(), *kind)),
        )
    } else {
        let dialog = rfd::AsyncFileDialog::new();
        let file = if folder || variable.is_some() {
            dialog
                .set_title("Select a KiCad symbol library, footprint library or asset folder")
                .pick_folder()
                .await
        } else {
            dialog
                .set_title("Open a KiCad symbol, footprint or library table")
                .add_filter("KiCad files", &["kicad_sym", "kicad_mod"])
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

fn placement(item: &Item, unit: u16) -> Result<tiara_circuit::device_catalogue::Entry, String> {
    use tiara_circuit::device_catalogue::{Entry, Kind as DeviceKind, Symbol};
    let Asset::Symbol(component) = &item.asset else {
        return Err("Select a schematic symbol.".into());
    };
    let standard = component.pins.iter().filter(|pin| pin.style <= 1);
    let mut units = standard
        .clone()
        .filter(|p| p.unit != 0)
        .map(|p| p.unit)
        .collect::<BTreeSet<_>>();
    if units.is_empty() {
        units.insert(1);
    }
    if !units.contains(&unit) {
        return Err("Select a standard symbol unit.".into());
    }
    let mut pins = Vec::new();
    let mut pin_names = Vec::new();
    let mut seen = BTreeSet::new();
    for pin in standard.filter(|p| p.unit == 0 || p.unit == unit) {
        if pin.hidden || pin.number.trim().is_empty() || !seen.insert(pin.number.as_str()) {
            return Err(
                "Hidden, unnamed or stacked terminals require a custom symbol layout.".into(),
            );
        }
        pins.push(pin.number.clone());
        pin_names.push(pin.name.clone());
    }
    if pins.is_empty() || pins.len() > 512 {
        return Err("Choose a symbol with 1 to 512 terminals.".into());
    }
    Ok(Entry {
        name: component.name.clone(),
        kind: DeviceKind::Model,
        symbol: Symbol::Library {
            unit,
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

#[tauri::command]
pub fn place_library_part(
    state: super::EditorState<'_>,
    store: tauri::State<'_, Store>,
    id: usize,
    unit: u16,
    at: tiara_circuit::schematic_document::Point,
) -> Result<super::Snapshot, String> {
    let entry = placement(store.get()?.item(id)?, unit)?;
    super::with_snapshot(&state, |editor| editor.place_model(&entry, at))
}

#[tauri::command]
pub async fn check_part_subcircuit(
    store: tauri::State<'_, Store>,
    id: usize,
) -> Result<Option<simulation::Mapping>, String> {
    let Some(file) = rfd::AsyncFileDialog::new()
        .set_title("Check the symbol against a SPICE subcircuit library")
        .add_filter(
            "SPICE model library",
            &["lib", "mod", "cir", "sub", "sp", "spi"],
        )
        .pick_file()
        .await
    else {
        return Ok(None);
    };
    let Asset::Symbol(component) = store.get()?.item(id)?.asset.clone() else {
        return Err("Select a schematic symbol.".into());
    };
    tauri::async_runtime::spawn_blocking(move || {
        let bytes = super::library_files::read(file.path(), tiara_format_spice_library::MAX_BYTES)?;
        simulation::check(&component, &bytes).map(Some)
    })
    .await
    .map_err(|why| why.to_string())?
}
