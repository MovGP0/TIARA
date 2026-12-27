//! Resolve legacy sidecars only within the selected directory. Conversions
//! feed the usual symbol transaction or the session footprint catalogue.
use super::{Asset, Emit, Item, Kind, read, relative_path};
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};
use tiara_format_kicad_footprint::legacy::{LegacyFootprints, MAX_BYTES};
use tiara_format_kicad_symbol::{dcm, legacy};
use tiara_format_ports::Import;

fn companion(path: &Path, extension: &str) -> Result<Option<PathBuf>, String> {
    let root = path.parent().ok_or("Missing library folder.")?;
    let stem = path.file_stem().ok_or("Missing library name.")?;
    let mut found = None;
    for entry in root.read_dir().map_err(|why| why.to_string())? {
        let member = entry.map_err(|why| why.to_string())?.path();
        if !member
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case(extension))
        {
            continue;
        }
        let Some(other) = member.file_stem() else {
            continue;
        };
        if stem != other && !(cfg!(windows) && stem.eq_ignore_ascii_case(other)) {
            continue;
        }
        if found.is_some() {
            return Err(format!(
                "Multiple matching .{extension} files for {}.",
                path.display()
            ));
        }
        let name = member
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or("Invalid library filename.")?;
        found = Some(relative_path(root, name)?);
    }
    Ok(found)
}

pub(super) fn paired_library(path: &Path) -> Result<PathBuf, String> {
    companion(path, "lib")?.ok_or_else(|| {
        format!(
            "Documentation needs a matching KiCad .lib file next to {}.",
            path.display()
        )
    })
}

fn open(path: &Path) -> Result<File, String> {
    let report = |e| format!("{}: {e}", path.display());
    if !path.metadata().map_err(report)?.is_file() {
        return Err(format!("Expected a regular file: {}", path.display()));
    }
    File::open(path).map_err(report)
}

pub(super) fn has_header(path: &Path, kind: Kind) -> Result<bool, String> {
    let mut prefix = Vec::new();
    open(path)?
        .take(128)
        .read_to_end(&mut prefix)
        .map_err(|why| why.to_string())?;
    let line = prefix.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&prefix);
    let word = line
        .split(u8::is_ascii_whitespace)
        .find(|s| !s.is_empty())
        .unwrap_or_default();
    Ok(if kind == Kind::Footprint {
        word.starts_with(b"PCBNEW-LibModule-")
    } else {
        matches!(word, b"EESchema-LIBRARY" | b"EESchema-LIB")
    })
}

fn require_header(path: &Path, kind: Kind) -> Result<(), String> {
    if has_header(path, kind)? {
        return Ok(());
    }
    Err(format!(
        "{} has no legacy KiCad header. For a SPICE model, use the New Macro Wizard.",
        path.display()
    ))
}

pub(super) fn symbols(path: &Path, emit: &mut Emit<'_>) -> Result<(), String> {
    require_header(path, Kind::Symbol)?;
    let docs = if let Some(sidecar) = companion(path, "dcm")? {
        dcm::Dcm
            .import(&read(&sidecar, dcm::MAX_BYTES)?)
            .map_err(|why| format!("{}: {why}", sidecar.display()))?
    } else {
        dcm::Documentation::default()
    };
    legacy::visit(BufReader::new(open(path)?), &docs, emit)
        .map_err(|why| format!("{}: {why}", path.display()))
}

pub(super) fn packages(path: &Path, alias: &str, budget: &mut usize) -> Result<Vec<Item>, String> {
    require_header(path, Kind::Footprint)?;
    let bytes = read(path, (*budget).min(MAX_BYTES))?;
    *budget -= bytes.len();
    let packages = LegacyFootprints
        .import(&bytes)
        .map_err(|why| format!("{}: {why}", path.display()))?;
    packages
        .into_iter()
        .map(|package| {
            // A .mod library can contain many modules. Pair by module name
            // inside its nickname, never by the container's filename.
            let name = package.name.clone();
            let mut item = Item::new(path, alias, Asset::Footprint(package))?;
            item.name = name;
            Ok(item)
        })
        .collect()
}
