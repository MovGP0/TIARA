//! PCB design runs outside the schematic lock. The webview sends editing
//! intents and opaque session revisions, never a layout or a filesystem path.
use super::{ExitPending, Workspace, parts, with_workspace};
use crate::editor::BoardSource;
use history::Design;
use parts::pcb_footprints::{Assignment, Choice};
use recovery::Source;
use serde::{Deserialize, Serialize};
use settings::{Setup, Template};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::{
        Mutex, MutexGuard,
        atomic::{AtomicU64, Ordering},
    },
};
use tauri::Manager;
use tiara_circuit::pcb::Board;
use tiara_core::pcb_design::{Edit, Layout, Point};

mod annotation;
mod history;
mod project;
mod recovery;
mod settings;
#[cfg(all(test, feature = "ipc-tests"))]
mod tests;
mod topola;
mod workflow;

pub struct Store(pub(super) Mutex<Option<Session>>, PathBuf);

impl Store {
    pub(super) const fn new(path: PathBuf) -> Self {
        Self(Mutex::new(None), path)
    }

    fn lock(&self) -> Result<MutexGuard<'_, Option<Session>>, String> {
        self.0
            .lock()
            .map_err(|_| "The PCB design lock failed.".into())
    }

    pub(super) fn check_dock_session(&self, session: &str) -> Result<(), String> {
        if self
            .lock()?
            .as_ref()
            .is_some_and(|board| board.id == session)
        {
            Ok(())
        } else {
            Err("The PCB session changed. Retry from the current board.".into())
        }
    }

    pub(super) fn attach_panel(
        &self,
        session: &str,
        window: std::sync::Weak<()>,
    ) -> Result<(), String> {
        let mut slot = self.lock()?;
        let board = slot
            .as_mut()
            .filter(|s| s.id == session)
            .ok_or("The PCB session changed. Retry from the current board.")?;
        if let Source::Linked { source, .. } = &mut board.source {
            source.detached = window;
        }
        drop(slot);
        Ok(())
    }

    pub(super) fn autosave_board(&self) -> Result<Option<(PathBuf, Vec<u8>)>, String> {
        let session = self.lock()?;
        session.as_ref().map_or(Ok(None), Session::autosave)
    }

    pub(super) fn recover_board(
        &self,
        source: &Path,
        bytes: &[u8],
        workspace: &Mutex<Workspace>,
        owner: &str,
    ) -> Result<View, String> {
        let mut slot = self.lock()?;
        if slot.is_some() {
            return Err("Close PCB Design before recovering a board.".into());
        }
        let session = Session::recovered(source, bytes)?;
        let view = session.view(Some(
            "Recovered a separate board copy. Use Save As to keep it. Reopen it from the original schematic to check assignments.".into(),
        ));
        let mut ws = workspace.lock().map_err(|_| "The document lock failed.")?;
        if ws.active().interactive_owner() != owner {
            return Err("The active schematic changed. Restart PCB recovery.".into());
        }
        if ws.interactive_status().busy {
            return Err("Finish the current analysis before recovering a PCB.".into());
        }
        ws.stop_interactive();
        *slot = Some(session);
        drop(ws);
        drop(slot);
        Ok(view)
    }
}

pub(super) struct Session {
    id: String,
    revision: u32,
    source: Source,
    projects: Vec<project::Candidate>,
    footprints: BTreeMap<String, Assignment>,
    setup: Setup,
    template: Option<Template>,
    forward: Option<annotation::Preview>,
    design: Option<Design>,
}

