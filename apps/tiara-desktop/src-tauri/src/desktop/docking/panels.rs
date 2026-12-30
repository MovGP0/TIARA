//! Separate windows project the host's PCB and artwork sessions. Only their
//! single-use view channel is shared with the detached page.
use super::{MAIN, PREFIX, WRONG_PANE};
use crate::desktop::{gerber, pcb_design};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard};
use tauri::{Emitter, Manager, Runtime, WebviewWindow, Window};

pub(super) fn is_panel(id: &str) -> bool {
    matches!(id, "pcb" | "gerber")
}

pub(super) fn check_owner<R: Runtime>(
    window: &WebviewWindow<R>,
    id: &str,
    session: Option<&str>,
) -> Result<String, String> {
    let owner = session.ok_or("Missing panel session.")?;
    match id {
        "pcb" => {
            window
                .state::<pcb_design::Store>()
                .check_dock_session(owner)?;
            Ok("PCB Design".into())
        }
        "gerber" => {
            window.state::<gerber::Store>().check_dock_session(owner)?;
            Ok("Gerber Viewer".into())
        }
        _ => Err(WRONG_PANE.into()),
    }
}

struct Panel {
    channel: String,
    session: String,
    ready: bool,
    lifetime: Arc<()>,
}

#[derive(Default)]
pub struct PanelWindows(Mutex<BTreeMap<String, Panel>>);

impl PanelWindows {
    fn lock(&self) -> Result<MutexGuard<'_, BTreeMap<String, Panel>>, String> {
        self.0
            .lock()
            .map_err(|_| "Cannot access detached panel windows.".into())
    }

    pub(super) fn reserve(
        &self,
        id: &str,
        channel: Option<&str>,
        session: Option<&str>,
    ) -> Result<(), String> {
        let mut panels = self.lock()?;
        if panels.contains_key(id) {
            return Err("The detached panel is already opening.".into());
        }
        panels.insert(
            id.into(),
            Panel {
                channel: channel.ok_or(WRONG_PANE)?.into(),
                session: session.ok_or(WRONG_PANE)?.into(),
                ready: false,
                lifetime: Arc::new(()),
            },
        );
        drop(panels);
        Ok(())
    }

    pub(super) fn check(
        &self,
        id: &str,
        channel: Option<&str>,
        session: Option<&str>,
    ) -> Result<(), String> {
        let panels = self.lock()?;
        if panels.get(id).is_some_and(|p| {
            Some(p.channel.as_str()) == channel && Some(p.session.as_str()) == session
        }) {
            Ok(())
        } else {
            Err(WRONG_PANE.into())
        }
    }

    pub(super) fn remove(&self, id: &str) {
        if let Ok(mut panels) = self.lock() {
            panels.remove(id);
        }
    }
}

// Until the page has acknowledged its close listener the host still owns all
// view state. A failed startup must not leave an undismissable window.
pub(super) fn request_return<R: Runtime>(window: &Window<R>, id: &str) -> bool {
    let ready = window
        .state::<PanelWindows>()
        .lock()
        .is_ok_and(|panels| panels.get(id).is_some_and(|p| p.ready));
    ready
        && window
            .emit_to(window.label(), "tiara:dock-close", id)
            .is_ok()
}

pub(super) fn done<R: Runtime>(
    window: &WebviewWindow<R>,
    id: &str,
    channel: Option<&str>,
    ready: bool,
) -> Result<(), String> {
    if window.label() == MAIN {
        if ready || channel.is_some() {
            return Err(WRONG_PANE.into());
        }
        if let Some(view) = window.get_webview_window(&format!("{PREFIX}{id}"))
            && !request_return(&view.as_ref().window(), id)
        {
            view.destroy().map_err(|why| why.to_string())?;
        }
        return Ok(());
    }

    let state = window.state::<PanelWindows>();
    let panels = state.lock()?;
    let panel = panels
        .get(id)
        .filter(|p| Some(p.channel.as_str()) == channel)
        .ok_or(WRONG_PANE)?;
    if ready {
        // Never hold the window registry while consulting a native session.
        let session = panel.session.clone();
        let lifetime = Arc::downgrade(&panel.lifetime);
        drop(panels);
        if id == "pcb" {
            window
                .state::<pcb_design::Store>()
                .attach_panel(&session, lifetime)?;
        } else {
            check_owner(window, id, Some(&session))?;
        }
        state
            .lock()?
            .get_mut(id)
            .filter(|p| Some(p.channel.as_str()) == channel && p.session == session)
            .ok_or(WRONG_PANE)?
            .ready = true;
        return Ok(());
    }
    drop(panels);
    // Child completion follows a successful handoff, even if the underlying
    // session was closed while the host was waiting for the final view.
    window.destroy().map_err(|why| why.to_string())
}
