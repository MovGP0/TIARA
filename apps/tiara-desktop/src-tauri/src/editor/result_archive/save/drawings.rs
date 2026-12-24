use serde::Deserialize;
use std::sync::Arc;
use tiara_core::diagram_persistence::tdr::{
    self, ChartDrawing, ChartGeometry, ChartPen, FigureEdit,
};

use super::super::{ArchivedPlot, figures};
use super::presentation::{native_color, native_pen_style};
use crate::{AnalysisStatus, DrawingKind, DrawingPen, Editor};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArchiveDrawing {
    kind: DrawingKind,
    pen: DrawingPen,
    anchor: Option<usize>,
    points: Vec<[f64; 2]>,
    pixels: Vec<[i32; 2]>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum ArchiveFigureAction {
    Insert {
        drawing: ArchiveDrawing,
    },
    Move {
        index: usize,
        points: Vec<[f64; 2]>,
        pixels: Vec<[i32; 2]>,
    },
    Pen {
        index: usize,
        pen: DrawingPen,
    },
    Delete {
        index: usize,
    },
}

fn chart_pen(pen: &DrawingPen) -> Result<ChartPen, String> {
    pen.validate()?;
    Ok(ChartPen {
        color: native_color(pen.color.as_deref())?,
        style: native_pen_style(pen.line_style),
        width: u32::from(pen.line_width),
    })
}

fn check_points(points: &[[f64; 2]], pixels: &[[i32; 2]], free: bool) -> Result<(), String> {
    if points.len() < 2
        || points.len() != pixels.len()
        || points
            .iter()
            .flatten()
            .any(|v| !v.is_finite() || (free && !(0.0..=1.0).contains(v)))
    {
        return Err("Invalid drawing coordinates. Keep free drawings on the page.".into());
    }
    Ok(())
}

impl ArchiveDrawing {
    fn native(
        &self,
        plot: usize,
        curve_id: impl FnOnce(usize) -> Option<u32>,
    ) -> Result<ChartDrawing, String> {
        let curve = match self.anchor {
            Some(i) => Some(curve_id(i).ok_or("Missing drawing curve.")?),
            None if plot == 0 => None,
            None => return Err("Select a curve to draw on a secondary diagram.".into()),
        };
        check_points(&self.points, &self.pixels, curve.is_none())?;
        let geometry = match self.kind {
            DrawingKind::Circle => ChartGeometry::Circle {
                corners: self
                    .points
                    .as_slice()
                    .try_into()
                    .map_err(|_| "A circle needs two corners.")?,
                pixels: self
                    .pixels
                    .as_slice()
                    .try_into()
                    .map_err(|_| "A circle needs two pixels.")?,
            },
            DrawingKind::Line => ChartGeometry::Line {
                capacity: u32::try_from(self.points.len())
                    .map_err(|_| "Too many vertices.")?
                    .max(50),
                pixels: self.pixels.clone(),
                flags: 0,
                position_flag: 1,
                positions: self.points.clone(),
            },
        };
        Ok(ChartDrawing {
            curve,
            geometry,
            pen: chart_pen(&self.pen)?,
        })
    }
}

fn moved(
    drawing: &mut ChartDrawing,
    points: &[[f64; 2]],
    pixels: &[[i32; 2]],
) -> Result<(), String> {
    check_points(points, pixels, drawing.curve.is_none())?;
    match &mut drawing.geometry {
        ChartGeometry::Circle {
            corners,
            pixels: old,
        } if points.len() == 2 => {
            corners.copy_from_slice(points);
            old.copy_from_slice(pixels);
        }
        ChartGeometry::Line {
            positions,
            pixels: old,
            ..
        } if points.len() == positions.len() => {
            positions.copy_from_slice(points);
            old.copy_from_slice(pixels);
        }
        _ => return Err("The drawing vertices have changed.".into()),
    }
    Ok(())
}

fn apply(
    archive: &tdr::Archive<'_>,
    page: u32,
    plots: &[ArchivedPlot],
    plot: usize,
    action: &ArchiveFigureAction,
) -> Result<Vec<u8>, String> {
    let owner = plots
        .get(plot)
        .filter(|p| p.digital.is_none())
        .ok_or("Select an analog diagram.")?;
    let encode =
        |edit| tdr::encode_figures(archive, page, &[edit]).map_err(|error| error.to_string());
    let index = match action {
        ArchiveFigureAction::Insert { drawing } => {
            let new = drawing.native(plot, |i| owner.curves.get(i).map(|c| c.native_curve))?;
            return encode(FigureEdit::Insert(&new));
        }
        ArchiveFigureAction::Move { index, .. }
        | ArchiveFigureAction::Pen { index, .. }
        | ArchiveFigureAction::Delete { index } => *index,
    };
    // A text or layout edit can shift native object indexes. Resolve the
    // displayed ordinal against the current draft after every such edit.
    let figure = archive
        .chart_figures()
        .map_err(|e| e.to_string())?
        .into_iter()
        .filter(|f| {
            f.page == Some(page) && figures::binding(plots, f).is_some_and(|(i, _)| i == plot)
        })
        .nth(index)
        .ok_or("The drawing is no longer on this diagram.")?;
    let object_index = figure.object_index;
    let mut drawing = figure.drawing;
    match action {
        ArchiveFigureAction::Move { points, pixels, .. } => moved(&mut drawing, points, pixels)?,
        ArchiveFigureAction::Pen { pen, .. } => drawing.pen = chart_pen(pen)?,
        ArchiveFigureAction::Delete { .. } => return encode(FigureEdit::Delete { object_index }),
        ArchiveFigureAction::Insert { .. } => unreachable!(),
    }
    encode(FigureEdit::Replace {
        object_index,
        drawing: &drawing,
    })
}

impl Editor {
    /// Stage one accepted figure transaction against its owning page.
    /// # Errors
    /// Rejects stale requests, invalid geometry and out-of-page references.
    pub fn stage_result_archive_figure(
        &mut self,
        page_id: &str,
        index: usize,
        revision: u32,
        action: &ArchiveFigureAction,
    ) -> Result<AnalysisStatus, String> {
        let source = self.archive_page(page_id)?;
        if source.figure_revision != revision {
            return Err("The diagram drawings have changed. Try again.".into());
        }
        let page = source.native_page;
        let archive = tdr::decode(&source.draft).map_err(|e| e.to_string())?;
        let bytes = apply(&archive, page, &source.plots, index, action)?;
        let items = tdr::decode(&bytes)
            .and_then(|a| a.chart_figures())
            .map_err(|e| e.to_string())?
            .into_iter()
            .filter(|f| f.page == Some(page))
            .collect();
        let projected = figures::project(&source.plots, items);
        let saved = source.bytes.clone();
        let bytes: Arc<[u8]> = bytes.into();
        self.result_pages.update_archive(&saved, |entry, _, _| {
            entry.draft = bytes.clone();
            if entry.native_page == page {
                entry.figure_revision = revision.wrapping_add(1);
                for (p, drawings) in entry.plots.iter_mut().zip(&projected) {
                    p.saved_figures.clone_from(drawings);
                }
            }
        });
        Ok(self.analysis_status())
    }
}

pub(super) fn on_computed(
    bytes: Vec<u8>,
    items: &[(usize, ArchiveDrawing)],
) -> Result<Vec<u8>, String> {
    if items.is_empty() {
        return Ok(bytes);
    }
    let archive = tdr::decode(&bytes).map_err(|e| e.to_string())?;
    let pages = archive.chart_pages().map_err(|e| e.to_string())?;
    let [page] = pages.as_slice() else {
        return Err("Expected one computed diagram page.".into());
    };
    let drawings = items
        .iter()
        .map(|(index, drawing)| {
            let group = page
                .coordinates
                .get(*index)
                .ok_or("Missing drawing diagram.")?;
            drawing.native(*index, |i| group.curves.get(i).map(|c| c.id))
        })
        .collect::<Result<Vec<_>, String>>()?;
    let edits = drawings.iter().map(FigureEdit::Insert).collect::<Vec<_>>();
    tdr::encode_figures(&archive, page.id, &edits).map_err(|e| e.to_string())
}
