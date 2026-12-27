use std::fmt;

use crate::global_parameters::{
    GlobalParameterRow, GlobalParameterValidationError, GlobalParameters, RuntimeParameterObject,
    RuntimeParameterState, format_global_parameter_text, refresh_parameter_text_lines,
    transfer_runtime_parameter_objects, validate_global_parameter_rows,
};

use super::{Id, Note, NoteKind, NotePurpose, Point, Sheet};

#[derive(Debug, Clone, Copy)]
pub enum ParameterTextAction {
    Accept {
        attached: Option<Id>,
        minimum_aggregate_mode: bool,
    },
    Place {
        at: Point,
    },
}

#[derive(Debug, PartialEq)]
pub struct ParameterTextChange {
    pub changed: bool,
    pub placed: Option<Id>,
    /// Accept transfers runtime objects; Place leaves them with their owner.
    pub runtime: Option<RuntimeParameterState>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParameterTextError {
    Validation(GlobalParameterValidationError),
    InvalidAttachment,
    IdentityOverflow,
}

impl fmt::Display for ParameterTextError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Validation(error) => write!(formatter, "{error}"),
            Self::InvalidAttachment => {
                formatter.write_str("The selected parameter text no longer exists.")
            }
            Self::IdentityOverflow => {
                formatter.write_str("No schematic object identity remains for the parameter text.")
            }
        }
    }
}

impl std::error::Error for ParameterTextError {}

impl Sheet {
    /// Applies the line, definition and runtime-object effects of main's
    /// parameter editor as one document transaction.
    ///
    /// # Errors
    /// Validation, an invalid attached object or exhausted IDs change nothing.
    /// The owner must validate native encoding before publishing a candidate.
    pub fn edit_global_parameters(
        &mut self,
        rows: &[GlobalParameterRow],
        mut working_objects: Vec<RuntimeParameterObject>,
        action: ParameterTextAction,
        additional_reserved_names: &[String],
    ) -> Result<ParameterTextChange, ParameterTextError> {
        validate_global_parameter_rows(rows, additional_reserved_names)
            .map_err(ParameterTextError::Validation)?;
        let attached = match action {
            ParameterTextAction::Accept { attached, .. } => attached,
            ParameterTextAction::Place { .. } => None,
        };
        if attached.is_some_and(|id| {
            !self
                .document
                .notes
                .iter()
                .any(|note| note.id == id && note.is_parameter_text())
        }) {
            return Err(ParameterTextError::InvalidAttachment);
        }
        let formatted = format_global_parameter_text(rows);
        let assignments = formatted.all_assignments();
        let mut candidate = self.document.clone();
        for note in candidate
            .notes
            .iter_mut()
            .filter(|note| note.is_parameter_text())
        {
            note.text = if Some(note.id) == attached {
                formatted.lines().join("\n")
            } else {
                refresh_parameter_text_lines(
                    &note.text.lines().map(str::to_owned).collect::<Vec<_>>(),
                    &assignments,
                )
                .join("\n")
            };
        }
        let runtime = match action {
            ParameterTextAction::Accept {
                minimum_aggregate_mode,
                ..
            } => {
                let mut runtime = RuntimeParameterState::default();
                transfer_runtime_parameter_objects(
                    &mut runtime,
                    &mut working_objects,
                    minimum_aggregate_mode,
                );
                Some(runtime)
            }
            ParameterTextAction::Place { .. } => None,
        };
        candidate.global_parameters = GlobalParameters {
            rows: rows.to_vec(),
            objects: runtime.as_ref().map_or_else(
                || self.document.global_parameters.objects.clone(),
                |runtime| runtime.objects.clone(),
            ),
        };
        let placed = match action {
            ParameterTextAction::Place { at } if !rows.is_empty() => {
                candidate.next_id = candidate
                    .next_id
                    .checked_add(1)
                    .ok_or(ParameterTextError::IdentityOverflow)?;
                let id = Id(candidate.next_id);
                candidate.notes.push(Note {
                    marker: None,
                    native_text: None,
                    appearance: None,
                    rounded_native_terminals: false,
                    native_caption_absent: false,
                    id,
                    kind: NoteKind::Text,
                    purpose: NotePurpose::GlobalParameters,
                    text_format: crate::equation_text::TextFormat::Plain,
                    at,
                    text: formatted.lines().join("\n"),
                });
                Some(id)
            }
            _ => None,
        };
        let changed = !self.document.same_contents(&candidate);
        if changed {
            self.remember();
            candidate.modified = true;
            self.document = candidate;
        }
        Ok(ParameterTextChange {
            changed,
            placed,
            runtime,
        })
    }
}

#[cfg(test)]
#[path = "schematic_parameter_text_tests.rs"]
mod tests;
