//! Edits belong to the imported file snapshot. Only the native picker supplies
//! paths, and no editor operation writes back to the original file.
use super::{Asset, Catalogue, Item, Store, files};
use crate::desktop::library_files::read;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::ops::Range;
use std::path::Path;
use std::sync::Arc;
use tiara_format_kicad_embedded::{Resource, reference, resources};
use tiara_format_kicad_footprint::{
    FootprintMapper,
    codec::FootprintRecord,
    edit::{self, Change, Record},
    geometry::{Geometry, geometry},
};
use tiara_format_ports::ImportMapper;
use tiara_kicad_sexpr::{MAX_BYTES, Node, parse, parse_document};
use tiara_parts::Footprint;

pub(in crate::desktop) mod attachments;
mod board;
pub(in crate::desktop) mod fpl;
pub(in crate::desktop) mod wizard;
pub(super) use board::board;
#[cfg(test)]
mod tests;

const MAX_PART: usize = 16 * 1024 * 1024;
type Result<T> = std::result::Result<T, String>;
fn error(why: impl std::fmt::Display) -> String {
    why.to_string()
}

/// One immutable copy of the input, including whitespace and unknown PCB records.
struct Document {
    name: String,
    board: bool,
    input: String,
    spans: Vec<Range<usize>>,
    attachments: BTreeMap<String, Resource>,
}

#[derive(Clone)]
pub(super) struct Source {
    document: Arc<Document>,
    pub(super) slot: usize,
    revision: usize,
    changed: Option<Arc<str>>,
    group_locked: bool,
}

impl Source {
    pub(super) fn board(&self) -> bool {
        self.document.board
    }

    fn text(&self) -> &str {
        self.changed
            .as_deref()
            .unwrap_or_else(|| &self.document.input[self.document.spans[self.slot].clone()])
    }

    fn check(&self, revision: usize) -> Result<()> {
        if self.revision != revision {
            return Err("The footprint or board changed. Reopen the editor.".into());
        }
        Ok(())
    }

    pub(super) fn geometry(&self) -> Result<Geometry> {
        let root = parse(self.text().as_bytes(), "footprint").map_err(error)?;
        geometry(&root).map_err(error)
    }

    pub(super) fn board_graphics(&self) -> Result<Vec<tiara_parts::FootprintGraphic>> {
        let root = parse(self.text().as_bytes(), "footprint").map_err(error)?;
        tiara_format_kicad_footprint::geometry::board_graphics(&root).map_err(error)
    }

    fn replacement(
        mut self,
        revision: usize,
        changes: &[Change],
        origin: Option<[f64; 2]>,
        models: &[Arc<tiara_format_kicad_embedded::PreparedModel>],
    ) -> Result<(Self, Parsed, Geometry)> {
        self.check(revision)?;
        if self.board() && !models.is_empty() {
            return Err(
                "Attach models to a library footprint before placing it on a board.".into(),
            );
        }
        if origin.is_some() && self.board() {
            return Err("Only library footprints have an editable local origin.".into());
        }
        if self.group_locked && !changes.is_empty() {
            return Err("This footprint belongs to a locked board group.".into());
        }
        if changes.len() > 50_000 || changes.iter().map(|c| c.text.len()).sum::<usize>() > MAX_PART
        {
            return Err("Footprint edits exceed the size limit.".into());
        }
        let text = edit::apply(self.text(), self.board(), changes)?;
        // All field edits use the original frame until Apply. Every preview
        // starts from the same revision, so dragging cannot compound offsets.
        let mut text = match origin {
            Some([x, y]) => edit::recenter(&text, x, y)?,
            None => text,
        };
        if !self.board() && !changes.is_empty() {
            text = tiara_format_kicad_embedded::remove_unlinked_models(self.text(), text)
                .map_err(error)?;
        }
        for model in models {
            text = model.embed(&text).map_err(error)?;
        }
        if text.len() > MAX_PART {
            return Err("Footprint exceeds 16 MiB.".into());
        }
        let root = parse(text.as_bytes(), "footprint").map_err(error)?;
        let parsed = Parsed::from_tree(&root, &self.document)?;
        let preview = geometry(&root).map_err(error)?;
        self.changed = Some(text.into());
        Ok((self, parsed, preview))
    }
}

