use crate::schematic_file::texts;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::Arc;

use crate::global_parameters::{
    CONFIGURATION_BEGIN, CONFIGURATION_END, FormattedParameterText, GlobalParameterRow,
    GlobalParameterValidationError, GlobalParameters, RuntimeParameterObject,
    RuntimeParameterState, configuration_lines, configuration_name, format_global_parameter_text,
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
    NativeText(String),
}

impl fmt::Display for ParameterTextError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Validation(error) => write!(formatter, "{error}"),
            Self::InvalidAttachment => {
                formatter.write_str("The selected parameter text no longer exists.")
            }
            Self::NativeText(message) => formatter.write_str(message),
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
        let mut candidate = self.document.clone();
        let native = candidate.native_source().is_some();
        if native
            && rows
                .iter()
                .any(|row| row.value.contains(['\n', '\r', '\0']))
        {
            return Err(ParameterTextError::NativeText(
                "A native parameter value must fit on one line.".into(),
            ));
        }
        for note in candidate
            .notes
            .iter_mut()
            .filter(|note| note.is_parameter_text())
        {
            refresh(note, &formatted, Some(note.id) == attached);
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
        // In a native circuit the header stores every definition. Each
        // annotation owns its visibility independently of that list.
        if native {
            for row in &mut candidate.global_parameters.rows {
                row.set_visible(true);
            }
        }
        let placed = match action {
            ParameterTextAction::Place { at } if !rows.is_empty() => {
                Some(place_annotation(&mut candidate, &formatted, at)?)
            }
            _ => None,
        };
        let changed = !self.document.same_contents(&candidate);
        if changed {
            self.accept_edit(candidate);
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

fn place_annotation(
    candidate: &mut super::Document,
    formatted: &FormattedParameterText,
    at: Point,
) -> Result<Id, ParameterTextError> {
    let native = candidate.native_source().is_some();
    candidate.next_id = candidate
        .next_id
        .checked_add(1)
        .ok_or(ParameterTextError::IdentityOverflow)?;
    let id = Id(candidate.next_id);
    let text = render(formatted, &formatted.configuration_names, native);
    let native_text = if native {
        let (record, style) = texts::parameter_note(at, &text)
            .map_err(|why| ParameterTextError::NativeText(why.to_string()))?;
        candidate.native_paste_records.insert(id, Arc::new(record));
        Some(style)
    } else {
        None
    };
    candidate.notes.push(Note {
        marker: None,
        native_text,
        appearance: None,
        rounded_native_terminals: false,
        native_caption_absent: false,
        id,
        kind: NoteKind::Text,
        purpose: NotePurpose::GlobalParameters,
        text_format: crate::equation_text::TextFormat::Plain,
        at,
        text,
    });
    Ok(id)
}

fn render(formatted: &FormattedParameterText, hidden: &[String], native: bool) -> String {
    let names = hidden
        .iter()
        .map(|line| configuration_name(line).to_ascii_uppercase())
        .collect::<BTreeSet<_>>();
    let mut lines = formatted.all_assignments();
    lines.retain(|line| !names.contains(&configuration_name(line).to_ascii_uppercase()));
    if !hidden.is_empty() {
        if native {
            lines.push(format!(
                "{CONFIGURATION_BEGIN}{},{CONFIGURATION_END}",
                hidden.join(",")
            ));
        } else {
            lines.push(CONFIGURATION_BEGIN.to_owned());
            lines.extend_from_slice(hidden);
            lines.push(CONFIGURATION_END.to_owned());
        }
    }
    lines.join("\n")
}

fn refresh(note: &mut Note, formatted: &FormattedParameterText, attached: bool) {
    let previous = configuration_lines(&note.text.lines().map(str::to_owned).collect::<Vec<_>>());
    let hidden = if attached {
        // Preserve the annotation's own override when its row remains hidden.
        let overrides = previous
            .iter()
            .filter(|line| line.contains('='))
            .map(|line| (configuration_name(line).to_ascii_uppercase(), line))
            .collect::<BTreeMap<_, _>>();
        formatted
            .configuration_names
            .iter()
            .map(|name| {
                overrides
                    .get(&name.to_ascii_uppercase())
                    .copied()
                    .unwrap_or(name)
                    .clone()
            })
            .collect()
    } else {
        previous
    };
    let text = render(formatted, &hidden, note.native_text.is_some());
    if let Some(native) = &mut note.native_text
        && note.text != text
    {
        // Keep paragraph attributes with their parameter when rows are
        // reordered or hidden. The trailing metadata is one paragraph.
        let key = |line: &str| {
            if line.starts_with(CONFIGURATION_BEGIN) {
                CONFIGURATION_BEGIN.to_owned()
            } else {
                configuration_name(line).to_ascii_uppercase()
            }
        };
        let attributes: BTreeMap<_, _> = note
            .text
            .lines()
            .map(key)
            .zip(native.line_attributes.iter().copied())
            .collect();
        native.line_attributes = text
            .split('\n')
            .map(|line| attributes.get(&key(line)).copied().unwrap_or_default())
            .collect();
    }
    note.text = text;
}
