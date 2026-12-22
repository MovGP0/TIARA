//! `LTspice` import sessions. Main's 0x01B8FDA0, 0x01B8FE70 and 0x01B90000
//! handlers define filename recall, picker cancellation and settings order.
//! The application opens the parsed document as a new unnamed owned sheet.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};
use tiara_circuit::schematic_document::{Document, Sheet};
use tiara_core::{ltspice_schematic, user_settings::UserSettings};

use super::{OpenDocument, Snapshot, Workspace};

const FILE_SETTING: &str = "LT_ImportFileName";
const DIRECTORY_SETTING: &str = "LT_ImportDir";
static NEXT_SESSION: AtomicU64 = AtomicU64::new(1);
static NEXT_OPERATION: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Default)]
pub(super) struct State {
    settings: UserSettings,
    session: Option<Session>,
}

#[derive(Debug)]
struct Session {
    info: LtspiceImportInfo,
    phase: Phase,
    operation: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    Idle,
    Browsing,
    Importing,
}

#[derive(Debug, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum LtspiceImportAction {
    Open,
    Browse { session: String, file_name: String },
    Import { session: String, file_name: String },
    Cancel { session: String },
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LtspiceImportInfo {
    pub session: String,
    pub file_name: String,
}

#[derive(Debug, Serialize)]
pub struct LtspiceImportReply {
    pub info: Option<LtspiceImportInfo>,
    pub document: Option<Snapshot>,
}

#[derive(Debug)]
pub struct PreparedLtspiceBrowse {
    session: String,
    operation: u64,
    pub directory: Option<PathBuf>,
}

#[derive(Debug, Clone)]
pub struct PreparedLtspiceImport {
    session: String,
    operation: u64,
    source: PathBuf,
}

impl PreparedLtspiceImport {
    /// Reads only the selected source. It does not write an ASC or TSC file.
    ///
    /// # Errors
    /// Returns file access and parser errors without changing the workspace.
    pub fn read(&self) -> Result<Document, String> {
        ltspice_schematic::read_file(&self.source).map_err(|error| error.to_string())
    }
}

impl State {
    fn pending(
        &mut self,
        token: &str,
        phase: Phase,
        operation: u64,
    ) -> Result<&mut Session, String> {
        self.current(token, phase).and_then(|session| {
            if session.operation == operation {
                Ok(session)
            } else {
                Err("The LTspice import request changed. Its old result was ignored.".into())
            }
        })
    }

    fn current(&mut self, token: &str, phase: Phase) -> Result<&mut Session, String> {
        self.session
            .as_mut()
            .filter(|session| session.info.session == token && session.phase == phase)
            .ok_or_else(|| {
                "The LTspice import session changed or is busy. Open Import again.".into()
            })
    }
}

impl Workspace {
    pub fn configure_ltspice_import(&mut self, path: &Path) {
        self.ltspice.settings = UserSettings::read(path);
    }

    /// Restores only the last accepted filename, as in main's create handler.
    pub fn open_ltspice_import(&mut self) -> LtspiceImportReply {
        let info = LtspiceImportInfo {
            session: format!("ltspice-{}", NEXT_SESSION.fetch_add(1, Ordering::Relaxed)),
            file_name: self
                .ltspice
                .settings
                .get(FILE_SETTING)
                .unwrap_or_default()
                .into(),
        };
        self.ltspice.session = Some(Session {
            info: info.clone(),
            phase: Phase::Idle,
            operation: 0,
        });
        LtspiceImportReply {
            info: Some(info),
            document: None,
        }
    }

    /// # Errors
    /// Refuses a stale session or a pending picker/read.
    pub fn cancel_ltspice_import(&mut self, token: &str) -> Result<LtspiceImportReply, String> {
        self.ltspice.current(token, Phase::Idle)?;
        self.ltspice.session = None;
        Ok(LtspiceImportReply {
            info: None,
            document: None,
        })
    }