struct Parsed {
    footprint: Footprint,
    attachments: Arc<[Resource]>,
}

impl Parsed {
    fn from_tree(root: &Node, document: &Document) -> Result<Self> {
        let record = FootprintRecord::read(root).map_err(error)?;
        let footprint = FootprintMapper.to_model(&record).map_err(error)?;
        let mut attached = resources(root).map_err(error)?;
        if document.board {
            board::attach_models(&mut attached, &footprint, document)?;
        }
        Ok(Self {
            footprint,
            attachments: attached.into(),
        })
    }

    fn item(self, path: &Path, library: &str, source: Source) -> Result<Item> {
        let mut item = Item::new(path, library, Asset::Footprint(self.footprint))?;
        item.resources = self.attachments;
        item.footprint_source = Some(source);
        Ok(item)
    }
}

pub(super) fn package(path: &Path, alias: &str, bytes: Vec<u8>) -> Result<Item> {
    let source = String::from_utf8(bytes).map_err(error)?;
    let document = Arc::new(Document {
        name: files::name(path)?,
        board: false,
        spans: std::iter::once(0..source.len()).collect(),
        input: source,
        attachments: BTreeMap::new(),
    });
    let parsed = parse(document.input.as_bytes(), "footprint")
        .map_err(error)
        .and_then(|root| Parsed::from_tree(&root, &document))
        .map_err(|why| format!("{}: {why}", path.display()))?;
    parsed.item(
        path,
        alias,
        Source {
            document,
            slot: 0,
            revision: 0,
            changed: None,
            group_locked: false,
        },
    )
}

#[derive(Serialize)]
pub struct Definition {
    name: String,
    revision: usize,
    board: bool,
    records: Vec<Record>,
}

#[derive(Serialize)]
pub struct Preview {
    footprint: Footprint,
    geometry: Geometry,
}

impl Catalogue {
    fn source_for_edit(&self, id: usize) -> Result<&Source> {
        self.item(id)?.footprint_source.as_ref().ok_or_else(|| {
            "Choose a modern KiCad footprint or a footprint on a KiCad board.".into()
        })
    }

    fn apply_footprint(&mut self, id: usize, mut source: Source, parsed: Parsed) -> Result<usize> {
        let current = self.source_for_edit(id)?;
        current.check(source.revision)?;
        if !Arc::ptr_eq(&current.document, &source.document) || source.slot != current.slot {
            return Err("The selected footprint changed.".into());
        }
        let Asset::Footprint(old) = &self.item(id)?.asset else {
            return Err("Missing footprint.".into());
        };
        if old.name != parsed.footprint.name {
            return Err("A footprint edit cannot change its library identity.".into());
        }
        let next = current
            .revision
            .checked_add(1)
            .ok_or("Too many footprint edits.")?;
        if source.board() {
            let peers = self.snapshot(id, source.revision)?;
            let mut size = source.document.input.len();
            for peer in peers {
                let updated = if peer.slot == source.slot {
                    &source
                } else {
                    &peer
                };
                size = size - source.document.spans[peer.slot].len() + updated.text().len();
            }
            if size > MAX_BYTES {
                return Err("Edited board exceeds 64 MiB.".into());
            }
            // A save from any open editor represents all footprints on this board.
            for item in &mut self.items {
                if let Some(other) = &mut item.footprint_source
                    && Arc::ptr_eq(&source.document, &other.document)
                {
                    other.revision = next;
                }
            }
        }
        let item = &mut self.items[id];
        source.revision = next;
        item.footprint_source = Some(source);
        item.search = format!(
            "{}\n{}\n{} {} {}",
            item.library,
            item.name,
            parsed.footprint.name,
            parsed.footprint.description,
            parsed.footprint.tags
        )
        .to_lowercase();
        item.resources = parsed.attachments;
        item.asset = Asset::Footprint(parsed.footprint);
        self.pending_models.clear_for(id);
        Ok(id)
    }

