//! PCB reference updates from main's schematic-editor documents adapter.

use std::collections::BTreeMap;
use std::fmt::Write;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use serde::Serialize;
use tiara_core::back_annotation::{self, BackAnnotation, ReferenceMode};

use super::{Editor, Snapshot, context::DocumentContext, symbols};

#[cfg(feature = "desktop")]
pub const FILTER_NAME: &str = "Back-annotation file";
#[cfg(feature = "desktop")]
pub const EXTENSION: &str = "ban";

#[derive(Debug)]
pub struct PreparedBackAnnotation {
    context: DocumentContext,
    consumed: AtomicBool,
}

#[derive(Debug, Serialize)]
pub struct BackAnnotationReply {
    pub document: Snapshot,
    pub message: Option<String>,
    pub changed: bool,
}

impl PreparedBackAnnotation {
    /// # Errors
    /// Reads and parses the selected file. It writes no circuit or board file.
    pub fn read(path: &Path) -> Result<Option<BackAnnotation>, String> {
        back_annotation::read(path)
            .map(Some)
            .map_err(|error| format!("{}: {error}", path.display()))
    }
}

impl Editor {
    fn board_stem(&self) -> Result<&str, String> {
        self.path
            .as_deref()
            .and_then(Path::file_stem)
            .and_then(|s| s.to_str())
            .ok_or_else(|| "Save the linked schematic before back annotation.".into())
    }

    #[cfg(feature = "desktop")]
    fn board_snapshot(&self, changes: &BTreeMap<String, String>) -> Result<String, String> {
        use sha2::{Digest, Sha256};
        // Document serialization omits transient selection and dirty state,
        // while retaining package assignments, pins and all wiring and labels.
        // Include the ordered replacements so an edited BAN cannot silently
        // diverge from the matching board exported alongside it.
        let bytes = serde_json::to_vec(&(self.board_stem()?, self.sheet.document(), changes))
            .map_err(|why| why.to_string())?;
        Ok(format!("{:x}", Sha256::digest(bytes)))
    }

    #[cfg(feature = "desktop")]
    pub(crate) fn encode_board_references(
        &self,
        changes: &BTreeMap<String, String>,
    ) -> Result<Vec<u8>, String> {
        back_annotation::encode_linked_references(
            self.board_stem()?,
            changes,
            &self.board_snapshot(changes)?,
        )
    }

    #[cfg(feature = "desktop")]
    pub(crate) fn preview_board_references(
        &self,
        changes: &BTreeMap<String, String>,
    ) -> Result<tiara_circuit::schematic_document::Document, String> {
        back_annotation::encode_references(self.board_stem()?, changes)?;
        let mut candidate = self.sheet.clone();
        candidate.rename_board_references(changes)?;
        if self.native_file {
            tiara_circuit::schematic_file::validate_write(&candidate).map_err(|e| e.to_string())?;
        }
        Ok(candidate.project_document())
    }

    fn verify_board(
        &self,
        circuit: &str,
        snapshot: Option<&str>,
        changes: &BTreeMap<String, String>,
    ) -> Result<(), String> {
        if self.board_stem()? != circuit {
            return Err(format!(
                "Open the original schematic {circuit} before applying these changes."
            ));
        }
        back_annotation::encode_references(circuit, changes)?;
        #[cfg(feature = "desktop")]
        if let Some(expected) = snapshot
            && self.board_snapshot(changes)? != expected
        {
            return Err(
                "The schematic or reference list changed since PCB export. Review and export the references again."
                    .into(),
            );
        }
        #[cfg(not(feature = "desktop"))]
        if snapshot.is_some() {
            return Err("Use TIARA Desktop to verify this PCB reference list.".into());
        }
        Ok(())
    }

    #[must_use]
    pub fn prepare_back_annotation(&self) -> PreparedBackAnnotation {
        PreparedBackAnnotation {
            context: DocumentContext::capture(self),
            consumed: AtomicBool::new(false),
        }
    }

    /// # Errors
    /// Rejects duplicate completions, parse failures, and a changed circuit or
    /// scope before changing a label. Cancellation leaves the current sheet intact.
    pub fn finish_back_annotation(
        &mut self,
        prepared: &PreparedBackAnnotation,
        loaded: Result<Option<BackAnnotation>, String>,
    ) -> Result<BackAnnotationReply, String> {
        if prepared.consumed.swap(true, Ordering::AcqRel) {
            return Err("This back-annotation request has already finished.".into());
        }
        let Some(annotation) = loaded? else {
            return Ok(BackAnnotationReply {
                document: self.snapshot(),
                message: None,
                changed: false,
            });
        };
        if !prepared.context.is_current(self) {
            return Err(
                "The circuit or scope changed while Backannotate was active. Start it again."
                    .into(),
            );
        }
        let mut candidate = self.sheet.clone();
        let mut renamed = 0;
        let mut missing = 0;
        let mut waiting = 0;
        if let ReferenceMode::Board { snapshot } = &annotation.mode {
            let batch: BTreeMap<_, _> = annotation
                .changes
                .iter()
                .filter(|change| !change.waits_for_more())
                .filter_map(|change| Some((change.part.clone(), change.reference.clone()?)))
                .collect();
            if batch.len() != annotation.changes.len() {
                return Err("Invalid batch of PCB reference changes.".into());
            }
            self.verify_board(&annotation.circuit, snapshot.as_deref(), &batch)?;
            candidate.rename_board_references(&batch)?;
            renamed = batch.len();
        } else {
            for change in &annotation.changes {
                waiting += usize::from(change.waits_for_more());
                let Some(reference) = &change.reference else {
                    continue;
                };
                if candidate.rename_from_annotation(&change.part, reference)? {
                    renamed += 1;
                } else {
                    missing += 1;
                }
            }
        }
        let changed = !self.sheet.document().same_contents(candidate.document());
        if renamed > 0 {
            if self.native_file {
                tiara_circuit::schematic_file::validate_write(&candidate)
                    .map_err(|error| error.to_string())?;
            }
            candidate.finish_group_edit(self.sheet.document(), false)?;
            self.sheet = candidate;
            self.projected_symbols = if self.native_file {
                symbols::project(self.sheet.document(), &self.symbols)
            } else {
                symbols::project_catalogue(self.sheet.document(), &self.symbols)
            };
            self.refresh_automatic_rules();
        }
        let mut message = format!("{renamed} renamed from {}", annotation.circuit);
        if missing > 0 {
            let _ = write!(message, ", {missing} not on this sheet");
        }
        if waiting > 0 {
            let _ = write!(
                message,
                ", {waiting} carrying a package or a swap the sheet cannot hold yet"
            );
        }
        Ok(BackAnnotationReply {
            document: self.snapshot(),
            message: Some(message),
            changed,
        })
    }
}

#[cfg(test)]
mod tests;
