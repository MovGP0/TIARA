use super::{Collection, Component, Path, Result, SurrealValue, SymbolStore, error};
use crate::desktop::parts::LibraryFormat;
use surrealdb::types::RecordId;
use tiara_parts::{LibrarySymbol, SymbolSource};

type Emit<'a> = dyn FnMut(LibrarySymbol) -> Result<()> + 'a;

const BATCH_SIZE: usize = 128;
const BATCH_BYTES: usize = 1_048_576;

#[derive(SurrealValue)]
struct Header {
    id: RecordId,
    slot: usize,
    batch_id: usize,
    label: String,
    searchable: String,
}

#[derive(SurrealValue)]
struct Body {
    id: RecordId,
    payload: String,
}

#[derive(Default)]
struct Batch {
    headers: Vec<Header>,
    bodies: Vec<Body>,
    bytes: usize,
}

pub(super) fn record(table: &str, slot: usize) -> Result<RecordId> {
    let id = i64::try_from(slot).map_err(error)?;
    if id >= (1_i64 << 53) {
        return Err("Symbol ID exceeds the editor's range.".into());
    }
    Ok(RecordId::new(table, id))
}

fn path_text(path: &Path) -> Result<String> {
    path.to_str()
        .map(str::to_owned)
        .ok_or_else(|| "Library paths must be valid Unicode.".into())
}

impl Batch {
    fn push(&mut self, group: &Collection, row: &LibrarySymbol) -> Result<()> {
        let slot = group.first_slot + group.entries + self.headers.len();
        let payload = serde_json::to_string(row).map_err(error)?;
        let symbol = &row.component;
        let mut searchable = format!("{}\n{}", group.library, symbol.name);
        for field in &symbol.fields {
            searchable.push('\n');
            searchable.push_str(&field.value);
        }
        self.bytes += payload.len() + searchable.len();
        self.headers.push(Header {
            id: record("part_head", slot)?,
            slot,
            batch_id: group.first_slot,
            label: symbol.name.clone(),
            searchable: searchable.to_lowercase(),
        });
        self.bodies.push(Body {
            id: record("part_body", slot)?,
            payload,
        });
        Ok(())
    }
}

impl SymbolStore {
    pub(in super::super) fn import(
        &self,
        library: &str,
        source: &Path,
        root: &Path,
        visit: impl FnOnce(&mut dyn FnMut(Component, &str, u32) -> Result<()>) -> Result<()>,
    ) -> Result<usize> {
        self.import_records(library, source, root, LibraryFormat::KiCad, &[], visit)
    }

    pub(in super::super) fn import_records(
        &self,
        library: &str,
        source: &Path,
        root: &Path,
        format: LibraryFormat,
        archive: &[u8],
        visit: impl FnOnce(&mut dyn FnMut(Component, &str, u32) -> Result<()>) -> Result<()>,
    ) -> Result<usize> {
        self.import_source(library, source, root, format, archive, |archive, emit| {
            let mut ordinal = 0;
            visit(&mut |symbol, original, version| {
                let source = match format {
                    LibraryFormat::KiCad => SymbolSource::KiCad {
                        version,
                        definition: original.to_owned(),
                    },
                    LibraryFormat::SchLib => SymbolSource::AltiumSchematic {
                        archive,
                        slot: ordinal,
                    },
                    LibraryFormat::IntLib => SymbolSource::AltiumIntegrated {
                        archive,
                        slot: ordinal,
                    },
                    LibraryFormat::Ddb => SymbolSource::TinaDevice {
                        archive,
                        slot: ordinal,
                    },
                    LibraryFormat::Tld => SymbolSource::TinaCatalogue {
                        archive,
                        slot: ordinal,
                    },
                };
                let row = LibrarySymbol {
                    component: symbol,
                    source,
                    context: None,
                };

                ordinal += 1;
                emit(row)
            })
        })
    }

    pub(in super::super) fn import_library(
        &self,
        library: &str,
        source: &Path,
        root: &Path,
        files: &[impl AsRef<Path>],
        validate: &mut dyn FnMut(&Component) -> Result<()>,
    ) -> Result<usize> {
        self.import_source(
            library,
            source,
            root,
            LibraryFormat::KiCad,
            &[],
            |_, emit| {
                tiara_format_kicad_symbol::Symbols::visit_library(files, &mut |row| {
                    validate(&row.component)?;
                    emit(row)
                })
            },
        )
    }

