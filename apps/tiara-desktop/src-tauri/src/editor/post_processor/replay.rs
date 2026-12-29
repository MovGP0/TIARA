//! Recompute from the solver's columns on every run, in definition order.
//! The document stores expressions and bindings only, never numeric samples.
use std::collections::{BTreeMap, BTreeSet};

use super::{AnalysisRun, Arc, Definition, Serialize, next_result_id};
#[cfg(any(feature = "desktop", test))]
use super::{Change, Editor, Request};
#[cfg(any(feature = "desktop", test))]
use crate::editor::pages::ResultPageAction;
use crate::editor::{analysis::RunTable, context::DocumentContext};
use tiara_circuit::schematic_document::SavedCurve;
use tiara_simulation::run_results::MAX_TABLE_CELLS;

mod ac;

const MAX_FUNCTIONS: usize = 64;

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(in crate::editor) struct Page {
    #[serde(serialize_with = "definitions")]
    pub(in crate::editor) definitions: Vec<SavedCurve>,
    pub(in crate::editor) errors: Vec<String>,
    pub(in crate::editor) source_columns: usize,
    pub(in crate::editor) trajectory: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    ac_signals: Vec<ac::Label>,
    #[serde(skip)]
    ac: Option<Arc<ac::Source>>,
    #[serde(skip)]
    context: Option<Arc<DocumentContext>>,
    #[serde(skip)]
    children: BTreeMap<String, String>,
    #[serde(skip)]
    failed: BTreeSet<String>,
}

fn definitions<S: serde::Serializer>(
    values: &[SavedCurve],
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serializer.collect_seq(values.iter().map(definition))
}

fn definition(curve: &SavedCurve) -> Definition {
    Definition {
        name: curve.name.clone(),
        expression: curve.expression.clone(),
        x_expression: curve.x_expression.clone(),
    }
}

impl Page {
    pub(in crate::editor) const fn absent(&self) -> bool {
        self.source_columns == 0 && !self.trajectory
    }

    pub(in crate::editor) fn bind(&mut self, context: DocumentContext) {
        self.context = Some(Arc::new(context));
    }

    #[cfg(any(feature = "desktop", test))]
    pub(super) fn check(&self, editor: &Editor) -> Result<(), String> {
        if self.trajectory {
            return Err("Manage calculated functions from their source diagram.".into());
        }
        if !self.absent()
            && !self
                .context
                .as_ref()
                .is_some_and(|context| context.is_current(editor))
        {
            return Err("The circuit or its saved functions changed. Repeat the analysis before editing functions.".into());
        }
        Ok(())
    }
}

/// Keep each trajectory on its own independent grid. Publish the source last so
/// it remains active for the next operation, even when some functions failed.
pub(in crate::editor) fn replay(run: AnalysisRun, curves: &[SavedCurve]) -> Vec<AnalysisRun> {
    let mut batch = Batch::new(run);
    for curve in curves {
        if let Err(why) = batch.record(curve.clone(), false) {
            batch.failure(curve, &why);
        }
    }
    batch.plots.push(batch.source);
    batch.plots
}

pub(super) struct Batch {
    source: AnalysisRun,
    plots: Vec<AnalysisRun>,
    generated: usize,
    grid: Option<ac::Grid>,
}

impl Batch {
    fn new(mut source: AnalysisRun) -> Self {
        // Discard all previously derived columns, including their grouping
        // metadata, before replacing, deleting or appending any expression.
        if !source.processing.absent() && !source.processing.is_ac() {
            let width = source.processing.source_columns;
            source.table.columns.truncate(width);
            for row in &mut source.table.rows {
                row.truncate(width);
            }
            for groups in [&mut source.curve_groups, &mut source.output_groups] {
                for group in &mut *groups {
                    group.retain(|&index| index < width.saturating_sub(1));
                }
                groups.retain(|group| !group.is_empty());
            }
        }
        let ac = source.processing.ac.take();
        let mut ac_signals = std::mem::take(&mut source.processing.ac_signals);
        if let Some(input) = &ac {
            ac_signals.truncate(input.width());
        }
        source.processing = Page {
            source_columns: source.table.columns.len(),
            ac,
            ac_signals,
            ..Page::default()
        };
        Self {
            source,
            plots: Vec::new(),
            generated: 0,
            grid: None,
        }
    }

    fn failure(&mut self, curve: &SavedCurve, why: &str) {
        let page = &mut self.source.processing;
        page.errors.push(format!("{}: {why}", curve.name));
        page.failed.insert(curve.name.to_ascii_lowercase());
        page.definitions.push(curve.clone());
    }

