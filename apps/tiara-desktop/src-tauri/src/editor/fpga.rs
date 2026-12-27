//! FPGA exports use the active schematic and a native destination picker.
use super::{Workspace, context::DocumentContext};
use crate::AnalysisOptionsState;
use serde::{Deserialize, Serialize};
use std::{
    path::PathBuf,
    sync::{
        Mutex,
        atomic::{AtomicU64, Ordering},
    },
};
use tauri::State;
use tiara_core::{fpga_constraints::ConstraintTarget, fpga_project as design};

mod files;
mod tools;
mod vendor;
use vendor::Command;

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Target {
    Ucf,
    Xdc,
    Qsf,
}

impl Target {
    const fn format(self) -> ConstraintTarget {
        match self {
            Self::Ucf => ConstraintTarget::XilinxUcf,
            Self::Xdc => ConstraintTarget::XilinxXdc,
            Self::Qsf => ConstraintTarget::IntelQsf,
        }
    }
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum Action {
    Open {
        command: Option<Command>,
    },
    Cancel {
        session: String,
    },
    Save {
        session: String,
        entity: String,
        locations: Vec<String>,
        target: Target,
    },
}

#[derive(Serialize)]
pub struct Port {
    name: String,
    input: bool,
}

#[derive(Serialize)]
#[serde(untagged)]
pub enum Reply {
    Open {
        session: String,
        ports: Vec<Port>,
        tools: Vec<tools::Tool>,
        #[serde(skip_serializing_if = "Option::is_none")]
        command: Option<Command>,
    },
    Export(vendor::Outputs),
    Saved {
        vhdl: PathBuf,
        constraints: PathBuf,
    },
}

struct Session {
    token: String,
    source: DocumentContext,
    command: Option<Command>,
}

#[derive(Default)]
pub struct Store {
    current: Mutex<Option<Session>>,
    picker: tauri::async_runtime::Mutex<()>,
    #[cfg(all(test, feature = "ipc-tests"))]
    saves: Mutex<vendor::TestDialogs>,
    #[cfg(all(test, feature = "ipc-tests"))]
    folder: Mutex<Option<PathBuf>>,
}

#[cfg(not(all(test, feature = "ipc-tests")))]
async fn select_folder(_: &Store) -> Option<PathBuf> {
    rfd::AsyncFileDialog::new()
        .set_title("Choose a folder for the VHDL and pin constraints")
        .pick_folder()
        .await
        .map(|folder| folder.path().to_owned())
}

#[cfg(all(test, feature = "ipc-tests"))]
#[allow(
    clippy::unused_async,
    reason = "The test picker matches the native picker"
)]
async fn select_folder(store: &Store) -> Option<PathBuf> {
    store.folder.lock().ok()?.clone()
}

impl Store {
    fn session(&self) -> Result<std::sync::MutexGuard<'_, Option<Session>>, String> {
        self.current
            .lock()
            .map_err(|_| "The FPGA session lock failed.".into())
    }
}

const STALE: &str =
    "The schematic or FPGA session changed. Close and reopen the FPGA export dialog.";
const DISABLED: &str = "Enable Generate synthesizable code in Analysis Options → Digital Simulation before creating FPGA files.";

struct Context<'a> {
    options: &'a Mutex<AnalysisOptionsState>,
    workspace: &'a Mutex<Workspace>,
    store: &'a Store,
}

impl Context<'_> {
    fn locked<T>(
        &self,
        action: impl FnOnce(
            &AnalysisOptionsState,
            &Workspace,
            &mut Option<Session>,
        ) -> Result<T, String>,
    ) -> Result<T, String> {
        // Match Analysis Options' lock order, including during publication.
        let settings = self
            .options
            .lock()
            .map_err(|_| "The Analysis Options lock failed.")?;
        let documents = self
            .workspace
            .lock()
            .map_err(|_| "The document lock failed.")?;
        let mut current = self.store.session()?;
        action(&settings, &documents, &mut current)
    }

    fn open(&self, command: Option<Command>) -> Result<Reply, String> {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let (session, ports) = self.locked(|settings, documents, current| {
            let source = DocumentContext::capture(documents.active());
            let ports = if let Some(command) = command {
                vendor::preflight(source.document(), settings)?;
                design::ports_for(source.document(), command.target().format())?
            } else {
                if !settings.synthesis_enabled() {
                    return Err(DISABLED.into());
                }
                design::ports(source.document())?
            };
            let token = format!("fpga-{}", NEXT.fetch_add(1, Ordering::Relaxed));
            *current = Some(Session {
                token: token.clone(),
                source,
                command,
            });
            Ok((token, ports))
        })?;
        Ok(Reply::Open {
            session,
            command,
            tools: tools::discover(),
            ports: ports
                .into_iter()
                .map(|p| Port {
                    name: p.name,
                    input: p.input,
                })
                .collect(),
        })
    }

    fn with_session<T>(
        &self,
        token: &str,
        action: impl FnOnce(&Workspace, &Session) -> Result<T, String>,
    ) -> Result<T, String> {
        self.locked(|settings, documents, current| {
            let session = current
                .as_ref()
                .filter(|s| s.token == token && s.source.is_current(documents.active()))
                .ok_or(STALE)?;
            if session.command.is_some() {
                vendor::preflight(session.source.document(), settings)?;
            } else if !settings.synthesis_enabled() {
                return Err(DISABLED.into());
            }
            action(documents, session)
        })
    }

    fn close(&self, token: &str) -> Result<(), String> {
        self.store.session()?.take_if(|s| s.token == token);
        Ok(())
    }

    async fn save(
        &self,
        token: &str,
        entity: &str,
        locations: &[String],
        target: Target,
    ) -> Result<Option<Reply>, String> {
        let _picker = self
            .store
            .picker
            .try_lock()
            .map_err(|_| "An FPGA save dialog is already open.")?;
        let format = target.format();
        let (command, project) = self.with_session(token, |_, session| {
            if session.command.is_some_and(|c| c.target() != target) {
                return Err("The constraint format does not match the selected FPGA tool.".into());
            }
            let project = design::generate(session.source.document(), format, entity, locations)?;
            Ok((session.command, project))
        })?;
        files::check_stem(entity)?;
        let reply = if let Some(command) = command {
            vendor::export(self, token, command, entity, &project).await?
        } else {
            let Some(folder) = select_folder(self.store).await else {
                return Ok(None);
            };
            let pair = files::Pair::stage(&folder, entity, format, &project)?;
            Some(self.with_session(token, |documents, _| pair.publish(documents))?)
        };
        if reply.is_some() {
            self.close(token)?;
        }
        Ok(reply)
    }
}

#[tauri::command]
pub async fn fpga_project(
    workspace: State<'_, Mutex<Workspace>>,
    options: State<'_, Mutex<AnalysisOptionsState>>,
    store: State<'_, Store>,
    action: Action,
) -> Result<Option<Reply>, String> {
    let context = Context {
        workspace: &workspace,
        options: &options,
        store: &store,
    };
    match action {
        Action::Open { command } => context.open(command).map(Some),
        Action::Cancel { session } => {
            context.close(&session)?;
            Ok(None)
        }
        Action::Save {
            session,
            entity,
            locations,
            target,
        } => context.save(&session, &entity, &locations, target).await,
    }
}

#[cfg(all(test, feature = "ipc-tests"))]
mod tests;