    fn import_source(
        &self,
        library: &str,
        source: &Path,
        root: &Path,
        format: LibraryFormat,
        archive: &[u8],
        visit: impl FnOnce(usize, &mut Emit<'_>) -> Result<()>,
    ) -> Result<usize> {
        if library.trim().is_empty() {
            return Err("Enter a library name.".into());
        }
        let mut next = self.writer.lock().map_err(error)?;
        let group = Collection {
            first_slot: *next,
            entries: 0,
            library: library.into(),
            source_path: path_text(source)?,
            root_path: path_text(root)?,
            published: false,
            format_version: 0,
            edited: false,
            source_kind: format.extension().into(),
            source_size: archive.len(),
        };
        let old = self
            .read()?
            .values()
            .find(|g| g.library == library)
            .map(|g| {
                if g.edited {
                    Err(format!("Library {library} has local edits. Export and remove it before importing again."))
                } else if group.source_path == g.source_path {
                    Ok(g.first_slot)
                } else {
                    Err(format!(
                        "A different library named {library} is already imported."
                    ))
                }
            })
            .transpose()?;
        let first = group.first_slot;
        let result = self.stage(&mut next, group, old, archive, |emit| visit(first, emit));
        drop(next);
        result
    }

    pub(super) fn stage(
        &self,
        next: &mut usize,
        mut group: Collection,
        old: Option<usize>,
        archive: &[u8],
        visit: impl FnOnce(&mut Emit<'_>) -> Result<()>,
    ) -> Result<usize> {
        let mut batch = Batch::default();
        let staged = visit(&mut |row| {
            if let SymbolSource::KiCad { version, .. } = &row.source {
                group.format_version = group.format_version.max(*version);
            }
            batch.push(&group, &row)?;
            if batch.headers.len() >= BATCH_SIZE || batch.bytes >= BATCH_BYTES {
                self.write_batch(&mut group, &mut batch)?;
            }
            Ok(())
        })
        .and_then(|()| self.write_batch(&mut group, &mut batch))
        .and_then(|()| {
            if group.entries == 0 {
                return Err("No symbols found.".into());
            }
            self.archive(&group, archive)
        });
        *next = group.first_slot + group.entries;
        if let Err(why) = staged {
            if group.entries > 0 {
                self.reclaim(&group)?;
            }
            return Err(why);
        }
        let first = group.first_slot;
        let retired = {
            // A search sees all of either generation, even across a replacement.
            let mut directory = self.directory.write().map_err(error)?;
            self.runtime.block_on(self.db.query(
                "BEGIN TRANSACTION;
                 UPDATE part_set SET published = false WHERE first_slot = $previous AND published = true RETURN NONE;
                 UPDATE $target SET published = true RETURN NONE;
                 COMMIT TRANSACTION;")
                .bind(("previous",old.unwrap_or_default())).bind(("target",record("part_set",first)?))
                .into_future()).map_err(error)?.check().map_err(error)?;
            group.published = true;
            let retired = old.and_then(|id| directory.remove(&id));
            directory.insert(first, group);
            retired
        };
        if let Some(previous) = retired {
            self.reclaim(&previous)?;
        }
        Ok(first)
    }

    fn write_batch(&self, group: &mut Collection, pending: &mut Batch) -> Result<()> {
        if pending.headers.is_empty() {
            return Ok(());
        }
        let batch = std::mem::take(pending);
        let entries = group.entries + batch.headers.len();
        let next = group.first_slot + entries;
        let target = record("part_set", group.first_slot)?;
        let reply = self
            .runtime
            .block_on(
                self.db
                    .query(
                        "BEGIN TRANSACTION;
             UPSERT $target SET first_slot=$first, library=$name, entries=$size,
                 root_path=$root, source_path=$source, source_kind=$kind, source_size=$bytes, edited=$edited, format_version=$version, published=false RETURN NONE;
             INSERT INTO part_head $headers RETURN NONE;
             INSERT INTO part_body $bodies RETURN NONE;
             UPSERT part_meta:sequence SET next_slot=$next RETURN NONE;
             COMMIT TRANSACTION;",
                    )
                    .bind(("target", target))
                    .bind(("first", group.first_slot))
                    .bind(("name", group.library.clone()))
                    .bind(("size", entries))
                    .bind(("root", group.root_path.clone()))
                    .bind(("source", group.source_path.clone()))
                    .bind(("next", next))
                    .bind(("kind",group.source_kind.clone()))
                    .bind(("bytes",group.source_size))
                    .bind(("edited", group.edited))
                    .bind(("version", group.format_version))
                    .bind(("headers", batch.headers))
                    .bind(("bodies", batch.bodies))
                    .into_future(),
            )
            .map_err(error)?;
        reply.check().map_err(error)?;
        group.entries = entries;
        Ok(())
    }

    pub(in super::super) fn remove(&self, library: &str, revision: usize) -> Result<()> {
        let _writer = self.writer.lock().map_err(error)?;
        let removed = {
            let mut directory = self.directory.write().map_err(error)?;
            let id = directory
                .values()
                .find(|g| g.library == library && g.first_slot == revision)
                .ok_or("Library changed. Refresh and retry.")?
                .first_slot;
            self.runtime
                .block_on(
                    self.db
                        .query("UPDATE $target SET published = false RETURN NONE")
                        .bind(("target", record("part_set", id)?))
                        .into_future(),
                )
                .map_err(error)?
                .check()
                .map_err(error)?;
            directory
                .remove(&id)
                .ok_or("Library was already removed.")?
        };
        self.reclaim(&removed)
    }

    pub(super) fn reclaim(&self, group: &Collection) -> Result<()> {
        self.delete_archive(group)?;
        let end = group
            .first_slot
            .checked_add(group.entries)
            .ok_or("Invalid library range.")?;
        for start in (group.first_slot..end).step_by(BATCH_SIZE) {
            let ids = (start..end.min(start.saturating_add(BATCH_SIZE)))
                .flat_map(|slot| [record("part_head", slot), record("part_body", slot)])
                .collect::<Result<Vec<_>>>()?;
            self.runtime
                .block_on(
                    self.db
                        .query("DELETE $records RETURN NONE")
                        .bind(("records", ids))
                        .into_future(),
                )
                .map_err(error)?
                .check()
                .map_err(error)?;
        }
        self.runtime
            .block_on(
                self.db
                    .query("DELETE $target RETURN NONE")
                    .bind(("target", record("part_set", group.first_slot)?))
                    .into_future(),
            )
            .map_err(error)?
            .check()
            .map_err(error)?;
        Ok(())
    }
}
