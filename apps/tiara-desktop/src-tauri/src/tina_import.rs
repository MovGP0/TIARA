use std::path::PathBuf;

#[cfg(feature = "desktop")]
use serde::Deserialize;
use serde::Serialize;
use tiara_core::tina_migration::{ImportDestination, ImportOutcome, ImportRequest, Installation};

#[derive(Debug, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
#[cfg(feature = "desktop")]
pub enum Action {
    Open,
    Browse {
        session: u64,
    },
    Import {
        session: u64,
        selection: usize,
        include_examples: bool,
    },
    Close {
        session: u64,
        open_log: bool,
    },
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Choice {
    name: String,
    hint: String,
    available: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Info {
    session: u64,
    installations: Vec<Choice>,
    browsed: Option<Choice>,
}

#[derive(Debug, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Reply {
    Dialog {
        info: Info,
        #[serde(rename = "browseSelected")]
        browse_selected: bool,
    },
    NothingToCopy,
    Copied {
        count: usize,
    },
    Closed,
}

#[derive(Default)]
pub struct State {
    sequence: u64,
    active: Option<Session>,
}

struct Session {
    id: u64,
    installations: Vec<Installation>,
    browsed: Option<Installation>,
    destination: ImportDestination,
    busy: bool,
    completed: Option<ImportOutcome>,
}

impl Session {
    fn info(&self) -> Info {
        let choice = |installation: &Installation| Choice {
            name: installation.display_name.clone(),
            hint: installation.hint(),
            available: installation
                .import_request(&self.destination, false)
                .is_some(),
        };
        Info {
            session: self.id,
            installations: self.installations.iter().map(choice).collect(),
            browsed: self.browsed.as_ref().map(choice),
        }
    }

    fn require_idle(&self) -> Result<(), String> {
        if self.busy {
            return Err("The TINA library import is busy.".into());
        }
        Ok(())
    }
}

impl State {
    pub fn open(
        &mut self,
        installations: Vec<Installation>,
        destination: ImportDestination,
    ) -> Result<Reply, String> {
        if self.active.is_some() {
            return Err("The TINA library import dialog is already open.".into());
        }
        self.sequence = self
            .sequence
            .checked_add(1)
            .ok_or("Too many import sessions.")?;
        let session = Session {
            id: self.sequence,
            installations,
            browsed: None,
            destination,
            busy: false,
            completed: None,
        };
        let info = session.info();
        self.active = Some(session);
        Ok(Reply::Dialog {
            info,
            browse_selected: false,
        })
    }

    fn session(&mut self, id: u64) -> Result<&mut Session, String> {
        self.active
            .as_mut()
            .filter(|session| session.id == id)
            .ok_or_else(|| "The TINA library import dialog has closed.".into())
    }

    pub fn start_browse(&mut self, id: u64) -> Result<PathBuf, String> {
        let session = self.session(id)?;
        session.require_idle()?;
        session.busy = true;
        Ok(session.destination.folders.tina.clone())
    }

    pub fn finish_browse(
        &mut self,
        id: u64,
        installation: Option<Installation>,
    ) -> Result<Reply, String> {
        let session = self.session(id)?;
        session.busy = false;
        let browse_selected = installation.is_some();
        if let Some(installation) = installation {
            session.browsed = Some(installation);
        }
        Ok(Reply::Dialog {
            info: session.info(),
            browse_selected,
        })
    }

    pub fn start_import(
        &mut self,
        id: u64,
        selection: usize,
        include_examples: bool,
    ) -> Result<ImportRequest, String> {
        let session = self.session(id)?;
        session.require_idle()?;
        if session.completed.is_some() {
            return Err("Answer the completed import’s log prompt first.".into());
        }
        let installation = if selection == session.installations.len() {
            session.browsed.as_ref()
        } else {
            session.installations.get(selection)
        };
        let request = installation
            .and_then(|installation| {
                installation.import_request(&session.destination, include_examples)
            })
            .ok_or("Select an earlier TINA installation with settings and catalogue folders.")?;
        session.busy = true;
        Ok(request)
    }

    pub fn finish_import(
        &mut self,
        id: u64,
        result: Result<ImportOutcome, String>,
    ) -> Result<Reply, String> {
        let session = self.session(id)?;
        session.busy = false;
        match result? {
            ImportOutcome::NothingToCopy => Ok(Reply::NothingToCopy),
            ImportOutcome::Copied {
                files,
                log_path,
                library_rebuild_requested,
            } => {
                let count = files.len();
                session.completed = Some(ImportOutcome::Copied {
                    files,
                    log_path,
                    library_rebuild_requested,
                });
                Ok(Reply::Copied { count })
            }
        }
    }

    pub fn log_to_open(&mut self, id: u64) -> Result<PathBuf, String> {
        let session = self.session(id)?;
        session.require_idle()?;
        session
            .completed
            .as_ref()
            .and_then(ImportOutcome::log_path)
            .map(PathBuf::from)
            .ok_or_else(|| "This import has no completed log.".into())
    }

    pub fn close(&mut self, id: u64) -> Result<Reply, String> {
        self.session(id)?.require_idle()?;
        self.active = None;
        Ok(Reply::Closed)
    }
}

#[cfg(test)]
#[path = "tina_import_tests.rs"]
mod tests;
