//! Exam Manager belongs to one open editor. Only authored problem data
//! travels with the draft. The selected version never replaces the base sheet.

use super::{Editor, Snapshot, Workspace};
use serde::{Deserialize, Serialize};
use std::hash::{DefaultHasher, Hash, Hasher};
use tiara_circuit::schematic_document::exam::{self, Action, Version};

const STALE: &str =
    "The schematic or fault version changed. Review the current Exam Manager panel.";

#[derive(Debug, Default)]
pub(super) struct Panel {
    pub(super) visible: bool,
    version: u32,
    revision: u64,
}

#[derive(Debug, Serialize)]
pub struct View {
    pub token: String,
    pub version: u32,
    pub versions: Vec<u32>,
    pub eligible: Vec<u32>,
    #[serde(flatten)]
    pub content: Version,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub enum Command {
    Panel(Navigation),
    Edit(Action),
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum Navigation {
    Toggle,
    SelectVersion { version: u32 },
    TestVersion,
}

impl Editor {
    // Undoing a version's creation also removes it from the picker.
    fn displayed_version(&self) -> u32 {
        let version = self.exam_manager.version;
        if self.sheet.document().exam().version(version).is_some() {
            version
        } else {
            0
        }
    }

    // List edits use row indices. Bind them to the version the author saw
    // and invalidate old component picks when the underlying parts change.
    fn exam_token(&self) -> String {
        let document = self.sheet.document();
        let mut state = DefaultHasher::new();
        self.document_generation.hash(&mut state);
        self.exam_manager.revision.hash(&mut state);
        self.displayed_version().hash(&mut state);
        document.exam().hash(&mut state);
        for part in document.parts() {
            (
                part.id.number(),
                &part.label,
                &part.kind,
                &part.value,
                exam::eligible(part),
            )
                .hash(&mut state);
        }
        format!("exam-{:016x}", state.finish())
    }

    pub(super) fn exam_manager_view(&self) -> Option<View> {
        if !self.exam_manager.visible || self.sheet.inside_macro() || self.native_file {
            return None;
        }
        let document = self.sheet.document();
        let version = self.displayed_version();
        Some(View {
            token: self.exam_token(),
            version,
            versions: document.exam().versions(),
            eligible: document
                .parts()
                .iter()
                .filter(|part| exam::eligible(part))
                .map(|part| part.id.number())
                .collect(),
            content: document.exam().version(version)?.clone(),
        })
    }

    fn check_exam(&self, owner: &str, token: Option<&str>, toggle: bool) -> Result<(), String> {
        if self.interactive_owner() != owner {
            return Err(STALE.into());
        }
        if self.native_file || self.sheet.inside_macro() {
            return Err("Open the main sheet of a TIARA draft (.tsm) to use Exam Manager.".into());
        }
        let visible = self.exam_manager.visible;
        if visible && token != Some(self.exam_token().as_str())
            || !visible && (token.is_some() || !toggle)
        {
            return Err(STALE.into());
        }
        Ok(())
    }

    pub(super) fn exam_switch_mask(&self, owner: &str, token: &str) -> Result<u8, String> {
        self.check_exam(owner, Some(token), false)?;
        self.sheet
            .document()
            .exam()
            .version(self.displayed_version())
            .map(|version| version.off_mask)
            .ok_or_else(|| STALE.into())
    }
}

impl Workspace {
    // Validate a prospective history entry before calling the optional switch
    // service. No document mutation on failure, no fallible edit after dispatch.
    pub(super) fn map_exam_switches(
        &mut self,
        owner: &str,
        token: &str,
        mask: u8,
        dispatch: impl FnOnce(&Self) -> Result<(), String>,
    ) -> Result<Snapshot, String> {
        let editor = self.active();
        editor.check_exam(owner, Some(token), false)?;
        let mut candidate = editor.sheet.clone();
        candidate.edit_exam(editor.displayed_version(), Action::MapHardware { mask })?;
        dispatch(self)?;
        let editor = self.active_mut();
        editor.sheet = candidate;
        editor.exam_manager.revision = editor.exam_manager.revision.wrapping_add(1);
        self.reconcile_interactive();
        Ok(self.snapshot())
    }

    pub(crate) fn exam_manager(
        &mut self,
        owner: &str,
        token: Option<&str>,
        command: Command,
    ) -> Result<Snapshot, String> {
        let editor = self.active_mut();
        editor.check_exam(
            owner,
            token,
            matches!(command, Command::Panel(Navigation::Toggle)),
        )?;
        let current = editor.displayed_version();
        let selected = match command {
            Command::Panel(Navigation::Toggle) => {
                editor.exam_manager.visible = !editor.exam_manager.visible;
                current
            }
            Command::Panel(Navigation::SelectVersion { version }) => {
                if editor.sheet.document().exam().version(version).is_none() {
                    return Err("Choose an existing fault version.".into());
                }
                version
            }
            Command::Panel(Navigation::TestVersion) => {
                let document = editor.sheet.document().exam_preview(current)?;
                let name = if current == 0 {
                    "Test original".into()
                } else {
                    format!("Test version {current}")
                };
                // Open a separate, unsaved tab. All ordinary solvers and
                // instruments see the replacement values, with no answer key.
                return self.adopt_import(owner, name, document);
            }
            Command::Edit(action) => editor.sheet.edit_exam(current, action)?,
        };
        editor.exam_manager.version = selected;
        editor.exam_manager.revision = editor.exam_manager.revision.wrapping_add(1);
        Ok(self.snapshot())
    }
}

#[cfg(test)]
mod tests;