    /// # Errors
    /// Refuses a stale or busy session before changing the edit value.
    pub fn prepare_ltspice_browse(
        &mut self,
        token: &str,
        file_name: String,
    ) -> Result<PreparedLtspiceBrowse, String> {
        let session = self.ltspice.current(token, Phase::Idle)?;
        session.info.file_name = file_name;
        session.phase = Phase::Browsing;
        session.operation = NEXT_OPERATION.fetch_add(1, Ordering::Relaxed);
        let operation = session.operation;
        Ok(PreparedLtspiceBrowse {
            session: token.into(),
            operation,
            directory: self
                .ltspice
                .settings
                .get(DIRECTORY_SETTING)
                .map(PathBuf::from),
        })
    }

    /// # Errors
    /// A cancelled picker retains the typed filename. Stale results change nothing.
    pub fn finish_ltspice_browse(
        &mut self,
        prepared: &PreparedLtspiceBrowse,
        selected: Option<&Path>,
    ) -> Result<LtspiceImportReply, String> {
        let session =
            self.ltspice
                .pending(&prepared.session, Phase::Browsing, prepared.operation)?;
        if let Some(path) = selected {
            session.info.file_name = path.to_string_lossy().into_owned();
        }
        session.phase = Phase::Idle;
        Ok(LtspiceImportReply {
            info: Some(session.info.clone()),
            document: None,
        })
    }

    /// # Errors
    /// Missing files cause no setting writes. Accepted paths are remembered before
    /// parsing, including when parsing later fails, as in main's OK handler.
    pub fn prepare_ltspice_import(
        &mut self,
        token: &str,
        file_name: &str,
    ) -> Result<PreparedLtspiceImport, String> {
        let session = self.ltspice.current(token, Phase::Idle)?;
        file_name.clone_into(&mut session.info.file_name);
        let source = PathBuf::from(file_name);
        if !source.is_file() {
            return Err("File not found".into());
        }
        if self
            .ltspice
            .settings
            .path()
            .is_some_and(|settings| super::super::output_path::same_file(&source, settings))
        {
            return Err(
                "The selected file stores application settings and cannot be imported.".into(),
            );
        }
        let session = self.ltspice.current(token, Phase::Idle)?;
        session.phase = Phase::Importing;
        session.operation = NEXT_OPERATION.fetch_add(1, Ordering::Relaxed);
        let operation = session.operation;
        self.ltspice
            .settings
            .set(DIRECTORY_SETTING, &source_directory(&source));
        self.ltspice.settings.set(FILE_SETTING, file_name);
        Ok(PreparedLtspiceImport {
            session: token.into(),
            operation,
            source,
        })
    }

    /// # Errors
    /// Rejects stale and duplicate completions. A parser error leaves every open
    /// circuit intact and lets the same dialog try another file.
    pub fn finish_ltspice_import(
        &mut self,
        prepared: &PreparedLtspiceImport,
        loaded: Result<Document, String>,
    ) -> Result<LtspiceImportReply, String> {
        let session =
            self.ltspice
                .pending(&prepared.session, Phase::Importing, prepared.operation)?;
        session.phase = Phase::Idle;
        let document = loaded?;
        let mut editor = self.fresh_editor();
        editor.sheet = Sheet::holding(document);
        super::super::symbols::warm_catalogue(editor.sheet.document(), &mut editor.symbols);
        editor.projected_symbols =
            super::super::symbols::project_catalogue(editor.sheet.document(), &editor.symbols);
        let unnamed = format!("Noname{}", self.started);
        self.started = self.started.saturating_add(1);
        self.open.push(OpenDocument { editor, unnamed });
        self.active = self.open.len() - 1;
        self.ltspice.session = None;
        Ok(LtspiceImportReply {
            info: None,
            document: Some(self.snapshot()),
        })
    }
}

fn source_directory(source: &Path) -> String {
    let Some(parent) = source
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    else {
        return String::new();
    };
    let mut directory = parent.to_string_lossy().into_owned();
    if !directory.ends_with(['\\', '/']) {
        directory.push(std::path::MAIN_SEPARATOR);
    }
    directory
}

#[cfg(test)]
#[path = "ltspice_tests.rs"]
mod tests;
