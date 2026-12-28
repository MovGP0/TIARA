use serde::{Deserialize, Serialize};
use tiara_core::diagram_persistence::tdr::{self, PageView, PresentationEdit};

use super::super::ArchivedPlot;
use super::ComputedArchivePlot;
use crate::Editor;

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArchiveView {
    pub show_axes: bool,
    pub show_grid: bool,
    pub adjust: [bool; 2],
}

impl Default for ArchiveView {
    fn default() -> Self {
        Self {
            show_axes: true,
            show_grid: true,
            adjust: [false; 2],
        }
    }
}

impl ArchiveView {
    const fn apply(self, target: &mut PageView) {
        target.show_axes = self.show_axes;
        target.show_grid = self.show_grid;
        target.adjust = self.adjust;
    }
}

impl ArchivedPlot {
    pub(super) fn native_curve(&self, index: usize) -> Option<u32> {
        self.digital.as_ref().map_or_else(
            || self.curves.get(index).map(|curve| curve.native_curve),
            |lanes| lanes.get(index).map(|lane| lane.native_curve),
        )
    }

    pub(in crate::editor::result_archive) fn restore_view(&mut self, view: &PageView) {
        self.saved_view = ArchiveView {
            show_axes: view.show_axes,
            show_grid: view.show_grid,
            adjust: view.adjust,
        };
        let count = self.digital.as_ref().map_or(self.curves.len(), Vec::len);
        self.saved_hidden = (0..count)
            .filter(|&i| {
                self.native_curve(i)
                    .is_some_and(|id| view.hidden.contains(&id))
            })
            .collect();
    }
}

impl Editor {
    /// Stage a visibility change without converting the original pen or title.
    /// # Errors
    /// Rejects stale page, plot and trace indexes.
    pub fn stage_result_archive_visibility(
        &mut self,
        page_id: &str,
        plot: usize,
        curve: usize,
        visible: bool,
    ) -> Result<(), String> {
        self.stage_archive_curves(page_id, plot, &[curve], visible)
    }

    pub(in crate::editor) fn stage_archive_curves(
        &mut self,
        page_id: &str,
        plot: usize,
        curves: &[usize],
        visible: bool,
    ) -> Result<(), String> {
        let panel = self
            .archive_page(page_id)?
            .plots
            .get(plot)
            .ok_or("The selected diagram no longer exists.")?;
        let ids = curves
            .iter()
            .map(|&curve| {
                panel
                    .native_curve(curve)
                    .ok_or("The selected trace no longer exists.")
            })
            .collect::<Result<Vec<_>, _>>()?;
        self.stage_archive_view_change(page_id, |view, _| {
            for &id in &ids {
                if visible {
                    view.hidden.remove(&id);
                } else {
                    view.hidden.insert(id);
                }
            }
        })
    }

    /// Stage the page-wide display and rounding settings.
    /// # Errors
    /// Rejects missing or malformed archives and stale pages.
    pub fn stage_result_archive_view(
        &mut self,
        page_id: &str,
        settings: ArchiveView,
    ) -> Result<(), String> {
        self.stage_archive_view_change(page_id, |view, _| settings.apply(view))
    }

    pub(super) fn stage_archive_view_change(
        &mut self,
        page_id: &str,
        change: impl FnOnce(&mut PageView, &mut Vec<PresentationEdit<'_>>),
    ) -> Result<(), String> {
        let archive = self.archive_page(page_id)?;
        let current = archive.draft.clone();
        let draft = tdr::decode(&current).map_err(|error| error.to_string())?;
        let id = archive.native_page;
        let mut view = draft
            .chart_pages()
            .map_err(|e| e.to_string())?
            .into_iter()
            .find(|p| p.id == id)
            .ok_or("Missing diagram page.")?
            .view;
        let mut edits = Vec::new();
        change(&mut view, &mut edits);
        edits.push(PresentationEdit::PageView { id, view: &view });
        self.commit_archive_draft(&archive.bytes.clone(), &current, &draft, &edits)
    }
}

pub(super) struct ComputedView {
    settings: ArchiveView,
    hidden: Vec<(usize, usize)>,
    markers: Vec<(usize, usize, tdr::AnalogOptions)>,
}

impl ComputedView {
    pub(super) fn collect(plots: &[ComputedArchivePlot]) -> Result<Self, String> {
        let settings = plots.first().map_or_default(|p| p.view);
        let mut hidden = Vec::new();
        let mut markers = Vec::new();
        for (index, plot) in plots.iter().enumerate() {
            if plot.view != settings {
                return Err("Use the same display and rounding settings across the page.".into());
            }
            for (curve, style) in plot.curves.iter().enumerate() {
                if style.bus.is_some() {
                    return Err("An analog plot cannot own a digital bus.".into());
                }
                if let Some(options) = style.markers {
                    markers.push((index, curve, options.into()));
                }
                if !style.visible {
                    hidden.push((index, curve));
                }
            }
        }
        Ok(Self {
            settings,
            hidden,
            markers,
        })
    }

    pub(super) fn apply(self, bytes: Vec<u8>) -> Result<Vec<u8>, String> {
        if self.settings == ArchiveView::default()
            && self.hidden.is_empty()
            && self.markers.is_empty()
        {
            return Ok(bytes);
        }
        let archive = tdr::decode(&bytes).map_err(|e| e.to_string())?;
        let pages = archive.chart_pages().map_err(|e| e.to_string())?;
        let [page] = pages.as_slice() else {
            return Err("Expected one computed diagram page.".into());
        };
        let mut view = page.view.clone();
        self.settings.apply(&mut view);
        for (plot, index) in self.hidden {
            let curve = page
                .coordinates
                .get(plot)
                .and_then(|group| group.curves.get(index))
                .ok_or("Missing computed curve.")?;
            view.hidden.insert(curve.id);
        }
        let mut changes = Vec::new();
        for (plot, index, options) in self.markers {
            let curve = page
                .coordinates
                .get(plot)
                .and_then(|g| g.curves.get(index))
                .ok_or("Missing computed curve.")?;
            changes.push((curve.id, options));
        }
        let output = tdr::encode_edited(
            &archive,
            &[PresentationEdit::PageView {
                id: page.id,
                view: &view,
            }],
        )
        .map_err(|e| e.to_string())?;
        if changes.is_empty() {
            return Ok(output);
        }
        let archive = tdr::decode(&output).map_err(|e| e.to_string())?;
        tdr::encode_analog_options(&archive, &changes).map_err(|e| e.to_string())
    }
}