    fn snapshot(&self, id: usize, revision: usize) -> Result<Vec<Source>> {
        let selected = self.source_for_edit(id)?;
        selected.check(revision)?;
        if !selected.board() {
            return Ok(vec![selected.clone()]);
        }
        let parts: Vec<_> = self
            .items
            .iter()
            .filter_map(|item| item.footprint_source.as_ref())
            .filter(|s| Arc::ptr_eq(&selected.document, &s.document))
            .cloned()
            .collect();
        if parts.len() != selected.document.spans.len()
            || parts
                .iter()
                .enumerate()
                .any(|(i, s)| s.slot != i || s.revision != revision)
        {
            return Err("Incomplete board snapshot.".into());
        }
        Ok(parts)
    }
}

fn save(snapshot: &[Source], path: &Path) -> Result<()> {
    let source = snapshot.first().ok_or("Empty footprint selection.")?;
    let ext = if source.board() {
        "kicad_pcb"
    } else {
        "kicad_mod"
    };
    let path = files::export_destination(path, ext)?;
    let mut output =
        tempfile::NamedTempFile::new_in(path.parent().ok_or("Choose a folder.")?).map_err(error)?;
    let doc = &source.document;
    let mut offset = 0;
    for (part, span) in snapshot.iter().zip(&doc.spans) {
        output
            .write_all(&doc.input.as_bytes()[offset..span.start])
            .map_err(error)?;
        output.write_all(part.text().as_bytes()).map_err(error)?;
        offset = span.end;
    }
    output
        .write_all(&doc.input.as_bytes()[offset..])
        .map_err(error)?;
    output.persist_noclobber(path).map_err(error)?;
    Ok(())
}

#[tauri::command]
pub async fn footprint_definition(store: tauri::State<'_, Store>, id: usize) -> Result<Definition> {
    let (source, name) = {
        let db = store.get()?;
        (db.source_for_edit(id)?.clone(), db.item(id)?.name.clone())
    };
    store
        .blocking(move |_| {
            Ok(Definition {
                name,
                revision: source.revision,
                board: source.board(),
                records: edit::records(source.text(), source.board())?,
            })
        })
        .await
}

#[tauri::command]
pub async fn preview_footprint_edit(
    store: tauri::State<'_, Store>,
    id: usize,
    revision: usize,
    changes: Vec<Change>,
    origin: Option<[f64; 2]>,
    attachments: Option<Vec<u32>>,
) -> Result<Preview> {
    store
        .blocking(move |store| {
            let (_, parsed, geometry) = attachments::draft(
                store,
                id,
                revision,
                &changes,
                origin,
                attachments.as_deref().unwrap_or_default(),
            )?;
            Ok(Preview {
                footprint: parsed.footprint,
                geometry,
            })
        })
        .await
}

#[tauri::command]
pub async fn apply_footprint_edit(
    store: tauri::State<'_, Store>,
    id: usize,
    revision: usize,
    changes: Vec<Change>,
    origin: Option<[f64; 2]>,
    attachments: Option<Vec<u32>>,
) -> Result<usize> {
    store
        .blocking(move |store| {
            let (source, parsed, _) = attachments::draft(
                store,
                id,
                revision,
                &changes,
                origin,
                attachments.as_deref().unwrap_or_default(),
            )?;
            store.get()?.apply_footprint(id, source, parsed)
        })
        .await
}

#[tauri::command]
pub async fn export_footprint(
    store: tauri::State<'_, Store>,
    id: usize,
    revision: usize,
) -> Result<Option<String>> {
    let source = store.get()?.source_for_edit(id)?.clone();
    source.check(revision)?;
    let ext = if source.board() {
        "kicad_pcb"
    } else {
        "kicad_mod"
    };
    let filename = files::export_name(&source.document.name, ext);
    let Some(destination) = rfd::AsyncFileDialog::new()
        .set_title("Export a new KiCad file")
        .add_filter("KiCad", &[ext])
        .set_file_name(filename)
        .save_file()
        .await
    else {
        return Ok(None);
    };
    store
        .blocking(move |store| {
            let path = files::export_destination(destination.path(), ext)?;
            let snapshot = store.get()?.snapshot(id, revision)?;
            save(&snapshot, &path)?;
            Ok(Some(path.display().to_string()))
        })
        .await
}
