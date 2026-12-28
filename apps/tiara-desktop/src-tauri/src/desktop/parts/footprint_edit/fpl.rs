//! Write a new TINA library copy from a standalone `KiCad` package.
//! The client chooses a catalogue entry, never an input or output path.
use super::{Asset, Footprint, MAX_PART, Result, Store, error, files, parse, read};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::Write;
use std::path::Path;
use std::sync::Arc;
use tiara_format_fpl::{Fpl, Library, Mapper, author};
use tiara_format_ports::{Export, Import, ImportMapper};

mod supported;
#[cfg(test)]
mod tests;

#[derive(Clone)]
pub(in crate::desktop::parts) struct Original {
    hash: [u8; 32],
    groups: Arc<[String]>,
}

impl Original {
    pub(in crate::desktop::parts) fn new(
        bytes: &[u8],
        records: &[tiara_format_fpl::FootprintRecord],
    ) -> Self {
        Self {
            hash: Sha256::digest(bytes).into(),
            groups: author::groups_from_records(records).into(),
        }
    }
}

#[derive(Serialize)]
struct Destination {
    id: usize,
    label: String,
    groups: Vec<String>,
}

#[derive(Serialize)]
pub struct Options {
    footprint: Footprint,
    warnings: Vec<String>,
    libraries: Vec<Destination>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Request {
    id: usize,
    revision: usize,
    library_id: Option<usize>,
    name: String,
    group: String,
    warnings: Vec<String>,
}

impl super::Catalogue {
    fn fpl_base(&self, id: usize) -> Result<(std::path::PathBuf, [u8; 32])> {
        let item = self.item(id)?;
        let original = item
            .fpl_library
            .as_ref()
            .ok_or("Select an imported FPL library.")?;
        Ok((item.root.join(&item.library), original.hash))
    }

    fn fpl_input(&self, id: usize, revision: usize) -> Result<(super::Source, Footprint)> {
        let source = self.source_for_edit(id)?;
        source.check(revision)?;
        if source.board() {
            return Err(
                "Use a standalone library footprint. Board assignments cannot be exported to FPL."
                    .into(),
            );
        }
        let Asset::Footprint(footprint) = &self.item(id)?.asset else {
            return Err("Expected a footprint.".into());
        };
        Ok((source.clone(), footprint.clone()))
    }
}

fn base(store: &Store, request: &Request) -> Result<Library> {
    let Some(id) = request.library_id else {
        return author::new_library(&request.name).map_err(error);
    };
    let (path, hash) = store.get()?.fpl_base(id)?;
    let bytes = read(&path, MAX_PART)?;
    if <[u8; 32]>::from(Sha256::digest(&bytes)) != hash {
        return Err(
            "The original FPL changed on disk. Import the current file before adding a footprint."
                .into(),
        );
    }
    let library = Fpl.import(&bytes).map_err(error)?;
    let mut roundtrip = Vec::new();
    Fpl.export(&library, &mut roundtrip).map_err(error)?;
    if bytes != roundtrip {
        return Err("The imported FPL cannot be reproduced without changes.".into());
    }
    Ok(library)
}

fn convert(store: &Store, id: usize, revision: usize) -> Result<(author::Package, Vec<String>)> {
    let (source, footprint) = store.get()?.fpl_input(id, revision)?;
    let root = parse(source.text().as_bytes(), "footprint").map_err(error)?;
    let mut warnings = supported::check(&root)?;
    let (package, notes) = author::map::convert(&footprint).map_err(error)?;
    warnings.extend(notes);
    Ok((package, warnings))
}

// Decode the actual bytes for the preview and verify them again before publication.
fn encode(
    mut library: Library,
    group: &str,
    package: &author::Package,
) -> Result<(Vec<u8>, Footprint)> {
    author::append(&mut library, group, package).map_err(error)?;
    let mut bytes = Vec::new();
    Fpl.export(&library, &mut bytes).map_err(error)?;
    if bytes.len() > MAX_PART {
        return Err("The resulting FPL exceeds the 16 MiB import limit.".into());
    }
    let decoded = Fpl.import(&bytes).map_err(error)?;
    if decoded != library {
        return Err("The encoded FPL did not preserve its records.".into());
    }
    let entries = decoded.footprints().map_err(error)?;
    if entries.len() > 50_000 {
        return Err("Library limit of 50,000 entries exceeded.".into());
    }
    let last = entries.last().ok_or("Expected the new footprint.")?;
    let footprint = Mapper.to_model(last).map_err(error)?;
    if footprint.name != package.name
        || !footprint.tags.lines().any(|g| g == group)
        || !footprint
            .pads
            .iter()
            .map(|p| &p.number)
            .eq(package.pads.iter().map(|p| &p.number))
    {
        return Err("The FPL did not retain the group and electrical assignments.".into());
    }
    Ok((bytes, footprint))
}

fn options(store: &Store, id: usize, revision: usize) -> Result<Options> {
    let (package, warnings) = convert(store, id, revision)?;
    let (_, footprint) = encode(
        author::new_library("Preview").map_err(error)?,
        "Preview",
        &package,
    )?;
    let libraries = store
        .get()?
        .items
        .iter()
        .enumerate()
        .filter_map(|(id, item)| {
            let original = item.fpl_library.as_ref()?;
            Some(Destination {
                id,
                label: item.root.join(&item.library).display().to_string(),
                groups: original.groups.to_vec(),
            })
        })
        .collect();
    Ok(Options {
        footprint,
        warnings,
        libraries,
    })
}

fn save(store: &Store, request: &Request, destination: &Path) -> Result<String> {
    let path = files::export_destination(destination, "fpl")?;
    let (package, warnings) = convert(store, request.id, request.revision)?;
    if request.warnings != warnings {
        return Err("Review the current FPL conversion warnings before saving.".into());
    }
    let (bytes, _) = encode(base(store, request)?, &request.group, &package)?;
    let mut output =
        tempfile::NamedTempFile::new_in(path.parent().ok_or("Choose a folder.")?).map_err(error)?;
    output.write_all(&bytes).map_err(error)?;
    output.as_file().sync_all().map_err(error)?;
    let db = store.get()?;
    db.source_for_edit(request.id)?.check(request.revision)?;
    output
        .persist_noclobber(&path)
        .map_err(|why| format!("Choose a new FPL filename. {why}"))?;
    drop(db);
    Ok(path.display().to_string())
}

#[tauri::command]
pub async fn fpl_options(
    store: tauri::State<'_, Store>,
    id: usize,
    revision: usize,
) -> Result<Options> {
    store
        .blocking(move |store| options(store, id, revision))
        .await
}

#[tauri::command]
pub async fn export_fpl(
    store: tauri::State<'_, Store>,
    request: Request,
) -> Result<Option<String>> {
    let name = if let Some(id) = request.library_id {
        files::name(&store.get()?.fpl_base(id)?.0)?
    } else {
        request.name.clone()
    };
    let Some(destination) = rfd::AsyncFileDialog::new()
        .set_title("Save a new TINA footprint library")
        .add_filter("TINA footprint library", &["fpl"])
        .set_file_name(files::export_name(&name, "fpl"))
        .save_file()
        .await
    else {
        return Ok(None);
    };
    store
        .blocking(move |store| save(store, &request, destination.path()).map(Some))
        .await
}
