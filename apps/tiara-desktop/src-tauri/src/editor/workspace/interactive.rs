//! Workspace ownership and worker handoff for live Interactive calculations.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};

use serde::Serialize;
use tiara_circuit::schematic_document::{Document, ScopeStep};
use tiara_circuit::spice_netlist::{Analysis, Netlist};
use tiara_simulation::analysis_request::AcTransferSettings;
use tiara_simulation::interactive::{Mode, Session};

use super::super::{AnalysisRequest, AnalysisRun, AnalysisStatus, PreparedAnalysis};
use super::{DocumentContext, Workspace};
use crate::ComponentLibrary;

mod finish;
mod impedance;
mod prepare;
mod worker;

static NEXT_JOB: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Default)]
pub(super) struct State {
    epoch: u64,
    mode: Mode,
    live: Option<Live>,
    pending: Option<Pending>,
    notice: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
struct Owner {
    document: String,
    scope: Vec<ScopeStep>,
}

impl Owner {
    fn capture(workspace: &Workspace) -> Self {
        let document = &workspace.open[workspace.active];
        Self {
            document: document.id(),
            scope: document.editor.sheet.scope_path(),
        }
    }
}

#[derive(Debug)]
enum LiveSession {
    Analysis(Box<Session>),
    Meters(Vec<impedance::Reading>),
}

#[derive(Debug)]
struct Live {
    session: LiveSession,
    identity: String,
    owner: Owner,
    context: DocumentContext,
    page: Option<String>,
    width: u8,
    repeat: Option<AnalysisRequest>,
}

#[derive(Debug)]
struct Pending {
    ticket: u64,
    identity: String,
    owner: Owner,
    context: DocumentContext,
    previous: Option<Live>,
    mode: Mode,
    width: u8,
    repeat: Option<AnalysisRequest>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InteractiveStatus {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    impedances: Vec<impedance::Reading>,
    pub owner: String,
    pub epoch: String,
    pub page: Option<String>,
    pub mode: Mode,
    pub running: bool,
    pub busy: bool,
    pub session: Option<String>,
    pub notice: Option<String>,
    pub analysis: AnalysisStatus,
}

#[derive(Debug)]
pub struct InteractiveJob {
    ticket: u64,
    work: Calculation,
}

#[derive(Debug)]
pub struct CompletedInteractive {
    ticket: u64,
    result: Result<Calculated, String>,
}

#[derive(Debug)]
enum Calculation {
    Meters(tiara_simulation::instrument::CircuitId, Box<Document>),
    Live(Box<LiveCalculation>),
    SingleShot(Box<PreparedAnalysis>),
}

#[derive(Debug)]
struct LiveCalculation {
    prior: Option<Session>,
    mode: Mode,
    analysis: Option<Analysis>,
    netlist: Netlist,
    digital: Option<(Document, BTreeMap<String, String>)>,
    frame: Frame,
    once: bool,
}

#[derive(Debug)]
struct Frame {
    id: String,
    mode: Mode,
    width: u8,
    ac: Option<AcTransferSettings>,
}

#[derive(Debug)]
struct Calculated {
    session: Option<LiveSession>,
    run: Option<AnalysisRun>,
}

impl Workspace {
    pub fn stop_interactive(&mut self) {
        self.interactive.epoch = self.interactive.epoch.saturating_add(1);
        self.interactive.live = None;
        self.interactive.pending = None;
        self.interactive.notice = None;
    }

    pub fn select_interactive_mode(&mut self, mode: Mode) -> InteractiveStatus {
        self.reconcile_interactive();
        if self.interactive.mode != mode {
            self.stop_interactive();
            self.interactive.mode = mode;
        }
        self.interactive_status()
    }

    /// Stops sessions whose document or macro scope is no longer active.
    pub fn reconcile_interactive(&mut self) {
        #[cfg(feature = "desktop")]
        self.reconcile_measurement();
        let current = Owner::capture(self);
        let owner = self
            .interactive
            .live
            .as_ref()
            .map(|live| &live.owner)
            .or_else(|| {
                self.interactive
                    .pending
                    .as_ref()
                    .map(|pending| &pending.owner)
            });
        if owner.is_some_and(|owner| *owner != current) {
            self.stop_interactive();
            self.interactive.notice =
                Some("Interactive stopped: the circuit or scope changed".into());
            return;
        }
        let page = self
            .interactive
            .live
            .as_ref()
            .and_then(|live| live.page.as_ref())
            .or_else(|| {
                self.interactive
                    .pending
                    .as_ref()
                    .and_then(|pending| pending.previous.as_ref())
                    .and_then(|live| live.page.as_ref())
            });
        if page.is_some_and(|page| {
            self.open[self.active]
                .editor
                .result_pages
                .by_id(page)
                .is_none()
        }) {
            self.stop_interactive();
            self.interactive.notice =
                Some("Interactive stopped: the result page no longer exists".into());
        }
    }

