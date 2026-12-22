//! PCB reference updates from main's schematic-editor documents adapter.

use std::fmt::Write;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use serde::Serialize;
use tiara_core::back_annotation::{self, BackAnnotation};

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
        for change in &annotation.changes {
            waiting += usize::from(change.waits_for_more());
            let Some(reference) = &change.reference else {
                continue;
            };
            if let Some(id) = candidate.part_called(&change.part) {
                candidate.rename(id, reference);
                renamed += 1;
            } else {
                missing += 1;
            }
        }
        let changed = !self.sheet.document().same_contents(candidate.document());
        if renamed > 0 {
            if self.native_file {
                tiara_circuit::schematic_file::validate_write(&candidate)
                    .map_err(|error| error.to_string())?;
            }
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
