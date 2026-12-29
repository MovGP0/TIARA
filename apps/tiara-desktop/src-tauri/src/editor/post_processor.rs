//! Results Post-processor.
//!
//! Calculations hold the original page snapshot until the last expression
//! succeeds and the owner is rechecked.
use super::{AnalysisRun, analysis::next_result_id};
#[cfg(any(feature = "desktop", test))]
use super::{AnalysisStatus, Editor};
#[cfg(any(feature = "desktop", test))]
use serde::Deserialize;
use serde::Serialize;
use std::sync::Arc;
use tiara_simulation::curve_formula::Definition;

mod replay;
#[cfg(any(feature = "desktop", test))]
use replay::Batch;
pub(super) use replay::{Page, replay};

pub(super) fn eligible(source: &AnalysisRun) -> bool {
    source.archive.is_none()
        && source.phasor_diagram.is_none()
        && match source.domain {
            "time" | "sweep" => source.plots.is_none(),
            "frequency" => source.processing.is_ac() && source.plots.is_some(),
            _ => false,
        }
        && !matches!(
            source.engine,
            "Built-in logic solver" | "Common Simulation Data"
        )
}

#[cfg(any(feature = "desktop", test))]
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Request {
    id: String,
    name: String,
    sample_revision: Option<String>,
    plot: usize,
    selected: Vec<usize>,
    definitions: Vec<Definition>,
    preview: bool,
    edit: Option<String>,
    remove: Option<String>,
}

#[cfg(any(feature = "desktop", test))]
#[derive(Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Response {
    Preview {
        points: Vec<[f64; 2]>,
        #[serde(skip_serializing_if = "Option::is_none")]
        unit: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        imaginary: Option<Vec<f64>>,
        #[serde(skip_serializing_if = "Option::is_none")]
        logarithmic: Option<bool>,
    },
    Applied {
        status: Box<AnalysisStatus>,
    },
}

#[cfg(any(feature = "desktop", test))]
pub struct Captured {
    request: Request,
    source: Arc<AnalysisRun>,
}

#[cfg(any(feature = "desktop", test))]
enum Change {
    Show,
    Preview(Response),
    Modify(Box<Batch>),
}

#[cfg(any(feature = "desktop", test))]
pub struct Prepared {
    captured: Captured,
    change: Change,
}

#[cfg(any(feature = "desktop", test))]
impl Request {
    fn source<'a>(&self, editor: &'a Editor) -> Result<&'a Arc<AnalysisRun>, String> {
        editor.validate_result_page(&self.id, &self.name, self.sample_revision.as_deref())?;
        editor
            .result_pages
            .snapshot(&self.id)
            .ok_or_else(|| "Missing result page.".into())
    }

    pub(crate) fn capture(self, editor: &Editor) -> Result<Captured, String> {
        let source = self.source(editor)?.clone();
        if self.remove.is_some()
            && (self.preview
                || self.edit.is_some()
                || !self.definitions.is_empty()
                || !self.selected.is_empty())
        {
            return Err("Delete one saved function at a time.".into());
        }
        if self.edit.is_some() && self.definitions.len() != 1 {
            return Err("Replace one saved function at a time.".into());
        }
        if self.remove.is_none() && self.definitions.is_empty() && self.selected.is_empty() {
            return Err("Select a curve or create a function.".into());
        }
        if self.preview && self.definitions.len() != 1 {
            return Err("Preview one definition at a time.".into());
        }
        if source.archive.is_none() {
            let count = if let Some(plots) = &source.plots {
                plots
                    .get(self.plot)
                    .ok_or("Select a current diagram.")?
                    .curves
                    .len()
            } else if self.plot == 0 && source.phasor_diagram.is_none() {
                source
                    .table
                    .columns
                    .len()
                    .saturating_sub(usize::from(source.domain != "point"))
            } else {
                return Err("Select a current diagram.".into());
            };
            if self.selected.iter().any(|&index| index >= count) {
                return Err("The selected input curve no longer exists.".into());
            }
        }
        if !self.definitions.is_empty() || self.remove.is_some() {
            if source.engine == "Common Simulation Data" {
                return Err("Post-processor functions need a circuit analysis. Imported samples are read-only.".into());
            }
            if !eligible(&source) {
                return Err("Use a transient, DC sweep or AC response. Complex expressions need the original paired magnitude and phase samples.".into());
            }
            source.processing.check(editor)?;
            if self
                .definitions
                .iter()
                .any(|definition| definition.x_expression.is_some())
                && (self.definitions.len() != 1 || !self.selected.is_empty())
            {
                return Err("Create an XY plot separately from other curves.".into());
            }
        }
        Ok(Captured {
            request: self,
            source,
        })
    }
}

#[cfg(any(feature = "desktop", test))]
impl Captured {
    pub(crate) fn calculate(self) -> Result<Prepared, String> {
        let change = self.evaluate()?;
        Ok(Prepared {
            captured: self,
            change,
        })
    }

    fn evaluate(&self) -> Result<Change, String> {
        let request = &self.request;
        if request.definitions.is_empty() && request.remove.is_none() {
            return Ok(Change::Show);
        }
        Batch::prepare(&self.source, request)
    }
}

#[cfg(any(feature = "desktop", test))]
impl Prepared {
    pub(crate) fn apply(self, editor: &mut Editor) -> Result<Response, String> {
        let request = self.captured.request;
        if !Arc::ptr_eq(request.source(editor)?, &self.captured.source) {
            return Err("The result changed during evaluation. Review the current curves.".into());
        }
        match self.change {
            Change::Preview(response) => return Ok(response),
            Change::Modify(batch) => batch.apply(editor, &self.captured.source, &request)?,
            Change::Show => {
                if self.captured.source.archive.is_some() {
                    editor.stage_archive_curves(
                        &request.id,
                        request.plot,
                        &request.selected,
                        true,
                    )?;
                }
            }
        }
        Ok(Response::Applied {
            status: Box::new(editor.analysis_status()),
        })
    }
}

#[cfg(test)]
mod tests;