#[derive(Deserialize)]
pub struct Request {
    session: Option<String>,
    revision: Option<u32>,
    #[serde(flatten)]
    action: Action,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
enum Action {
    Open {
        owner: String,
    },
    Browse,
    Footprint {
        name: String,
    },
    SelectFootprint {
        name: String,
        id: usize,
    },
    OpenProject,
    PreviewForward {
        project: usize,
    },
    ApplyForward,
    DiscardForward,
    BackAnnotate {
        changes: BTreeMap<String, String>,
    },
    Start {
        project: Option<usize>,
        #[serde(flatten)]
        setup: Setup,
    },
    Edit {
        edit: Edit,
    },
    Undo,
    Redo,
    Save,
    SaveAs,
    SaveTemplate,
    Topola {
        layer: tiara_core::pcb_design::Layer,
        nets: Vec<String>,
    },
    PreviewRoutes {
        layer: tiara_core::pcb_design::Layer,
        nets: Vec<String>,
    },
    AcceptRoutes {
        nets: Vec<String>,
    },
    DiscardRoutes,
    Export,
    Close,
}

#[derive(Serialize)]
struct PackageStatus {
    name: String,
    ready: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    source: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    issue: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    choices: Vec<Choice>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
#[expect(
    clippy::struct_excessive_bools,
    reason = "Independent IPC flags for file status, undo, redo and optional router availability"
)]
pub struct View {
    session: String,
    revision: u32,
    name: String,
    projects: Vec<project::Candidate>,
    footprints: Vec<PackageStatus>,
    setup: Setup,
    template: Option<Template>,
    layout: Option<Layout>,
    topola_available: bool,
    proposal: Option<topola::Proposal>,
    forward: Option<annotation::Summary>,
    can_back_annotate: bool,
    diagnostics: Vec<tiara_core::pcb_design::DrcIssue>,
    issues: Vec<String>,
    dirty: bool,
    can_undo: bool,
    can_redo: bool,
    message: Option<String>,
}

impl Request {
    fn current<'a>(&self, slot: &'a mut Option<Session>) -> Result<&'a mut Session, String> {
        let active = slot.as_mut().ok_or("Open PCB Design first.")?;
        if self.session.as_deref() != Some(&active.id) || self.revision != Some(active.revision) {
            return Err("The PCB session changed. Retry from the current board.".into());
        }
        Ok(active)
    }

    fn picker(&self, store: &Store) -> Result<Option<Picker>, String> {
        if matches!(self.action, Action::Open { .. }) {
            return Ok(None);
        }
        let mut slot = store.lock()?;
        let current = self.current(&mut slot)?;
        let stem = || current.source.suggested_name();
        if current.forward.is_some()
            && !matches!(
                self.action,
                Action::ApplyForward | Action::DiscardForward | Action::Close
            )
        {
            return Err("Apply or discard the schematic changes first.".into());
        }
        if current
            .design
            .as_ref()
            .is_some_and(|design| design.proposal.is_some())
            && !matches!(
                self.action,
                Action::AcceptRoutes { .. } | Action::DiscardRoutes | Action::Close
            )
        {
            return Err("Apply or discard the routing preview first.".into());
        }
        let picker = match (&self.action, &current.design) {
            (
                Action::Topola { .. }
                | Action::PreviewRoutes { .. }
                | Action::AcceptRoutes { .. }
                | Action::DiscardRoutes
                | Action::Edit { .. }
                | Action::Undo
                | Action::Redo,
                Some(_),
            )
            | (Action::Close, _)
            | (
                Action::PreviewForward { .. }
                | Action::ApplyForward
                | Action::DiscardForward
                | Action::Start { .. },
                None,
            ) => None,
            (Action::BackAnnotate { .. }, Some(_)) if current.can_back_annotate() => {
                Some(Picker::Save(
                    "Export reference changes and new board",
                    "ban",
                    format!("{}-renamed", stem()),
                ))
            }
            (Action::Browse, None) => Some(Picker::Template),
            (Action::SelectFootprint { name, .. }, None)
                if current.footprints.contains_key(name) =>
            {
                None
            }
            (Action::Footprint { name }, None) if current.footprints.contains_key(name) => {
                Some(Picker::Open("Select assigned KiCad footprint", "kicad_mod"))
            }
            (Action::OpenProject, None) => {
                Some(Picker::Open("Open TIARA PCB project", project::EXTENSION))
            }
            (Action::Save, Some(design)) if design.saved.is_some() => None,
            (Action::Save | Action::SaveAs, Some(_)) => Some(Picker::Save(
                "Save TIARA PCB project",
                project::EXTENSION,
                stem(),
            )),
            (Action::SaveTemplate, Some(_)) => Some(Picker::Save(
                "Save TIARA board template",
                settings::TEMPLATE,
                stem(),
            )),
            (Action::Export, Some(_)) => Some(Picker::Save(
                "Export KiCad electrical layout",
                "kicad_pcb",
                stem(),
            )),
            _ => return Err("This command is unavailable at the current PCB design step.".into()),
        };
        drop(slot);
        Ok(picker)
    }
}