    pub fn interactive_status(&mut self) -> InteractiveStatus {
        self.reconcile_interactive();
        let editor = &self.open[self.active].editor;
        // Never project a prior measurement onto edited or replaced parts.
        let impedances = match &self.interactive.live {
            Some(Live {
                session: LiveSession::Meters(values),
                context,
                ..
            }) if context.is_current(editor) => values.clone(),
            _ => Vec::new(),
        };
        InteractiveStatus {
            impedances,
            owner: self.open[self.active].editor.interactive_owner(),
            epoch: self.interactive.epoch.to_string(),
            page: self
                .interactive
                .live
                .as_ref()
                .and_then(|live| live.page.clone())
                .or_else(|| {
                    self.interactive
                        .pending
                        .as_ref()
                        .and_then(|pending| pending.previous.as_ref())
                        .and_then(|live| live.page.clone())
                }),
            mode: self.interactive.mode,
            running: self.interactive.live.is_some()
                || self
                    .interactive
                    .pending
                    .as_ref()
                    .is_some_and(|pending| pending.previous.is_some()),
            busy: self.interactive.pending.is_some(),
            session: self
                .interactive
                .live
                .as_ref()
                .map(|live| live.identity.clone())
                .or_else(|| {
                    self.interactive
                        .pending
                        .as_ref()
                        .map(|pending| pending.identity.clone())
                }),
            notice: self.interactive.notice.clone(),
            analysis: self.open[self.active].editor.analysis_status(),
        }
    }

    /// Captures a worker job. Repeated Start never creates another session.
    /// # Errors
    /// Refuses unsupported native data, stored commands and invalid analysis settings.
    pub fn begin_interactive(
        &mut self,
        library: &ComponentLibrary,
        width: u8,
    ) -> Result<Option<InteractiveJob>, String> {
        self.reconcile_interactive();
        if self.interactive.live.is_some() || self.interactive.pending.is_some() {
            return Ok(None);
        }
        self.prepare_interactive_job(self.interactive.mode, None, library, width, false)
            .map(Some)
    }

    /// Captures at most one worker; idle DC, AC and Digital ticks do no work.
    /// # Errors
    /// Reports invalid current circuits and removed session result pages.
    pub fn prepare_interactive_tick(
        &mut self,
        identity: &str,
        library: &ComponentLibrary,
    ) -> Result<Option<InteractiveJob>, String> {
        self.reconcile_interactive();
        if self.interactive.pending.is_some()
            || self
                .interactive
                .live
                .as_ref()
                .is_none_or(|live| live.identity != identity)
        {
            return Ok(None);
        }
        let live = self
            .interactive
            .live
            .take()
            .ok_or("Interactive is not running")?;
        let mode = match &live.session {
            LiveSession::Analysis(session) => session.mode(),
            LiveSession::Meters(_) => Mode::Ac,
        };
        if mode != Mode::Transient && live.context.is_current(&self.open[self.active].editor) {
            self.interactive.live = Some(live);
            return Ok(None);
        }
        let width = live.width;
        let prepared = self.prepare_interactive_job(mode, Some(live), library, width, false);
        if let Err(reason) = &prepared {
            self.stop_interactive();
            self.interactive.notice = Some(format!("Interactive stopped: {reason}"));
        }
        prepared.map(Some)
    }

    /// Prepares the Digital repeat route without starting a live session.
    /// # Errors
    /// Reports invalid registry identities and unsupported circuit data.
    pub fn prepare_interactive_repeat(
        &mut self,
        library: &ComponentLibrary,
        width: u8,
    ) -> Result<Option<InteractiveJob>, String> {
        if self.open[self.active].editor.digital_repeat
            != Some(crate::editor::DigitalRepeat::Interactive)
            || self.open[self.active].editor.series.repeat.is_some()
            || self.open[self.active].editor.spectrum.repeat
        {
            return Ok(None);
        }
        self.stop_interactive();
        self.prepare_interactive_job(Mode::Digital, None, library, width, true)
            .map(Some)
    }
}

impl Workspace {
    fn interactive_command_is_current(&mut self, owner: &str, epoch: &str) -> bool {
        self.reconcile_interactive();
        self.open[self.active].editor.interactive_owner() == owner
            && self.interactive.epoch.to_string() == epoch
    }

    /// Rejects delayed frontend Start after Stop or a source change.
    /// # Errors
    /// Returns the normal circuit or analysis validation error for current requests.
    pub fn begin_interactive_owned(
        &mut self,
        owner: &str,
        epoch: &str,
        library: &ComponentLibrary,
        width: u8,
    ) -> Result<Option<InteractiveJob>, String> {
        if !self.interactive_command_is_current(owner, epoch) {
            return Ok(None);
        }
        self.begin_interactive(library, width)
    }

    pub fn stop_interactive_owned(&mut self, owner: &str, epoch: &str) -> InteractiveStatus {
        if self.interactive_command_is_current(owner, epoch) {
            self.stop_interactive();
        }
        self.interactive_status()
    }

    pub fn select_interactive_mode_owned(
        &mut self,
        owner: &str,
        epoch: &str,
        mode: Mode,
    ) -> InteractiveStatus {
        if self.interactive_command_is_current(owner, epoch) {
            return self.select_interactive_mode(mode);
        }
        self.interactive_status()
    }
}

#[cfg(test)]
mod tests;
