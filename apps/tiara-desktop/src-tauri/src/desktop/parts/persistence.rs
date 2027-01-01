//! Persistent local symbol libraries. Keep only the library directory in RAM.
//! Each batch writes an index record and a separate, opaque symbol body. A
//! replacement becomes visible in one transaction after the last callback.
use super::{Item, Kind, LibraryFormat, Page, Row};
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, RwLock, RwLockReadGuard};
use surrealdb::Surreal;
use surrealdb::engine::local::{Db, SurrealKv};
use surrealdb::opt::Config;
use surrealdb::types::SurrealValue;
use tiara_parts::Component;
use tokio::runtime::Runtime;

mod archive;
mod convert;
mod edit;
mod import;
mod pcb_component;
mod search;
#[cfg(test)]
mod tests;

pub(super) const FIRST_ID: usize = 1_000_000;
type Result<T> = std::result::Result<T, String>;
type Directory = BTreeMap<usize, Collection>;

#[derive(Debug, Serialize)]
pub struct ConversionPreview {
    pub count: usize,
    pub warnings: std::collections::BTreeSet<String>,
}

#[derive(Debug, Serialize)]
pub struct Library {
    pub name: String,
    pub count: usize,
    pub revision: usize,
    pub edited: bool,
    pub format: LibraryFormat,
}

#[derive(Debug, Clone, SurrealValue)]
struct Collection {
    first_slot: usize,
    entries: usize,
    library: String,
    source_path: String,
    root_path: String,
    published: bool,
    edited: bool,
    format_version: u32,
    source_kind: String,
    source_size: usize,
}

impl Collection {
    fn format(&self) -> Result<LibraryFormat> {
        LibraryFormat::parse(&self.source_kind)
    }
}

pub(super) struct SymbolStore {
    db: Surreal<Db>,
    runtime: tokio::runtime::Handle,
    owner: Option<Runtime>,
    directory: RwLock<Directory>,
    writer: Mutex<usize>,
}

fn error(e: impl std::fmt::Display) -> String {
    format!("Symbol database: {e}")
}

impl SymbolStore {
    pub(super) fn open(path: &Path) -> Result<Self> {
        std::fs::create_dir_all(path).map_err(error)?;
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .thread_name("tiara-symbols")
            .build()
            .map_err(error)?;
        let (db, groups, next) = runtime.block_on(Self::connect(path)).map_err(error)?;
        let (live, stale): (Vec<_>, Vec<_>) = groups.into_iter().partition(|g| g.published);
        let mut directory = Directory::new();
        for group in live {
            if group.first_slot < FIRST_ID
                || group.entries == 0
                || group
                    .first_slot
                    .checked_add(group.entries)
                    .is_none_or(|end| end > next)
            {
                return Err("Invalid symbol database directory.".into());
            }
            directory.insert(group.first_slot, group);
        }
        let store = Self {
            db,
            runtime: runtime.handle().clone(),
            owner: Some(runtime),
            directory: RwLock::new(directory),
            writer: Mutex::new(next),
        };
        // A stopped import or interrupted reclamation is never visible to
        // readers. Resume removing its batches before accepting new imports.
        for group in stale {
            store.reclaim(&group)?;
        }
        Ok(store)
    }

    async fn connect(path: &Path) -> surrealdb::Result<(Surreal<Db>, Vec<Collection>, usize)> {
        let config = Config::default()
            .datastore_option("surrealkv_block_cache_capacity", 16 * 1024 * 1024)
            .datastore_option("surrealkv_max_memtable_size", 8 * 1024 * 1024);
        let db = Surreal::new::<SurrealKv>((path, config)).await?;
        db.use_ns("tiara").use_db("symbols").await?;
        db.query("DEFINE TABLE IF NOT EXISTS part_set SCHEMALESS;
            DEFINE TABLE IF NOT EXISTS part_head SCHEMALESS;
            DEFINE TABLE IF NOT EXISTS part_source SCHEMALESS;
            DEFINE TABLE IF NOT EXISTS part_body SCHEMALESS;
            DEFINE TABLE IF NOT EXISTS part_meta SCHEMALESS;
            DEFINE INDEX IF NOT EXISTS part_identity ON TABLE part_head FIELDS batch_id, label UNIQUE;
            DEFINE INDEX IF NOT EXISTS part_position ON TABLE part_head FIELDS slot UNIQUE;")
            .await?.check()?;
        let mut reply = db.query("SELECT first_slot, entries, library, source_path, root_path, published, edited, format_version, source_kind, source_size FROM part_set;
            SELECT VALUE next_slot FROM part_meta:sequence;").await?.check()?;
        let groups: Vec<Collection> = reply.take(0)?;
        let slots: Vec<usize> = reply.take(1)?;
        Ok((db, groups, slots.first().copied().unwrap_or(FIRST_ID)))
    }

    fn read(&self) -> Result<RwLockReadGuard<'_, Directory>> {
        self.directory.read().map_err(error)
    }

    pub(super) fn libraries(&self) -> Result<Vec<Library>> {
        let mut libraries = self
            .read()?
            .values()
            .map(|g| {
                Ok(Library {
                    name: g.library.clone(),
                    count: g.entries,
                    revision: g.first_slot,
                    edited: g.edited,
                    format: g.format()?,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        libraries.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(libraries)
    }
}

impl Drop for SymbolStore {
    fn drop(&mut self) {
        // Tauri may release the last store reference on an async worker.
        // Tokio forbids blocking shutdown or dropping a runtime there.
        let Some(runtime) = self.owner.take() else {
            return;
        };
        let db = &self.db;
        let close = move || {
            let _ = runtime.block_on(db.shutdown());
        };
        if tokio::runtime::Handle::try_current().is_ok() {
            std::thread::scope(|scope| {
                scope.spawn(close);
            });
        } else {
            close();
        }
    }
}