    fn record(&mut self, curve: SavedCurve, bind: bool) -> Result<(), String> {
        let page = &self.source.processing;
        if page.definitions.len() >= MAX_FUNCTIONS {
            return Err(format!(
                "An analysis supports up to {MAX_FUNCTIONS} saved functions."
            ));
        }
        if page
            .definitions
            .iter()
            .any(|other| other.name.eq_ignore_ascii_case(&curve.name))
        {
            return Err("A function with that name already exists.".into());
        }
        if page.is_ac() {
            self.record_ac(curve, bind)
        } else {
            self.record_real(curve, bind)
        }
    }

    fn record_real(&mut self, mut curve: SavedCurve, bind: bool) -> Result<(), String> {
        let run = &mut self.source;
        let page = &mut run.processing;
        let table = &mut run.table;
        let cells = table
            .rows
            .len()
            .saturating_mul(if curve.x_expression.is_some() { 2 } else { 1 });
        if self.generated.saturating_add(cells) > MAX_TABLE_CELLS {
            return Err("The calculated curves exceed the sample limit.".into());
        }
        let result = definition(&curve).evaluate_with_inputs(
            &table.columns,
            &table.rows,
            run.domain == "time",
        )?;
        if let Some(&ambiguous) = result.inputs.iter().find(|&&index| {
            page.failed
                .contains(&table.columns[index].to_ascii_lowercase())
        }) {
            return Err(format!(
                "{} conflicts with a failed saved function.",
                table.columns[ambiguous]
            ));
        }
        // Anchor the sweep axis and each read, including the distinction
        // between a solver column and a previously calculated function.
        let bindings: Vec<_> = std::iter::once(0)
            .chain(result.inputs)
            .map(|index| {
                let origin = if index == 0 {
                    "axis"
                } else if index < page.source_columns {
                    "signal"
                } else {
                    "function"
                };
                format!("{origin}:{}", table.columns[index].to_ascii_lowercase())
            })
            .collect();
        if bind {
            curve.inputs = bindings;
        } else if !curve.inputs.is_empty() && curve.inputs != bindings {
            return Err("The input signals or sweep axis changed. Check the expression before rebinding it.".into());
        }
        self.generated += cells;
        if let Some(x) = &curve.x_expression {
            let id = next_result_id();
            page.children.insert(curve.name.clone(), id.clone());
            self.plots.push(AnalysisRun {
                id,
                title: format!("XY Plot - {}", curve.name),
                summary: format!("{} samples from {}", result.points.len(), run.title),
                domain: "sweep",
                engine: run.engine,
                curve_width: run.curve_width,
                processing: Page {
                    trajectory: true,
                    ..Page::default()
                },
                table: RunTable {
                    columns: vec![x.clone(), curve.name.clone()],
                    rows: result.points.into_iter().map(Vec::from).collect(),
                },
                sample_revision: None,
                speaker_audio: None,
                plots: None,
                archive: None,
                phasor_diagram: None,
                fourier_series: None,
                noise: None,
                curve_groups: Vec::new(),
                output_groups: Vec::new(),
                nodal: crate::editor::analysis::NodalSamples::default(),
            });
        } else {
            let index = table.columns.len() - 1;
            table.columns.push(curve.name.clone());
            for (row, [_, value]) in table.rows.iter_mut().zip(result.points) {
                row.push(value);
            }
            for groups in [&mut run.curve_groups, &mut run.output_groups] {
                if !groups.is_empty() {
                    groups.push(vec![index]);
                }
            }
        }
        page.definitions.push(curve);
        Ok(())
    }
}

