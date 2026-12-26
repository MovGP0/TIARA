use super::{Asset, Item, Kind, UnavailableFootprint};
use crate::desktop::library_files::{read, relative_path};
use std::path::{Path, PathBuf};
use tiara_format_kicad_footprint::Footprints;
use tiara_format_kicad_library_table::{FootprintTable, SymbolTable};
use tiara_format_kicad_symbol::Symbols;
use tiara_format_ports::{Import, ImportMapper};

pub(super) fn resolve(
    root: &Path,
    reference: &str,
    variables: &std::collections::BTreeMap<String, PathBuf>,
) -> Result<PathBuf, String> {
    let reference = reference.replace('\\', "/");
    let (base, file) = if let Some(token) = reference.strip_prefix("${") {
        let (key, file) = token
            .split_once("}/")
            .ok_or("Malformed library variable.")?;
        let base = if key == "KIPRJMOD" {
            root
        } else {
            variables
                .get(key)
                .ok_or_else(|| format!("Choose a folder for {key}."))?
        };
        (base, file)
    } else {
        (root, reference.as_str())
    };
    let file = file.strip_prefix("./").unwrap_or(file);
    relative_path(base, file)
}
pub(super) fn name(path: &Path) -> Result<String, String> {
    path.file_stem()
        .and_then(|n| n.to_str())
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .ok_or_else(|| "Missing library name.".to_owned())
}
fn extension(path: &Path) -> String {
    path.extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase()
}
fn package(path: &Path, alias: &str, budget: &mut usize) -> Result<Item, String> {
    let bytes = read(path, (*budget).min(16 * 1024 * 1024))?;
    *budget -= bytes.len();
    let package = Footprints
        .import(&bytes)
        .map_err(|why| format!("{}: {why}", path.display()))?;
    Item::new(path, alias, Asset::Footprint(package))
}
fn directory(path: &Path, alias: &str, expected: Option<Kind>) -> Result<Vec<Item>, String> {
    let mut files = Vec::new();
    let mut kind = expected;
    for entry in path.read_dir().map_err(|why| why.to_string())? {
        let file = entry.map_err(|why| why.to_string())?;
        let format = match extension(&file.path()).as_str() {
            "kicad_sym" => Kind::Symbol,
            "kicad_mod" => Kind::Footprint,
            _ => continue,
        };
        if file.file_type().map_err(|why| why.to_string())?.is_dir() {
            continue;
        }
        if expected.is_some_and(|k| k != format) {
            continue;
        }
        if kind.is_some_and(|k| k != format) {
            return Err(
                "Select a single symbol or footprint library. This folder contains both formats."
                    .into(),
            );
        }
        kind = Some(format);
        if files.len() >= 10_000 {
            return Err("Select a folder with at most 10,000 library files.".into());
        }
        files.push(relative_path(path, &file.file_name().to_string_lossy())?);
    }
    files.sort();
    if kind == Some(Kind::Symbol) {
        let mut budget = 64 * 1024 * 1024;
        let bytes = files
            .iter()
            .map(|p| {
                let bytes = read(p, budget)?;
                budget -= bytes.len();
                Ok(bytes)
            })
            .collect::<Result<Vec<_>, String>>()?;
        let member = files.first().ok_or("Missing symbol library files.")?;
        return Symbols::import_folder(&bytes)
            .map_err(|why| why.to_string())?
            .into_iter()
            .map(|symbol| Item::new(member, alias, Asset::Symbol(symbol)))
            .collect();
    }
    let mut budget = 128 * 1024 * 1024;
    files
        .iter()
        .map(|file| package(file, alias, &mut budget))
        .collect()
}

