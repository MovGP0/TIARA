//! Results Post-processor.
//!
//! Calculations hold the original page snapshot until the last expression
//! succeeds and the owner is rechecked.
use super::{AnalysisRun, AnalysisStatus, Editor, analysis::next_result_id};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tiara_simulation::curve_formula::Definition;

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
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Response {
    Preview { points: Vec<[f64; 2]> },
    Applied { status: Box<AnalysisStatus> },
}

pub struct Captured {
    request: Request,
    source: Arc<AnalysisRun>,
}

enum Change {
    Show,
    Preview(Vec<[f64; 2]>),
    Append(Box<AnalysisRun>),
    Trajectory(Box<AnalysisRun>),
}

pub struct Prepared {
    captured: Captured,
    change: Change,
}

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
        if self.definitions.is_empty() && self.selected.is_empty() {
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
        if !self.definitions.is_empty()
            && (source.plots.is_some()
                || source.archive.is_some()
                || source.phasor_diagram.is_some()
                || !matches!(source.domain, "time" | "sweep")
                || source.engine == "Built-in logic solver")
        {
            return Err("Use a real transient or sweep table. Complex, digital and archived curves cannot be evaluated.".into());
        }
        Ok(Captured {
            request: self,
            source,
        })
    }
}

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
        if request.definitions.is_empty() {
            return Ok(Change::Show);
        }
        let source = &self.source;
        let table = &source.table;
        let time = source.domain == "time";
        if request.preview {
            let points = request.definitions[0].evaluate(&table.columns, &table.rows, time)?;
            return Ok(Change::Preview(points));
        }
        let mut next = Box::new(source.as_ref().clone());
        for definition in &request.definitions {
            let samples = definition.evaluate(&table.columns, &table.rows, time)?;
            if let Some(x) = &definition.x_expression {
                if request.definitions.len() != 1 || !request.selected.is_empty() {
                    return Err("Create an XY plot separately from other curves.".into());
                }
                // Its independent variable has changed. Publish a new page
                // instead of relabelling or resampling the captured time grid.
                next.id = next_result_id();
                next.title = format!("XY Plot - {}", definition.name);
                next.summary = format!("{} samples from {}", samples.len(), request.name);
                next.domain = "sweep";
                next.sample_revision = None;
                next.speaker_audio = None;
                next.curve_groups.clear();
                next.output_groups.clear();
                next.nodal = super::analysis::NodalSamples::default();
                next.table.columns = vec![x.clone(), definition.name.clone()];
                next.table.rows = samples.into_iter().map(Vec::from).collect();
                return Ok(Change::Trajectory(next));
            }
            if next
                .table
                .columns
                .iter()
                .any(|name| name.eq_ignore_ascii_case(&definition.name))
            {
                return Err("A curve with that name already exists.".into());
            }
            let index = next.table.columns.len() - 1;
            next.table.columns.push(definition.name.clone());
            for (row, [_, value]) in next.table.rows.iter_mut().zip(samples) {
                row.push(value);
            }
            for groups in [&mut next.curve_groups, &mut next.output_groups] {
                if !groups.is_empty() {
                    groups.push(vec![index]);
                }
            }
        }
        next.sample_revision = Some(next_result_id());
        Ok(Change::Append(next))
    }
}

impl Prepared {
    pub(crate) fn apply(self, editor: &mut Editor) -> Result<Response, String> {
        let request = self.captured.request;
        if !Arc::ptr_eq(request.source(editor)?, &self.captured.source) {
            return Err("The result changed during evaluation. Review the current curves.".into());
        }
        match self.change {
            Change::Preview(points) => return Ok(Response::Preview { points }),
            Change::Trajectory(next) => editor.result_pages.publish(*next)?,
            Change::Append(next) => editor.result_pages.replace(*next)?,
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
