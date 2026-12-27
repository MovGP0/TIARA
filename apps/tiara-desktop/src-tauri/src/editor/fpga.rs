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

#[derive(Clone, Copy, Deserialize, Serialize)]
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
    Open,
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
    },
    Saved {
        vhdl: PathBuf,
        constraints: PathBuf,
    },
}

struct Session {
    token: String,
    source: DocumentContext,
}

#[derive(Default)]
pub struct Store {
    current: Mutex<Option<Session>>,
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
    "The schematic or FPGA session changed. Close and reopen Create VHD & UCF File.";
const DISABLED: &str = "Enable Generate synthesizable code in Analysis Options → Digital Simulation before creating FPGA files.";

fn with_source<T>(
    options: &Mutex<AnalysisOptionsState>,
    workspace: &Mutex<Workspace>,
    store: &Store,
    action: impl FnOnce(&Workspace, &mut Option<Session>) -> Result<T, String>,
) -> Result<T, String> {
    // Match Analysis Options' lock order, including during final publication.
    let settings = options
        .lock()
        .map_err(|_| "The Analysis Options lock failed.")?;
    if !settings.synthesis_enabled() {
        return Err(DISABLED.into());
    }
    let documents = workspace.lock().map_err(|_| "The document lock failed.")?;
    let mut current = store.session()?;
    let result = action(&documents, &mut current);
    // The committed setting must stay enabled through publication of both files.
    drop((current, documents, settings));
    result
}

fn current_source<'a>(
    workspace: &Workspace,
    current: Option<&'a Session>,
    token: &str,
) -> Result<&'a DocumentContext, String> {
    current
        .filter(|s| s.token == token && s.source.is_current(workspace.active()))
        .map(|s| &s.source)
        .ok_or_else(|| STALE.into())
}

#[tauri::command]
pub async fn fpga_project(
    workspace: State<'_, Mutex<Workspace>>,
    options: State<'_, Mutex<AnalysisOptionsState>>,
    store: State<'_, Store>,
    action: Action,
) -> Result<Option<Reply>, String> {
    match action {
        Action::Open => {
            static NEXT: AtomicU64 = AtomicU64::new(1);
            let (session, ports) =
                with_source(&options, &workspace, &store, |documents, current| {
                    let source = DocumentContext::capture(documents.active());
                    let ports = design::ports(source.document())?
                        .into_iter()
                        .map(|p| Port {
                            name: p.name,
                            input: p.input,
                        })
                        .collect();
                    let token = format!("fpga-{}", NEXT.fetch_add(1, Ordering::Relaxed));
                    *current = Some(Session {
                        token: token.clone(),
                        source,
                    });
                    Ok((token, ports))
                })?;
            Ok(Some(Reply::Open {
                session,
                ports,
                tools: tools::discover(),
            }))
        }
        Action::Cancel { session } => {
            store.session()?.take_if(|s| s.token == session);
            Ok(None)
        }
        Action::Save {
            session,
            entity,
            locations,
            target,
        } => {
            let format = target.format();
            let project = with_source(&options, &workspace, &store, |documents, current| {
                let source = current_source(documents, current.as_ref(), &session)?;
                design::generate(source.document(), format, &entity, &locations)
            })?;
            files::check_stem(&entity)?;
            let Some(folder) = select_folder(&store).await else {
                return Ok(None);
            };
            let pair = files::Pair::stage(&folder, &entity, format, &project)?;
            with_source(&options, &workspace, &store, |documents, current| {
                current_source(documents, current.as_ref(), &session)?;
                let saved = pair.publish(documents)?;
                *current = None;
                Ok(Some(saved))
            })
        }
    }
}

#[cfg(all(test, feature = "ipc-tests"))]
mod tests;