#[cfg(any(feature = "desktop", test))]
impl Batch {
    pub(super) fn prepare(source: &AnalysisRun, request: &Request) -> Result<Change, String> {
        let previous = &source.processing;
        let target = request.edit.as_ref().or(request.remove.as_ref());
        if let Some(name) = target {
            let matches = previous
                .definitions
                .iter()
                .filter(|curve| &curve.name == name)
                .count();
            if matches != 1 {
                return Err("Select one existing saved function.".into());
            }
            if request.definitions.first().is_none_or(|new| {
                new.x_expression.is_some() || !new.name.eq_ignore_ascii_case(name)
            }) {
                let key = format!("function:{}", name.to_ascii_lowercase());
                if let Some(dependent) = previous
                    .definitions
                    .iter()
                    .find(|curve| curve.inputs.contains(&key))
                {
                    return Err(format!(
                        "{} still uses {name}. Edit or delete it first.",
                        dependent.name
                    ));
                }
            }
        }
        if request.definitions.iter().any(|new| {
            previous.definitions.iter().any(|curve| {
                Some(&curve.name) != target && curve.name.eq_ignore_ascii_case(&new.name)
            })
        }) {
            return Err("A function with that name already exists.".into());
        }
        if target.is_none() && request.preview && !source.processing.is_ac() {
            // Appending can preview directly on the captured immutable table.
            return Self::preview_real(source, &request.definitions[0]);
        }
        let mut batch = Self::new(source.clone());
        for existing in &previous.definitions {
            if Some(&existing.name) == target {
                if let Some(value) = request.definitions.first() {
                    if request.preview {
                        return batch.preview(value);
                    }
                    batch.insert(value)?;
                }
            } else if let Err(why) = batch.record(existing.clone(), false) {
                if !previous
                    .failed
                    .contains(&existing.name.to_ascii_lowercase())
                {
                    return Err(format!("{}: {why}", existing.name));
                }
                batch.failure(existing, &why);
            }
        }
        if target.is_none() {
            if request.preview {
                return batch.preview(&request.definitions[0]);
            }
            for value in &request.definitions {
                batch.insert(value)?;
            }
        }
        batch.source.sample_revision = Some(next_result_id());
        Ok(Change::Modify(Box::new(batch)))
    }

    fn preview(&mut self, value: &Definition) -> Result<Change, String> {
        if self.source.processing.is_ac() {
            return self.preview_ac(value);
        }
        Self::preview_real(&self.source, value)
    }

    fn preview_real(source: &AnalysisRun, value: &Definition) -> Result<Change, String> {
        let table = &source.table;
        value
            .evaluate(&table.columns, &table.rows, source.domain == "time")
            .map(|points| {
                Change::Preview(super::Response::Preview {
                    points,
                    unit: None,
                    imaginary: None,
                    logarithmic: None,
                })
            })
    }

    fn insert(&mut self, value: &Definition) -> Result<(), String> {
        self.record(
            SavedCurve {
                name: value.name.clone(),
                expression: value.expression.clone(),
                x_expression: value.x_expression.clone(),
                inputs: Vec::new(),
            },
            true,
        )
    }

    pub(super) fn apply(
        mut self,
        editor: &mut Editor,
        old: &AnalysisRun,
        request: &Request,
    ) -> Result<(), String> {
        old.processing.check(editor)?;
        let persist = !old.processing.absent();
        let mut pages = editor.result_pages.clone();
        let mut active = self.source.id.clone();
        let mut obsolete = old.processing.children.clone();
        for mut plot in self.plots {
            // AC projections have unit-bearing column labels. Their identity
            // is the parent definition, independent of the displayed trace.
            let name = self
                .source
                .processing
                .children
                .iter()
                .find_map(|(name, id)| (id == &plot.id).then(|| name.clone()))
                .ok_or("Missing calculated curve.")?;
            let selected = request.definitions.iter().any(|value| value.name == name);
            if let Some(id) = obsolete.remove(&name) {
                if pages.by_id(&id).is_some() {
                    let child = self
                        .source
                        .processing
                        .children
                        .get_mut(&name)
                        .ok_or("Missing calculated curve.")?;
                    child.clone_from(&id);
                    plot.id.clone_from(&id);
                    plot.sample_revision = Some(next_result_id());
                    pages.replace(plot)?;
                    if selected {
                        active = id;
                    }
                    continue;
                }
                if !selected {
                    self.source.processing.children.insert(name, id);
                    continue;
                }
            }
            if selected {
                active.clone_from(&plot.id);
            }
            pages.publish(plot)?;
        }
        for id in obsolete.into_values() {
            if pages.by_id(&id).is_some() {
                pages.change(ResultPageAction::Delete { id })?;
            }
        }
        if !persist {
            self.source.processing = Page::default();
        }
        pages.replace(self.source)?;
        pages.change(ResultPageAction::Activate { id: active })?;
        if persist {
            let mut candidate = editor.sheet.clone();
            let saved = &pages
                .by_id(&old.id)
                .ok_or("Missing source diagram.")?
                .processing
                .definitions;
            candidate.set_saved_curves(old.processing.key(old.domain), saved.clone())?;
            if editor.native_file {
                tiara_circuit::schematic_file::validate_write(&candidate)
                    .map_err(|why| why.to_string())?;
            }
            editor.sheet = candidate;
            pages.bind_formulas(&old.id, DocumentContext::capture(editor));
        }
        editor.result_pages = pages;
        Ok(())
    }
}
