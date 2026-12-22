#![expect(
    clippy::empty_enums,
    reason = "Serde generates empty field enums for fieldless command objects"
)]

//! Owned Analysis Mode settings and its temperature-list child.

use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU64, Ordering};
use tiara_core::analysis_mode::{Mode, Settings, SweepType};
use tiara_core::step_list::{MAXIMUM_VALUES, StepList};

mod validation;
static NEXT_SESSION: AtomicU64 = AtomicU64::new(1);
const HELP_CONTEXT: u32 = 0x43f;

#[derive(Debug, Clone, Default, PartialEq)]
struct Stored {
    settings: Settings,
    temperatures: Vec<f64>,
}

#[derive(Debug)]
struct Session {
    id: String,
    revision: u64,
    draft: Stored,
    list: Option<StepList>,
    list_accepted: bool,
}

#[derive(Debug, Default)]
pub struct AnalysisModeState {
    stored: Stored,
    session: Option<Session>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AnalysisModeInfo {
    pub session: String,
    pub revision: u64,
    pub settings: Settings,
    pub list: Option<Vec<String>>,
    pub help_available: bool,
    pub runtime_notice: &'static str,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ListCommand {
    Add,
    Remove,
    Clear,
    Accept,
    Cancel,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum AnalysisModeAction {
    Open {},
    Accept {
        session: String,
        revision: u64,
        settings: Settings,
    },
    Cancel {
        session: String,
        revision: u64,
    },
    ListOpen {
        session: String,
        revision: u64,
        settings: Settings,
    },
    List {
        session: String,
        revision: u64,
        command: ListCommand,
        edits: Vec<String>,
    },
}

impl AnalysisModeState {
    /// # Errors
    /// Rejects stale ownership, invalid selected-page values, and attempts to
    /// bypass the child modal or its recovered two-row close guard.
    pub fn handle(
        &mut self,
        action: AnalysisModeAction,
        help: bool,
    ) -> Result<Option<AnalysisModeInfo>, String> {
        match action {
            AnalysisModeAction::Open {} => {
                if self.session.is_some() {
                    return Err("Analysis Mode Selection is already open.".into());
                }
                self.session = Some(Session {
                    id: format!(
                        "analysis-mode-{}",
                        NEXT_SESSION.fetch_add(1, Ordering::Relaxed)
                    ),
                    revision: 1,
                    draft: self.stored.clone(),
                    list: None,
                    list_accepted: false,
                });
            }
            AnalysisModeAction::Accept {
                session,
                revision,
                settings,
            } => {
                self.current(&session, revision, false)?;
                let draft = &self
                    .session
                    .as_ref()
                    .ok_or("Analysis Mode Selection is closed.")?
                    .draft;
                let list_accepted = self
                    .session
                    .as_ref()
                    .is_some_and(|session| session.list_accepted);
                let accepted =
                    validation::selected_page(&self.stored, draft, settings, list_accepted)?;
                self.stored = accepted;
                self.session = None;
            }
            AnalysisModeAction::Cancel { session, revision } => {
                self.current(&session, revision, false)?;
                self.session = None;
            }
            AnalysisModeAction::ListOpen {
                session,
                revision,
                settings,
            } => {
                self.current(&session, revision, false)?;
                if settings.mode != Mode::TemperatureStepping
                    || settings.sweep_type != SweepType::List
                {
                    return Err(
                        "Select Temperature stepping and List before opening Set List.".into(),
                    );
                }
                // 01155460 seeds from backing values, not the uncommitted edits.
                // TIARA has no accepted numeric value until its first configuration.
                let start = self
                    .stored
                    .settings
                    .temperature_start
                    .trim()
                    .parse()
                    .unwrap_or(0.0);
                let end = self
                    .stored
                    .settings
                    .temperature_end
                    .trim()
                    .parse()
                    .unwrap_or(0.0);
                let current = self
                    .session
                    .as_mut()
                    .ok_or("Analysis Mode Selection is closed.")?;
                current.list = Some(StepList::new(&current.draft.temperatures, start, end));
                current.draft.settings = settings;
                current.revision += 1;
            }
            AnalysisModeAction::List {
                session,
                revision,
                command,
                edits,
            } => {
                self.current(&session, revision, true)?;
                self.change_list(command, edits)?;
            }
        }
        Ok(self.info(help))
    }

    fn current(&self, id: &str, revision: u64, child: bool) -> Result<(), String> {
        let session = self
            .session
            .as_ref()
            .ok_or("Analysis Mode Selection is closed.")?;
        if session.id != id || session.revision != revision {
            return Err("This Analysis Mode Selection request is no longer current.".into());
        }
        if session.list.is_some() != child {
            return Err("Complete the current temperature-list operation first.".into());
        }
        Ok(())
    }

    fn change_list(&mut self, command: ListCommand, edits: Vec<String>) -> Result<(), String> {
        let session = self
            .session
            .as_mut()
            .ok_or("Analysis Mode Selection is closed.")?;
        let list = session
            .list
            .as_mut()
            .ok_or("The temperature list is closed.")?;
        if edits.len() != list.edits().len() || edits.len() > MAXIMUM_VALUES {
            return Err("The temperature-list rows changed. Use the current grid.".into());
        }
        for (index, edit) in edits.into_iter().enumerate() {
            list.edit(index, edit);
        }
        match command {
            ListCommand::Add => list.add(),
            ListCommand::Remove => {
                let _ = list.remove_last();
            }
            ListCommand::Clear => list.clear(),
            ListCommand::Accept | ListCommand::Cancel => {
                if !list.can_close() {
                    return Err(
                        "Keep at least two rows before closing the temperature list.".into(),
                    );
                }
                if matches!(command, ListCommand::Accept) {
                    list.commit();
                    if list.values().iter().any(|value| !value.is_finite()) {
                        return Err("The temperature list contains a nonfinite value.".into());
                    }
                    // Preserve the recovered pre-dialog count write; parent OK
                    // derives its accepted count from the newly staged list.
                    let count = if session.list_accepted {
                        session.draft.temperatures.len().to_string()
                    } else {
                        self.stored
                            .settings
                            .temperature_cases
                            .trim()
                            .parse::<i16>()
                            .unwrap_or(0)
                            .to_string()
                    };
                    session.draft.settings.temperature_cases = count;
                    session.draft.temperatures = list.values().to_vec();
                    session.list_accepted = true;
                }
                session.list = None;
            }
        }
        session.revision += 1;
        Ok(())
    }

    /// # Errors
    /// Rejects stale parent requests while the list child owns the dialog.
    pub fn help_context(&self, session: &str, revision: u64) -> Result<u32, String> {
        self.current(session, revision, false)?;
        Ok(HELP_CONTEXT)
    }

    fn info(&self, help: bool) -> Option<AnalysisModeInfo> {
        let session = self.session.as_ref()?;
        Some(AnalysisModeInfo {
            session: session.id.clone(),
            revision: session.revision,
            settings: session.draft.settings.clone(),
            list: session.list.as_ref().map(|list| list.edits().to_vec()),
            help_available: help,
            runtime_notice: "Mode settings are retained for this application session. Multiple-case analysis is not available yet.",
        })
    }
}

#[cfg(test)]
mod tests;
