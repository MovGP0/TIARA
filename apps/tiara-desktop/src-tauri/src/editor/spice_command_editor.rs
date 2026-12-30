use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};
use tiara_circuit::schematic_document::{Id, Point, SpiceTextAction};
use tiara_circuit::schematic_file::Error::NativeSpiceCommandsUnsupported;
use tiara_circuit::spice_commands::{
    CommandRow, SYNTAX_HINTS, parse_directives, rows_from_commands, validate_directives,
};
use tiara_simulation::analysis_request::spice_transient_request;

use super::{
    Editor, Snapshot, Workspace, analysis::PreparedSpiceExecution, context::DocumentContext,
};

static NEXT_SESSION: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpiceCommandInfo {
    pub session: String,
    pub rows: Vec<CommandRow>,
    pub temporary: bool,
    pub native_annotation: Option<&'static str>,
    pub syntax_hints: &'static [(&'static str, &'static str)],
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum SpiceCommandAction {
    Accept { rows: Vec<CommandRow> },
    Place { rows: Vec<CommandRow> },
    Check { rows: Vec<CommandRow> },
    Cancel,
}

#[derive(Debug)]
pub(super) struct Session {
    token: String,
    context: DocumentContext,
    attached: Option<Id>,
    at: Point,
}

impl Session {
    fn validate_source(&self, editor: &Editor) -> Result<(), String> {
        if self.context.is_current(editor) {
            Ok(())
        } else {
            Err("The circuit or scope changed. Close and reopen the SPICE Command Editor.".into())
        }
    }
}

impl Editor {
    /// Captures the active sheet and last SPICE command note at entry.
    ///
    /// # Errors
    /// Refuses a stale owner or ambiguous native command text.
    pub fn open_spice_commands(
        &mut self,
        owner: &str,
        at: Point,
    ) -> Result<SpiceCommandInfo, String> {
        if owner != self.interactive_owner() {
            return Err(
                "The circuit or scope changed. Open the SPICE Command Editor again.".into(),
            );
        }
        let token = format!(
            "spice-commands-{}",
            NEXT_SESSION.fetch_add(1, Ordering::Relaxed)
        );
        let document = self.sheet.document();
        let rows = if self.native_file {
            let note = tiara_circuit::schematic_file::spice_command_text(document)?;
            let lines = note
                .unwrap_or_default()
                .lines()
                .map(str::to_owned)
                .collect::<Vec<_>>();
            rows_from_commands(&lines)
        } else {
            rows_from_commands(document.spice_commands())
        };
        let info = SpiceCommandInfo {
            session: token.clone(),
            rows,
            temporary: self.native_file,
            native_annotation: (self.native_file && self.sheet.supports_native_spice_note()).then(
                || {
                    if document.last_spice_command_text().is_some() {
                        "update"
                    } else {
                        "add"
                    }
                },
            ),
            syntax_hints: &SYNTAX_HINTS,
        };
        self.spice_command_session = Some(Session {
            token,
            context: DocumentContext::capture(self),
            attached: document.last_spice_command_text(),
            at,
        });
        Ok(info)
    }

    fn change_spice_commands(
        &mut self,
        token: &str,
        action: SpiceCommandAction,
    ) -> Result<Option<Snapshot>, String> {
        let session = self.spice_command_session(token)?;
        let (rows, edit) = match action {
            SpiceCommandAction::Cancel => {
                self.spice_command_session = None;
                return Ok(None);
            }
            SpiceCommandAction::Accept { rows } => (rows, Some(SpiceTextAction::Accept)),
            SpiceCommandAction::Place { rows } => {
                (rows, Some(SpiceTextAction::Place { at: session.at }))
            }
            SpiceCommandAction::Check { rows } => (rows, None),
        };
        session.validate_source(self)?;
        let Some(edit) = edit else {
            validate_directives(&rows)?;
            return Ok(None);
        };
        let changed = self.store_spice_commands(&rows, session.attached, edit)?;
        Ok(changed.then(|| self.snapshot()))
    }

    fn spice_command_session(&self, token: &str) -> Result<&Session, String> {
        self.spice_command_session
            .as_ref()
            .filter(|session| session.token == token)
            .ok_or_else(|| "This SPICE Command Editor session is no longer active.".into())
    }

    fn store_spice_commands(
        &mut self,
        rows: &[CommandRow],
        attached: Option<Id>,
        edit: SpiceTextAction,
    ) -> Result<bool, String> {
        let changed = if self.native_file {
            if !self.sheet.supports_native_spice_note() {
                return Err(NativeSpiceCommandsUnsupported.to_string());
            }
            self.sheet.write_native_spice_note(rows, edit)?
        } else {
            self.sheet
                .edit_spice_commands(rows, attached, edit)
                .map_err(|error| error.to_string())?
                .changed
        };
        self.spice_command_session = None;
        if changed {
            self.refresh_automatic_rules();
        }
        Ok(changed)
    }

    fn accept_spice_execution(
        &mut self,
        token: &str,
        rows: &[CommandRow],
    ) -> Result<PreparedSpiceExecution, String> {
        let session = self.spice_command_session(token)?;
        session.validate_source(self)?;
        let directives = parse_directives(rows)?;
        let transient = directives
            .transient
            .map(spice_transient_request)
            .transpose()?;
        if self.native_file {
            self.spice_command_session = None;
        } else {
            self.store_spice_commands(rows, session.attached, SpiceTextAction::Accept)?;
        }
        Ok(self.prepare_spice_execution(directives, transient))
    }
}

impl Workspace {
    /// Applies changes only to the editor that still owns the captured token.
    ///
    /// # Errors
    /// Returns a stale-session or document mutation error without changing the sheet.
    pub fn change_spice_commands(
        &mut self,
        token: &str,
        action: SpiceCommandAction,
    ) -> Result<Option<Snapshot>, String> {
        let snapshot = self.active_mut().change_spice_commands(token, action)?;
        Ok(snapshot.map(|snapshot| self.decorate(snapshot)))
    }

    /// Validates and accepts the editor draft before capturing its solver jobs.
    ///
    /// # Errors
    /// Refuses stale sessions, invalid rows, or an invalid attachment.
    pub fn accept_spice_execution(
        &mut self,
        token: &str,
        rows: &[CommandRow],
    ) -> Result<PreparedSpiceExecution, String> {
        let prepared = self.active_mut().accept_spice_execution(token, rows)?;
        if prepared.has_prepared_analysis() {
            self.stop_interactive();
        }
        Ok(prepared)
    }
}

#[cfg(test)]
#[path = "spice_command_editor_tests.rs"]
mod tests;
