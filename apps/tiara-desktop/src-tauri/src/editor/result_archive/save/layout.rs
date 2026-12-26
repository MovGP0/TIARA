use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use serde::Deserialize;
use tiara_core::diagram_persistence::tdr::{self, AxisEdit, ChartRow, NewChartAxis};

use super::super::{ArchivedPlot, ArchivedResult, axis_label, project_pages};
use super::computed::ComputedArchiveRow;
use super::presentation::{ComputedAxis, caption_edit};
use crate::{AnalysisStatus, Editor};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArchiveLayout {
    plot: usize,
    rows: Vec<ComputedArchiveRow>,
}

struct Row<'a> {
    curves: Vec<u32>,
    x: ComputedAxis,
    y: ComputedAxis,
    source: [&'a tdr::ChartAxis<'a>; 2],
}

fn edit<'a>(native: &tdr::ChartAxis<'_>, axis: NewChartAxis<'a>) -> AxisEdit<'a> {
    let (caption, unit_suffix) = caption_edit(native, &axis_label(native), axis.caption);
    let format = axis.formatting;
    AxisEdit {
        caption,
        unit_suffix,
        mode: Some(axis.mode),
        current_range: Some(axis.current_range),
        saved_range: Some(axis.saved_range),
        divisions: Some(format.divisions),
        number_format: Some(format.number_format),
        divide_by_factor: Some(format.divide_by_factor),
        precision: Some(format.precision),
        caption_font: Some(format.caption_font),
        number_font: Some(format.number_font),
    }
}

fn bind<'a>(
    plot: &ArchivedPlot,
    group: &tdr::ChartCoordinates<'_>,
    axes: &BTreeMap<u32, &'a tdr::ChartAxis<'a>>,
    row: ComputedArchiveRow,
) -> Result<Row<'a>, String> {
    let curves = row
        .indexes
        .iter()
        .map(|&index| {
            plot.curves
                .get(index)
                .map(|curve| curve.native_curve)
                .ok_or("The diagram row refers to a missing curve.")
        })
        .collect::<Result<Vec<_>, _>>()?;
    let first = row
        .indexes
        .first()
        .and_then(|&index| group.curves.get(index))
        .ok_or("An archive row needs a source curve.")?;
    let find_axis = |id| {
        axes.get(&id)
            .copied()
            .ok_or("Missing source axis for a diagram row.")
    };
    let x = find_axis(first.x_axis)?;
    let y = find_axis(first.y_axis)?;
    Ok(Row {
        curves,
        x: ComputedAxis::with_template(row.x, row.unzoomed_x, Some(x))?,
        y: ComputedAxis::with_template(row.y, row.unzoomed_y, Some(y))?,
        source: [x, y],
    })
}

fn rebind(
    bytes: &[u8],
    archive: &ArchivedResult,
    plot: &ArchivedPlot,
    layout: ArchiveLayout,
) -> Result<Vec<u8>, String> {
    let draft = tdr::decode(bytes).map_err(|error| error.to_string())?;
    let pages = draft.chart_pages().map_err(|error| error.to_string())?;
    let group = pages
        .iter()
        .find(|page| page.id == archive.native_page)
        .and_then(|page| page.coordinates.get(plot.native_group))
        .ok_or("The archived coordinate system no longer exists.")?;
    if plot.digital.is_some()
        || !plot
            .curves
            .iter()
            .map(|curve| curve.native_curve)
            .eq(group.curves.iter().map(|curve| curve.id))
    {
        return Err(
            "Only a complete analog diagram with independent rows can be rearranged.".into(),
        );
    }
    let axes: BTreeMap<_, _> = group.axes.iter().map(|axis| (axis.id, axis)).collect();
    let rows = layout
        .rows
        .into_iter()
        .map(|row| bind(plot, group, &axes, row))
        .collect::<Result<Vec<_>, _>>()?;
    let bindings = rows
        .iter()
        .map(|row| {
            let [x, y] = row.source;
            Ok::<_, String>(ChartRow {
                curves: row.curves.clone(),
                x: edit(x, row.x.chart(0, x.decibels)?),
                y: edit(y, row.y.chart(1, y.decibels)?),
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    tdr::encode_layout(&draft, group.id, &bindings).map_err(|error| error.to_string())
}

impl Editor {
    /// Stage a whole page together, retaining the shared draft for Save and Save As.
    ///
    /// # Errors
    /// Rejects stale pages, partial coordinate systems, duplicate or invalid
    /// row bindings and layouts that cannot be projected back onto the page.
    pub fn stage_result_archive_layout(
        &mut self,
        page_id: &str,
        layouts: Vec<ArchiveLayout>,
    ) -> Result<AnalysisStatus, String> {
        if self
            .result_pages
            .current()
            .is_none_or(|run| run.id != page_id)
        {
            return Err("The result page is no longer active.".into());
        }
        let archive = self.archive_page(page_id)?;
        let mut bytes = archive.draft.clone();
        let mut changed = BTreeSet::new();
        for layout in layouts {
            let plot = archive
                .plots
                .get(layout.plot)
                .ok_or("The result diagram no longer exists.")?;
            if !changed.insert(plot.native_group) {
                return Err("A diagram has more than one layout request.".into());
            }
            bytes = rebind(&bytes, archive, plot, layout)?.into();
        }
        if changed.is_empty() {
            return Err("Select a diagram layout to change.".into());
        }
        let page = archive.native_page;
        let projection = project_pages(
            archive.path.as_deref().map(std::path::Path::to_path_buf),
            bytes.to_vec(),
        )?
        .into_iter()
        .filter_map(|run| run.archive)
        .find(|result| result.native_page == page)
        .ok_or("The changed diagram page could not be reopened.")?;
        if projection.plots.len() != archive.plots.len() {
            return Err("The changed layout would alter the number of diagrams.".into());
        }
        let source = archive.bytes.clone();
        self.result_pages.update_archive(&source, |entry, _, _| {
            entry.draft = Arc::clone(&bytes);
            if entry.native_page == page {
                entry.plots.clone_from(&projection.plots);
            }
        });
        Ok(self.analysis_status())
    }
}
