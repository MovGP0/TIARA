use super::{Asset, Item, Kind, UnavailableFootprint};
use crate::desktop::library_files::{read, relative_path};
use std::path::{Path, PathBuf};
use tiara_format_kicad_footprint::{FootprintMapper, codec::FootprintRecord};
use tiara_format_kicad_library_table::{FootprintTable, SymbolTable};
use tiara_format_kicad_symbol::Symbols;
use tiara_format_ports::{Import, ImportMapper};

mod legacy;
type Emit<'a> = dyn FnMut(tiara_parts::Component, &str, u32) -> Result<(), String> + 'a;

pub(super) fn visit_file(path: &Path, emit: &mut Emit<'_>) -> Result<(), String> {
    if extension(path) == "lib" {
        legacy::symbols(path, emit)
    } else {
        Symbols::visit_definitions(path, emit)
    }
}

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
// Imported nicknames can contain separators or device names. Offer a plain
// filename in the native save dialog and never derive a directory from them.
pub(super) fn export_name(library: &str, format: &str) -> String {
    let stem: String = library
        .strip_suffix(&format!(".{format}"))
        .unwrap_or(library)
        .chars()
        .take(56)
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect();
    format!("TIARA-{stem}.{format}")
}

pub(super) fn export_destination(path: &Path, format: &str) -> Result<PathBuf, String> {
    if path.file_name().is_none() {
        return Err("Choose a filename for the symbol library.".into());
    }
    match path.extension() {
        None => Ok(path.with_extension(format)),
        Some(ext) if ext.eq_ignore_ascii_case(format) => Ok(path.to_owned()),
        _ => Err(format!("Export to a new .{format} file.")),
    }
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
    let report = |why: std::io::Error| format!("{}: {why}", path.display());
    let tree = tiara_kicad_sexpr::parse(&bytes, "footprint").map_err(report)?;
    let record = FootprintRecord::read(&tree).map_err(report)?;
    let package = FootprintMapper.to_model(&record).map_err(report)?;
    let mut item = Item::new(path, alias, Asset::Footprint(package))?;
    item.resources = tiara_format_kicad_embedded::resources(&tree)
        .map_err(report)?
        .into();
    Ok(item)
}

pub(super) enum Input {
    Session(Vec<Item>),
    Local(SymbolInput),
    Native(String),
}

pub(super) enum SymbolInput {
    Single(String, PathBuf),
    Unpacked(String, Vec<PathBuf>),
    Collection(Vec<PathBuf>),
}

/// A normal `KiCad` or CERN collection contains independent symbol libraries.
/// Only an unpacked library or a named table source shares a namespace and
/// resolves forward inheritance across files.
pub(super) fn input(path: &Path, source: Option<(&str, Kind)>) -> Result<Input, String> {
    let stem = name(path)?;
    let alias = source.map_or(stem.as_str(), |(nickname, _)| nickname);
    let ext = extension(path);
    let expected = source.map(|(_, kind)| kind);
    if !path.is_dir() {
        if matches!(ext.as_str(), "ddb" | "tld" | "schlib" | "intlib") && source.is_none() {
            return Ok(Input::Native(ext));
        }
        if matches!(ext.as_str(), "kicad_sym" | "lib" | "dcm") && expected != Some(Kind::Footprint)
        {
            let library = if ext == "dcm" {
                legacy::paired_library(path)?
            } else {
                path.to_owned()
            };
            // Opening either half of a legacy pair must refresh the same library.
            let nickname = if source.is_none() && ext == "dcm" {
                name(&library)?
            } else {
                alias.into()
            };
            return Ok(Input::Local(SymbolInput::Single(nickname, library)));
        }
        return session_file(path, alias, expected).map(Input::Session);
    }
    let (kind, files) = members(path, expected)?;
    if kind == Some(Kind::Symbol) {
        return Ok(Input::Local(if source.is_some() || ext == "kicad_symdir" {
            SymbolInput::Unpacked(alias.into(), files)
        } else {
            SymbolInput::Collection(files)
        }));
    }
    let nickname = if source.is_none() && !matches!(ext.as_str(), "pretty" | "kicad_symdir") {
        path.file_name().and_then(|s| s.to_str()).unwrap_or(alias)
    } else {
        alias
    };
    let mut budget = 128 * 1024 * 1024;
    let mut items = Vec::new();
    for file in files {
        if extension(&file) == "mod" {
            items.extend(legacy::packages(&file, &name(&file)?, &mut budget)?);
        } else {
            items.push(package(&file, nickname, &mut budget)?);
        }
        if items.len() > 50_000 {
            return Err("Library limit of 50,000 entries exceeded.".into());
        }
    }
    Ok(Input::Session(items))
}