enum Picker {
    Template,
    Open(&'static str, &'static str),
    Save(&'static str, &'static str, String),
}

impl Picker {
    async fn choose<R: tauri::Runtime>(self, window: &tauri::Window<R>) -> Option<PathBuf> {
        #[cfg(all(test, feature = "ipc-tests"))]
        if let Some(paths) = window.try_state::<tests::Paths>() {
            return paths.choose(&self);
        }
        let dialog = rfd::AsyncFileDialog::new().set_parent(window);
        let file = match self {
            Self::Template => {
                dialog
                    .set_title("Select a board template")
                    .add_filter(
                        "TIARA board template or TPC outline",
                        &[settings::TEMPLATE, "tpc"],
                    )
                    .pick_file()
                    .await
            }
            Self::Open(title, extension) => {
                dialog
                    .set_title(title)
                    .add_filter(title, &[extension])
                    .pick_file()
                    .await
            }
            Self::Save(title, extension, stem) => {
                dialog
                    .set_title(title)
                    .add_filter(title, &[extension])
                    .set_file_name(format!("{stem}.{extension}"))
                    .save_file()
                    .await
            }
        };
        file.map(|file| file.path().to_owned())
    }
}

#[tauri::command]
pub async fn pcb_design<R: tauri::Runtime>(
    window: tauri::Window<R>,
    action: Request,
) -> Result<Option<View>, String> {
    let picker = action.picker(&window.state::<Store>())?;
    let path = if let Some(dialog) = picker {
        let Some(path) = dialog.choose(&window).await else {
            let store = window.state::<Store>();
            let mut slot = store.lock()?;
            return Ok(Some(action.current(&mut slot)?.view(None)));
        };
        Some(path)
    } else {
        None
    };
    tauri::async_runtime::spawn_blocking(move || dispatch(&window, action, path))
        .await
        .map_err(|why| format!("PCB design worker failed: {why}"))?
}

fn dispatch<R: tauri::Runtime>(
    window: &tauri::Window<R>,
    request: Request,
    path: Option<PathBuf>,
) -> Result<Option<View>, String> {
    if matches!(
        request.action,
        Action::Topola { .. } | Action::PreviewRoutes { .. }
    ) {
        return topola::preview(window, &request).map(Some);
    }
    let store = window.state::<Store>();
    let state = window.state::<Mutex<Workspace>>();
    let mut slot = store.lock()?;
    if let Action::Open { owner } = &request.action {
        if slot.is_some() {
            return Err("Close the current PCB project first.".into());
        }
        if window.state::<ExitPending>().0.load(Ordering::Acquire) {
            return Err("Complete the application close question first.".into());
        }
        let source = with_workspace(&state, |ws| {
            let source = ws.prepare_pcb(owner)?;
            if ws.interactive_status().busy {
                return Err("Finish the current analysis before opening PCB Design.".into());
            }
            ws.stop_interactive();
            Ok(source)
        })?;
        let session = Session::new(source, &store.1, &window.state::<parts::Store>())?;
        with_workspace(&state, |ws| session.source.check_owner(ws))?;
        let view = session.view(None);
        *slot = Some(session);
        return Ok(Some(view));
    }
    let session = request.current(&mut slot)?;
    if matches!(request.action, Action::Close) {
        *slot = None;
        return Ok(None);
    }
    // Let users dismiss pending previews and rescue unsaved work after the
    // linked sheet changes. Save As rechecks ownership at the write boundary.
    if !matches!(
        request.action,
        Action::DiscardForward | Action::DiscardRoutes | Action::SaveAs
    ) {
        with_workspace(&state, |ws| session.source.check_owner(ws)).map_err(|why| {
            if session.design.is_some() {
                format!("{why} Use Save as to keep this board in a new file.")
            } else {
                why
            }
        })?;
    }
    let message = session.process(request.action, path, &store.1, &state)?;
    session.revision = session.revision.wrapping_add(1);
    let view = session.view(message);
    drop(slot);
    Ok(Some(view))
}