fn footprints(path: &Path) -> Result<Vec<Item>, String> {
    use std::fmt::Write as _;
    use tiara_format_fpl::{Fpl, Mapper};
    let filename = path
        .file_name()
        .and_then(|v| v.to_str())
        .ok_or("Missing FPL filename.")?;
    let bytes = read(path, 16 * 1024 * 1024)?;
    let records = Fpl
        .import(&bytes)
        .and_then(|library| library.footprints())
        .map_err(|why| format!("{filename}: {why}"))?;
    if records.len() > 50_000 {
        return Err("Library limit of 50,000 entries exceeded.".into());
    }
    records
        .into_iter()
        .map(|record| {
            let asset = match Mapper.to_model(&record) {
                Ok(model) if !model.pads.is_empty() => Asset::Footprint(model),
                result => Asset::UnavailableFootprint(UnavailableFootprint {
                    name: record.entry.name.clone(),
                    description: record.description,
                    tags: record.entry.categories,
                    pad_count: record.pads.len(),
                    reason: result
                        .err()
                        .map_or_else(|| "No pad records in this entry.".into(), |e| e.to_string()),
                }),
            };
            let mut item = Item::new(path, filename, asset)?;
            item.record = Some(record.index);
            item.name = record.entry.name;
            let _ = write!(item.search, " #{}", record.index);
            Ok(item)
        })
        .collect()
}

pub(super) fn load(path: &Path, source: Option<(&str, Kind)>) -> Result<Vec<Item>, String> {
    let stem = name(path)?;
    let alias = source.map_or(stem.as_str(), |(nickname, _)| nickname);
    let ext = extension(path);
    let expected = source.map(|(_, kind)| kind);
    if path.is_dir() {
        let nickname = if source.is_none() && !matches!(ext.as_str(), "pretty" | "kicad_symdir") {
            path.file_name().and_then(|s| s.to_str()).unwrap_or(alias)
        } else {
            alias
        };
        return directory(path, nickname, expected);
    }
    if ext == "kicad_httplib" && expected != Some(Kind::Footprint) {
        use tiara_format_kicad_httplib::{HttpLibrary, MAX_BYTES};
        let profile = HttpLibrary
            .import(&read(path, MAX_BYTES)?)
            .map_err(|why| why.to_string())?;
        let library = super::http::Library {
            path: path.to_owned(),
            profile,
            session: std::sync::Mutex::default(),
        };
        return Ok(vec![Item::new(
            path,
            alias,
            Asset::Http(std::sync::Arc::new(library)),
        )?]);
    }
    if ext == "kicad_dbl" && expected != Some(Kind::Footprint) {
        use tiara_format_kicad_dbl::{Database, MAX_BYTES};
        let profile = Database
            .import(&read(path, MAX_BYTES)?)
            .map_err(|why| why.to_string())?;
        let db = super::database::Database {
            path: path.to_owned(),
            profile,
        };
        return Ok(vec![Item::new(
            path,
            alias,
            Asset::Database(std::sync::Arc::new(db)),
        )?]);
    }
    if ext == "fpl" {
        if source.is_some() {
            return Err("Open FPL files directly from the Parts library.".into());
        }
        return footprints(path);
    }
    if ext == "kicad_sym" && expected != Some(Kind::Footprint) {
        let data = read(path, 64 * 1024 * 1024)?;
        return Symbols
            .import(&data)
            .map_err(|why| why.to_string())?
            .into_iter()
            .map(|symbol| Item::new(path, alias, Asset::Symbol(symbol)))
            .collect();
    }
    if ext == "kicad_mod" && source.is_none() {
        let folder = name(path.parent().ok_or("Missing parent folder.")?)?;
        let mut budget = 16 * 1024 * 1024;
        return Ok(vec![package(path, &folder, &mut budget)?]);
    }
    if source.is_some() || !ext.is_empty() {
        return Err(
            "Expected an FPL file, KiCad library, footprint, .pretty folder or library table."
                .into(),
        );
    }
    let data = read(path, tiara_format_kicad_library_table::MAX_BYTES)?;
    let (entries, kind) = match stem.as_str() {
        "sym-lib-table" => (SymbolTable.import(&data), Kind::Symbol),
        "fp-lib-table" => (FootprintTable.import(&data), Kind::Footprint),
        _ => return Err("Choose sym-lib-table or fp-lib-table.".into()),
    };
    entries
        .map_err(|e| e.to_string())?
        .into_iter()
        .map(|entry| Item::new(path, alias, Asset::Source(entry, kind)))
        .collect()
}
