//! Result-page ownership for the native UI adapter.

use std::path::PathBuf;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use super::ArchivedResult;
use super::{AnalysisRun, AnalysisStatus, Editor};

#[cfg(feature = "desktop")]
mod interpreter;

#[derive(Debug, Clone, Serialize)]
pub struct ResultPageInfo {
    pub id: String,
    pub name: String,
    pub title: String,
    pub summary: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum ResultPageAction {
    Activate { id: String },
    Rename { name: String },
    Delete { id: String },
    Clear,
}

#[derive(Debug, Clone)]
struct ResultPage {
    name: String,
    run: Arc<AnalysisRun>,
    computed_archive: Option<Arc<ComputedArchiveFile>>,
}

#[derive(Debug)]
pub(super) struct ComputedArchiveFile {
    pub path: PathBuf,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Default, Clone)]
pub(super) struct ResultPages {
    entries: Vec<ResultPage>,
    active: Option<usize>,
}

impl ResultPages {
    pub(super) fn by_id(&self, id: &str) -> Option<&AnalysisRun> {
        self.snapshot(id).map(Arc::as_ref)
    }

    pub(super) fn snapshot(&self, id: &str) -> Option<&Arc<AnalysisRun>> {
        self.entries
            .iter()
            .find(|page| page.run.id == id)
            .map(|page| &page.run)
    }

    pub(super) fn name(&self, id: &str) -> Option<&str> {
        self.find(id)
            .ok()
            .map(|index| self.entries[index].name.as_str())
    }

    pub(super) fn computed_archive(&self, id: &str) -> Option<&Arc<ComputedArchiveFile>> {
        self.find(id)
            .ok()
            .and_then(|index| self.entries[index].computed_archive.as_ref())
    }

    pub(super) fn set_computed_archive(
        &mut self,
        id: &str,
        file: ComputedArchiveFile,
    ) -> Result<(), String> {
        let index = self.find(id)?;
        self.entries[index].computed_archive = Some(Arc::new(file));
        Ok(())
    }
    pub(super) fn current(&self) -> Option<&AnalysisRun> {
        self.active
            .and_then(|index| self.entries.get(index))
            .map(|page| page.run.as_ref())
    }

    pub(super) fn metadata(&self) -> Vec<ResultPageInfo> {
        self.entries
            .iter()
            .map(|page| ResultPageInfo {
                id: page.run.id.clone(),
                name: page.name.clone(),
                title: page.run.title.clone(),
                summary: page.run.summary.clone(),
            })
            .collect()
    }

    pub(super) fn publish(&mut self, run: AnalysisRun) -> Result<(), String> {
        self.publish_batch(vec![run])
    }

    pub(super) fn publish_batch(&mut self, runs: Vec<AnalysisRun>) -> Result<(), String> {
        let mut ids: std::collections::BTreeSet<_> = self
            .entries
            .iter()
            .map(|page| page.run.id.as_str())
            .collect();
        if runs.iter().any(|run| !ids.insert(&run.id)) {
            return Err("The result page ID is already in use".into());
        }
        self.entries.extend(runs.into_iter().map(|run| ResultPage {
            name: run.title.clone(),
            run: Arc::new(run),
            computed_archive: None,
        }));
        self.active = self.entries.len().checked_sub(1);
        Ok(())
    }

    pub(super) fn replace(&mut self, run: AnalysisRun) -> Result<(), String> {
        let index = self.find(&run.id)?;
        self.entries[index].run = Arc::new(run);
        Ok(())
    }

    pub(super) fn update_archive(
        &mut self,
        previous: &Arc<[u8]>,
        mut update: impl FnMut(&mut ArchivedResult, &mut String, &mut String),
    ) {
        for page in &mut self.entries {
            if page
                .run
                .archive
                .as_ref()
                .is_some_and(|archive| Arc::ptr_eq(&archive.bytes, previous))
            {
                let run = Arc::make_mut(&mut page.run);
                if let Some(archive) = &mut run.archive {
                    update(archive, &mut run.title, &mut run.summary);
                }
            }
        }
    }

    /// Called only on a newly published source page, before sharing its snapshot.
    pub(super) fn bind_formulas(&mut self, id: &str, context: super::context::DocumentContext) {
        if let Some(page) = self.entries.iter_mut().find(|page| page.run.id == id) {
            Arc::make_mut(&mut page.run).processing.bind(context);
        }
    }

    pub(super) fn change(&mut self, action: ResultPageAction) -> Result<(), String> {
        match action {
            ResultPageAction::Activate { id } => {
                let index = self.find(&id)?;
                self.active = Some(index);
            }
            ResultPageAction::Rename { name } => {
                let index = self.active.ok_or("There is no active result page")?;
                self.entries[index].name = name;
            }
            ResultPageAction::Delete { id } => {
                let index = self.find(&id)?;
                self.entries.remove(index);
                self.active = self.active.and_then(|active| {
                    if self.entries.is_empty() {
                        None
                    } else if active > index {
                        Some(active - 1)
                    } else {
                        Some(active.min(self.entries.len() - 1))
                    }
                });
            }
            ResultPageAction::Clear => {
                *self = Self::default();
            }
        }
        Ok(())
    }

    fn find(&self, id: &str) -> Result<usize, String> {
        self.entries
            .iter()
            .position(|page| page.run.id == id)
            .ok_or_else(|| "The result page no longer exists".into())
    }
}

impl Editor {
    /// Confirm the displayed page is still active, including the sample set
    /// for interactive results whose ID survives a refresh.
    ///
    /// # Errors
    /// Rejects requests from a closed, renamed, replaced or inactive result.
    pub fn validate_result_page(
        &self,
        id: &str,
        name: &str,
        sample_revision: Option<&str>,
    ) -> Result<(), String> {
        let pages = &self.result_pages;
        if let Some(page) = pages.active.and_then(|index| pages.entries.get(index))
            && page.run.id == id
            && page.name == name
            && page.run.sample_revision.as_deref() == sample_revision
        {
            return Ok(());
        }
        Err("The result page changed. Review the current page and try again.".into())
    }

    /// Changes result-page state without changing a circuit or simulation request.
    /// # Errors
    /// Refuses missing page IDs and renaming an empty collection.
    pub fn change_result_page(
        &mut self,
        action: ResultPageAction,
    ) -> Result<AnalysisStatus, String> {
        if let ResultPageAction::Rename { name } = &action {
            self.stage_archive_title(name)?;
        }
        self.result_pages.change(action)?;
        Ok(self.analysis_status())
    }
}
