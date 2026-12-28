//! Routing between short-lived assets and local symbol libraries.
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard},
};

use super::{
    Catalogue, ChangedLibrary, Component, Definition, Detail, Edit, FootprintComparison, Item, Key,
    Kind, PAGE_SIZE, Page, files,
    persistence::{FIRST_ID, SymbolStore},
};
use tiara_format_kicad_symbol::{FootprintFilters, Symbols};

struct Shared {
    session: Mutex<Catalogue>,
    path: PathBuf,
    database: Mutex<Option<Arc<SymbolStore>>>,
    // Serialize writes without preventing queries during a streaming import.
    writer: Mutex<()>,
}

#[derive(Clone)]
pub struct Store(Arc<Shared>);

impl Store {
    pub(in crate::desktop) fn new(path: PathBuf) -> Self {
        Self(Arc::new(Shared {
            session: Mutex::default(),
            path,
            database: Mutex::default(),
            writer: Mutex::default(),
        }))
    }

    pub(super) async fn blocking<T: Send + 'static>(
        &self,
        work: impl FnOnce(&Self) -> Result<T, String> + Send + 'static,
    ) -> Result<T, String> {
        let handle = self.clone();
        tauri::async_runtime::spawn_blocking(move || work(&handle))
            .await
            .map_err(|why| format!("Parts library worker failed: {why}"))?
    }

    pub(super) fn get(&self) -> Result<MutexGuard<'_, Catalogue>, String> {
        self.0
            .session
            .lock()
            .map_err(|_| "Parts library is unavailable.".to_owned())
    }

    pub(super) fn symbols(&self) -> Result<Arc<SymbolStore>, String> {
        let mut slot = self
            .0
            .database
            .lock()
            .map_err(|_| "Symbol storage is unavailable.")?;
        if let Some(database) = slot.as_ref() {
            return Ok(Arc::clone(database));
        }
        // Open on first use. A failed open (for example a file in use) can be retried.
        let database = Arc::new(SymbolStore::open(&self.0.path)?);
        *slot = Some(Arc::clone(&database));
        drop(slot);
        Ok(database)
    }

    // IDs below FIRST_ID are stable indexes into the session catalogue, which
    // remains first in mixed search results. Persistent IDs start at 1,000,000
    // and never encode a visible row offset. Reimports can leave gaps.
    pub(super) fn find(
        &self,
        query: &str,
        offset: usize,
        footprints_only: bool,
        symbols_only: bool,
        library: Option<&str>,
    ) -> Result<Page, String> {
        let library = library.filter(|s| !s.is_empty());
        if symbols_only || library.is_some() {
            if footprints_only {
                return Err("Select either imported symbols or footprints.".into());
            }
            return self.symbols()?.search(query, library, offset, PAGE_SIZE);
        }
        let mut page = self.get()?.find(query, offset, footprints_only);
        if !footprints_only {
            let saved = self.symbols()?.search(
                query,
                None,
                offset.saturating_sub(page.total),
                PAGE_SIZE - page.rows.len(),
            )?;
            page.total += saved.total;
            page.rows.extend(saved.rows);
        }
        Ok(page)
    }

    pub(super) fn filtered_footprints(
        &self,
        query: &str,
        offset: usize,
        symbol: usize,
    ) -> Result<Page, String> {
        // Read the symbol before locking the footprint catalogue. It may
        // live in this same session, or in a persistent library.
        let super::Asset::Symbol(component) = self.item(symbol)?.asset else {
            return Err("Select a symbol for footprint filtering.".into());
        };
        let filters = FootprintFilters::parse(component.field("ki_fp_filters"))
            .map_err(|why| why.to_string())?;
        Ok(self.get()?.filtered_footprints(query, offset, &filters))
    }

    pub(super) fn offset(&self, id: usize) -> Result<usize, String> {
        if id < FIRST_ID {
            self.get()?.item(id)?;
            return Ok(id);
        }
        let index = self.symbols()?.offset(id)?;
        Ok(self.get()?.items.len() + index)
    }

    pub(super) fn item(&self, id: usize) -> Result<Item, String> {
        if id < FIRST_ID {
            self.get()?.item(id).cloned()
        } else {
            self.symbols()?.item(id)
        }
    }

    pub(super) fn detail(&self, id: usize) -> Result<Detail, String> {
        if id < FIRST_ID {
            let (mut detail, source) = {
                let db = self.get()?;
                (db.detail(id)?, db.item(id)?.footprint_source.clone())
            };
            if let Some(source) = source {
                match source.geometry() {
                    Ok(geometry) => detail.geometry = Some(geometry),
                    Err(why) => detail.geometry_issue = Some(why),
                }
            }
            return Ok(detail);
        }
        let item = self.symbols()?.with_resources(id)?;
        Ok(self.get()?.detail_item(&item))
    }

    pub(super) fn compare(
        &self,
        symbol: usize,
        footprint: usize,
    ) -> Result<FootprintComparison, String> {
        if symbol < FIRST_ID {
            return self.get()?.compare(symbol, footprint);
        }
        let item = self.symbols()?.item(symbol)?;
        self.get()?.compare_item(&item, footprint)
    }

    pub(super) fn writer(&self) -> Result<MutexGuard<'_, ()>, String> {
        self.0
            .writer
            .lock()
            .map_err(|_| "Symbol update failed.".to_owned())
    }

    pub(super) fn definition(&self, id: usize) -> Result<Definition, String> {
        let text = self.symbols()?.definition(id)?;
        let fields = Symbols::definition_fields(&text)?;
        Ok(Definition { text, fields })
    }

    pub(super) fn change(
        &self,
        library: &str,
        revision: usize,
        edit: &Edit,
    ) -> Result<ChangedLibrary, String> {
        let _writer = self.writer()?;
        let (name, id) = self
            .symbols()?
            .change(library, revision, edit, &mut |alias, part| {
                self.validate_symbol(alias, part)
            })?;
        Ok(ChangedLibrary { name, id })
    }

    pub(super) fn remove(&self, library: &str, revision: usize) -> Result<(), String> {
        let _writer = self.writer()?;
        self.symbols()?.remove(library, revision)
    }

    pub(super) fn import(
        &self,
        path: &Path,
        source: Option<(&str, Kind)>,
    ) -> Result<usize, String> {
        let input = match files::input(path, source)? {
            files::Input::Session(entries) => return self.get()?.add(entries),
            files::Input::Native(format) => {
                let _guard = self.writer()?;
                let db = self.symbols()?;
                return super::native::import(&db, path, &format, &mut |name, part| {
                    self.validate_symbol(name, part)
                });
            }
            files::Input::Local(input) => input,
        };
        let _writer = self.writer()?;
        let db = self.symbols()?;
        match input {
            files::SymbolInput::Single(alias, file) => self.import_file(&db, &file, &alias),
            files::SymbolInput::Unpacked(alias, members) => {
                db.import_library(&alias, path, path, &members, &mut |part| {
                    self.validate_symbol(&alias, part)
                })
            }
            files::SymbolInput::Collection(members) => {
                let mut first = None;
                for (completed, file) in members.iter().enumerate() {
                    let alias = files::name(file)?;
                    let id = self.import_file(&db, file, &alias).map_err(|why| {
                        format!("Imported {completed} libraries before stopping at {alias}: {why}")
                    })?;
                    first.get_or_insert(id);
                }
                first.ok_or_else(|| "No symbol libraries found.".into())
            }
        }
    }

    fn import_file(&self, db: &SymbolStore, path: &Path, library: &str) -> Result<usize, String> {
        let root = path.parent().ok_or("Missing library folder.")?;
        if path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("kicad_sym"))
        {
            return db.import_library(library, path, root, &[path], &mut |part| {
                self.validate_symbol(library, part)
            });
        }
        db.import(library, path, root, |emit| {
            files::visit_file(path, &mut |part, source, version| {
                self.validate_symbol(library, &part)?;
                emit(part, source, version)
            })
        })
    }

    pub(super) fn validate_symbol(&self, library: &str, part: &Component) -> Result<(), String> {
        // Session variants and persistent symbols share a namespace.
        let key = Key::Named(Kind::Symbol, library.into(), part.name.clone());
        if self.get()?.keys.contains_key(&key) {
            return Err(format!("Already loaded symbol {library}:{}", part.name));
        }
        Ok(())
    }
}
