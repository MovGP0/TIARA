//! The global parameter grid, bound to the current schematic and scope.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};
use tiara_circuit::global_parameters::{
    Evaluator, GlobalParameterRow, RuntimeParameterObject, evaluate_parameter_expressions,
    validate_global_parameter_rows,
};
use tiara_circuit::schematic_document::{Id, ParameterTextAction, Point};

use super::{Editor, Snapshot, Workspace, context::DocumentContext};

static NEXT_SESSION: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ParameterDraftRow {
    pub id: String,
    pub name: String,
    pub value: String,
    pub visible: bool,
}

impl ParameterDraftRow {
    fn parameter(&self) -> GlobalParameterRow {
        GlobalParameterRow::new(&self.name, &self.value, self.visible)
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GlobalParameterInfo {
    pub session: String,
    pub rows: Vec<ParameterDraftRow>,
    pub locked_names: Vec<String>,
    pub can_apply: bool,
    pub can_place: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attached: Option<u32>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum GlobalParameterAction {
    Check {
        rows: Vec<ParameterDraftRow>,
    },
    Accept {
        rows: Vec<ParameterDraftRow>,
    },
    Place {
        rows: Vec<ParameterDraftRow>,
        at: Point,
    },
    Cancel,
}

#[derive(Debug, Serialize)]
pub struct ParameterResult {
    pub name: String,
    pub value: String,
}

#[derive(Debug, Serialize)]
pub struct GlobalParameterReply {
    pub document: Option<Snapshot>,
    pub results: Vec<ParameterResult>,
    pub closed: bool,
    pub changed: bool,
}

#[derive(Debug)]
pub(super) struct Session {
    token: String,
    attached: Option<Id>,
    context: DocumentContext,
    objects: Vec<RuntimeParameterObject>,
    locked_rows: BTreeMap<String, String>,
}

impl Session {
    fn validate(&self, draft: &[ParameterDraftRow]) -> Result<Vec<GlobalParameterRow>, String> {
        let mut identities = BTreeSet::new();
        for row in draft {
            if row.id.is_empty() || !identities.insert(&row.id) {
                return Err("Parameter row identities are invalid. Reopen the editor.".into());
            }
            if self
                .locked_rows
                .get(&row.id)
                .is_some_and(|name| name != &row.name)
            {
                return Err(
                    "A runtime parameter object's name cannot be changed in this grid.".into(),
                );
            }
        }
        let rows = draft
            .iter()
            .map(ParameterDraftRow::parameter)
            .collect::<Vec<_>>();
        // Main's default host supplies no additional reserved names. Four names
        // and the auxiliary/schematic symbol builders remain unrecovered (.70.4).
        validate_global_parameter_rows(&rows, &[]).map_err(|error| error.to_string())?;
        Ok(rows)
    }
}

impl Editor {
    /// Opens the global menu route. `FUN_01ca3b60` passes a null attachment to
    /// `FUN_0143a6e0`; selection does not turn this into a text-object editor.
    pub fn open_global_parameters(&mut self) -> GlobalParameterInfo {
        self.parameter_session(None, &BTreeSet::new())
    }

    /// Edit visibility on one annotation, keeping the global menu independent.
    ///
    /// # Errors
    /// Rejects missing or unrelated notes in the active circuit.
    pub fn open_parameter_annotation(&mut self, id: u32) -> Result<GlobalParameterInfo, String> {
        let note = self
            .sheet
            .document()
            .notes()
            .iter()
            .find(|note| note.id.number() == id && note.is_parameter_text())
            .ok_or("Select a global parameter annotation on the active sheet.")?;
        let hidden = tiara_circuit::global_parameters::hidden_parameter_names(&note.text);
        Ok(self.parameter_session(Some(note.id), &hidden))
    }

    fn parameter_session(
        &mut self,
        attached: Option<Id>,
        hidden: &BTreeSet<String>,
    ) -> GlobalParameterInfo {
        let document = self.sheet.document();
        let definitions = document.global_parameters();
        let locked_names = definitions
            .objects
            .iter()
            .map(|object| object.name.clone())
            .collect::<Vec<_>>();
        let mut rows = definitions
            .rows
            .iter()
            .enumerate()
            .map(|(index, row)| ParameterDraftRow {
                id: format!("row-{index}"),
                name: row.name.clone(),
                value: row.value.clone(),
                visible: !hidden.contains(&row.name.trim().to_ascii_uppercase()),
            })
            .collect::<Vec<_>>();
        if rows.is_empty() {
            rows.push(ParameterDraftRow {
                id: "row-0".into(),
                name: String::new(),
                value: String::new(),
                visible: true,
            });
        }
        let locked_rows = rows
            .iter()
            .filter(|row| {
                locked_names
                    .iter()
                    .any(|name| name.eq_ignore_ascii_case(&row.name))
            })
            .map(|row| (row.id.clone(), row.name.clone()))
            .collect();
        let token = format!(
            "parameters-{}",
            NEXT_SESSION.fetch_add(1, Ordering::Relaxed)
        );
        self.global_parameters = Some(Session {
            token: token.clone(),
            attached,
            context: DocumentContext::capture(self),
            objects: definitions.objects.clone(),
            locked_rows,
        });
        let can_apply = !self.native_file
            || tiara_circuit::schematic_file::can_edit_global_parameters(document);
        GlobalParameterInfo {
            session: token,
            rows,
            locked_names,
            can_apply,
            can_place: can_apply && attached.is_none(),
            attached: attached.map(Id::number),
        }
    }

    /// # Errors
    /// Rejects stale sessions, invalid rows and unsupported native storage.
    /// Check and Cancel never change the document, its history or its results.
    pub fn change_global_parameters(
        &mut self,
        token: &str,
        action: GlobalParameterAction,
    ) -> Result<GlobalParameterReply, String> {
        let session = self
            .global_parameters
            .as_ref()
            .filter(|session| session.token == token)
            .ok_or("This global parameter session is no longer active.")?;
        if matches!(action, GlobalParameterAction::Cancel) {
            self.global_parameters = None;
            return Ok(GlobalParameterReply {
                document: None,
                results: Vec::new(),
                closed: true,
                changed: false,
            });
        }
        if !session.context.is_current(self) {
            return Err(
                "The circuit or scope changed. Close and reopen the global parameter editor."
                    .into(),
            );
        }
        let (draft, edit) = match action {
            GlobalParameterAction::Check { rows } => (rows, None),
            GlobalParameterAction::Accept { rows } => (
                rows,
                Some(ParameterTextAction::Accept {
                    attached: session.attached,
                    minimum_aggregate_mode: false,
                }),
            ),
            GlobalParameterAction::Place { rows, at } => {
                if session.attached.is_some() {
                    return Err("Use the global parameter menu to place a new annotation.".into());
                }
                (rows, Some(ParameterTextAction::Place { at }))
            }
            GlobalParameterAction::Cancel => unreachable!(),
        };
        let rows = session.validate(&draft)?;
        let Some(edit) = edit else {
            let results = evaluate_parameter_expressions(&rows, &[], &[], &Evaluator)?
                .into_iter()
                .map(|record| ParameterResult {
                    name: record.name,
                    value: record
                        .result
                        .map_or_else(String::new, |value| value.to_string()),
                })
                .collect();
            return Ok(GlobalParameterReply {
                document: None,
                results,
                closed: false,
                changed: false,
            });
        };
        if self.native_file
            && !tiara_circuit::schematic_file::can_edit_global_parameters(self.sheet.document())
        {
            return Err(
                tiara_circuit::schematic_file::Error::NativeGlobalParametersUnsupported.to_string(),
            );
        }
        let mut candidate = self.sheet.clone();
        let change = candidate
            .edit_global_parameters(&rows, session.objects.clone(), edit, &[])
            .map_err(|error| error.to_string())?;
        if self.native_file && change.changed {
            tiara_circuit::schematic_file::validate_write(&candidate)
                .map_err(|error| error.to_string())?;
        }
        self.sheet = candidate;
        self.global_parameters = None;
        self.refresh_automatic_rules();
        Ok(GlobalParameterReply {
            document: Some(self.snapshot()),
            results: Vec::new(),
            closed: true,
            changed: change.changed,
        })
    }
}

impl Workspace {
    /// # Errors
    /// The active editor validates the session's document and scope identity.
    pub fn change_global_parameters(
        &mut self,
        token: &str,
        action: GlobalParameterAction,
    ) -> Result<GlobalParameterReply, String> {
        let mut reply = self.active_mut().change_global_parameters(token, action)?;
        reply.document = reply.document.map(|snapshot| self.decorate(snapshot));
        Ok(reply)
    }
}

#[cfg(test)]
#[path = "global_parameters_tests.rs"]
mod tests;
