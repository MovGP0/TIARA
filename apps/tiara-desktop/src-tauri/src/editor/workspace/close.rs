use super::{DocumentContext, OpenDocument, PreparedSave, Snapshot, Workspace};

#[derive(Debug)]
pub struct PreparedClose {
    all: bool,
    sources: Vec<(String, DocumentContext)>,
    pub saves: Vec<PreparedSave>,
}

impl Workspace {
    #[must_use]
    pub fn prepare_close(&self) -> PreparedClose {
        let document = &self.open[self.active];
        PreparedClose {
            all: false,
            sources: vec![(document.id(), DocumentContext::capture(&document.editor))],
            saves: if document.editor.is_modified() {
                vec![document.prepare_save()]
            } else {
                Vec::new()
            },
        }
    }

    #[must_use]
    pub fn prepare_close_all(&self) -> PreparedClose {
        PreparedClose {
            all: true,
            sources: self
                .open
                .iter()
                .map(|document| (document.id(), DocumentContext::capture(&document.editor)))
                .collect(),
            saves: self
                .open
                .iter()
                .filter(|document| document.editor.is_modified())
                .map(OpenDocument::prepare_save)
                .collect(),
        }
    }

    /// # Errors
    /// Refuses changed or removed sources before any document is removed.
    pub fn validate_close(&self, prepared: &PreparedClose) -> Result<(), String> {
        if (prepared.all && self.open.len() != prepared.sources.len())
            || !prepared.sources.iter().all(|(id, context)| {
                self.open
                    .iter()
                    .any(|document| document.id() == *id && context.is_current(&document.editor))
            })
        {
            return Err(
                "The circuit or scope changed while Close was active. Start Close again.".into(),
            );
        }
        Ok(())
    }

    /// # Errors
    /// Cancel keeps every tab. A stale approval closes nothing.
    pub fn finish_close(
        &mut self,
        prepared: &PreparedClose,
        approved: bool,
    ) -> Result<Snapshot, String> {
        self.stop_interactive();
        if !approved {
            return Ok(self.snapshot());
        }
        self.validate_close(prepared)?;
        let active_id = self.open[self.active].id();
        self.open
            .retain(|document| !prepared.sources.iter().any(|(id, _)| *id == document.id()));
        if self.open.is_empty() {
            self.open.push(OpenDocument {
                editor: self.fresh_editor(),
                unnamed: "Noname".into(),
            });
            self.active = 0;
            self.started = 1;
        } else {
            self.active = self
                .open
                .iter()
                .position(|document| document.id() == active_id)
                .unwrap_or_else(|| self.active.min(self.open.len() - 1));
        }
        Ok(self.snapshot())
    }
}

#[cfg(test)]
#[path = "close_tests.rs"]
mod tests;