fn members(path: &Path, expected: Option<Kind>) -> Result<(Option<Kind>, Vec<PathBuf>), String> {
    let mut files = Vec::new();
    let mut kind = expected;
    let standalone =
        expected.is_none() && !matches!(extension(path).as_str(), "pretty" | "kicad_symdir");
    for entry in path.read_dir().map_err(|why| why.to_string())? {
        let file = entry.map_err(|why| why.to_string())?;
        let ext = extension(&file.path());
        let format = match ext.as_str() {
            "kicad_sym" => Kind::Symbol,
            "kicad_mod" => Kind::Footprint,
            "lib" if standalone => Kind::Symbol,
            "mod" if standalone => Kind::Footprint,
            _ => continue,
        };
        if file.file_type().map_err(|why| why.to_string())?.is_dir() {
            continue;
        }
        if expected.is_some_and(|k| k != format) {
            continue;
        }
        let member = relative_path(path, &file.file_name().to_string_lossy())?;
        if matches!(ext.as_str(), "lib" | "mod") && !legacy::has_header(&member, format)? {
            continue; // SPICE libraries share these extensions.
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
        files.push(member);
    }
    files.sort();
    Ok((kind, files))
}

// Keep individual codec and placement tests independent of database setup.
#[cfg(test)]
pub(super) fn load(path: &Path, source: Option<(&str, Kind)>) -> Result<Vec<Item>, String> {
    match input(path, source)? {
        Input::Session(items) => Ok(items),
        Input::Native(_) => Err("Use the native library importer.".into()),
        Input::Local(SymbolInput::Single(alias, library)) => {
            let mut items = Vec::new();
            visit_file(&library, &mut |component, _, _| {
                items.push(Item::new(&library, &alias, Asset::Symbol(component))?);
                Ok(())
            })?;
            Ok(items)
        }
        Input::Local(SymbolInput::Unpacked(alias, files)) => {
            let mut items = Vec::new();
            Symbols::visit_paths(&files, &mut |part, _, _| {
                items.push(Item::symbol(path, &alias, part));
                Ok(())
            })?;
            Ok(items)
        }
        Input::Local(SymbolInput::Collection(files)) => {
            let mut items = Vec::new();
            for member in files {
                items.extend(load(&member, None)?);
            }
            Ok(items)
        }
    }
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

fn session_file(path: &Path, alias: &str, expected: Option<Kind>) -> Result<Vec<Item>, String> {
    let ext = extension(path);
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
        if expected.is_some() {
            return Err("Open FPL files directly from the Parts library.".into());
        }
        return footprints(path);
    }
    if ext == "kicad_mod" && expected.is_none() {
        let folder = name(path.parent().ok_or("Missing parent folder.")?)?;
        let mut budget = 16 * 1024 * 1024;
        return Ok(vec![package(path, &folder, &mut budget)?]);
    }
    if ext == "mod" && expected != Some(Kind::Symbol) {
        let mut budget = 128 * 1024 * 1024;
        return legacy::packages(path, alias, &mut budget);
    }
    if expected.is_some() || !ext.is_empty() {
        return Err(
            "Expected an FPL file, KiCad library, footprint, .pretty folder or library table."
                .into(),
        );
    }
    let data = read(path, tiara_format_kicad_library_table::MAX_BYTES)?;
    let (entries, kind) = match alias {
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
