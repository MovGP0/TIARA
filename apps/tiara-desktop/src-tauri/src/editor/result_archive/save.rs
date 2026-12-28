use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Arc;

use serde::Deserialize;
use tiara_core::diagram_persistence::tdr::{self, PresentationEdit};

use super::{ArchivedResult, prepare_pages};
use crate::editor::output_path::same_destination;
use crate::{AnalysisStatus, AxisPresentation, CurvePresentation, Editor, Workspace};

mod computed;
mod curves;
mod drawings;
pub use drawings::{ArchiveDrawing, ArchiveFigureAction};
mod view;
pub use view::ArchiveView;
mod labels;
mod layout;
pub use labels::{ArchiveLabel, ArchiveTextAction};
mod presentation;
pub use computed::{ComputedArchivePlot, EncodedComputedArchiveSave, PreparedComputedArchiveSave};
pub use layout::ArchiveLayout;
use presentation::{axis_edit, legacy_bytes, pen_edit};

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ArchiveAxis {
    X,
    Y,
    RowX(usize),
    RowY(usize),
    /// The native Y-axis ID, independent of lane order and display captions.
    Lane(u32),
}

fn check_lane_edit(
    native: &tdr::ChartAxis<'_>,
    previous: &AxisPresentation,
    accepted: &AxisPresentation,
) -> Result<(), String> {
    let format = super::SavedAxisFormatting::from(native);
    // States are symbols, not numbers. The 0..1 UI range is a placeholder
    // and must never overwrite the native range or scale of a logic lane.
    let mut expected = AxisPresentation {
        lower: 0.0,
        upper: 1.0,
        scale: crate::result_axis::AxisScale::Linear,
        divisions: format.divisions,
        precision: format.precision,
        number_format: format.number_format,
        divide_by_factor: format.divide_by_factor,
        title: super::axis_label(native),
        axis_font: format.axis_font,
        number_font: format.number_font,
        manual_scale: true,
    };
    if previous != &expected {
        return Err("The digital lane properties changed. Reopen its axis properties.".into());
    }
    expected.title.clone_from(&accepted.title);
    expected.axis_font.clone_from(&accepted.axis_font);
    expected.number_font.clone_from(&accepted.number_font);
    if accepted != &expected {
        return Err("Digital lanes support caption and font edits only.".into());
    }
    Ok(())
}

/// A snapshot of one open archive while Save As displays the native picker.
#[derive(Debug, Clone)]
pub struct PreparedResultArchiveSave {
    page_id: String,
    path: Option<Arc<Path>>,
    saved: Arc<[u8]>,
    draft: Arc<[u8]>,
}

impl PreparedResultArchiveSave {
    #[must_use]
    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    fn is_current(&self, archive: &ArchivedResult) -> bool {
        Arc::ptr_eq(&self.saved, &archive.bytes) && Arc::ptr_eq(&self.draft, &archive.draft)
    }
}

impl Editor {
    fn archive_page(&self, page_id: &str) -> Result<&ArchivedResult, String> {
        self.result_pages
            .by_id(page_id)
            .and_then(|run| run.archive.as_ref())
            .ok_or_else(|| "Select a page from an open TINA diagram archive.".into())
    }

    pub(in crate::editor) fn stage_archive_title(&mut self, title: &str) -> Result<(), String> {
        let Some(run) = self.result_pages.current() else {
            return Ok(());
        };
        let Some(archive) = &run.archive else {
            return Ok(());
        };
        let current = archive.draft.clone();
        let draft = tdr::decode(&current).map_err(|error| error.to_string())?;
        let pages = draft.chart_pages().map_err(|error| error.to_string())?;
        let page = pages
            .iter()
            .find(|page| page.id == archive.native_page)
            .ok_or("The diagram page no longer belongs to the archive.")?;
        // An unchanged label, including an unnamed page's fallback, keeps the
        // exact original ANSI field.
        let stored = super::legacy_text(page.title);
        if title == stored || (stored.trim().is_empty() && title == run.title) {
            return Ok(());
        }
        let title = legacy_bytes(title)?;
        let edits = [PresentationEdit::PageTitle {
            id: archive.native_page,
            title: &title,
        }];
        self.commit_archive_draft(&archive.bytes.clone(), &current, &draft, &edits)
    }

    /// Commits the accepted fields to the native axis shared by this plot.
    ///
    /// # Errors
    /// Refuses a stale or unrelated axis, invalid properties and unsupported wire values.
    pub fn stage_result_archive_axis(
        &mut self,
        page_id: &str,
        plot: usize,
        axis: ArchiveAxis,
        previous: &AxisPresentation,
        presentation: AxisPresentation,
    ) -> Result<(), String> {
        let accepted = presentation.validated()?;
        let archive = self.archive_page(page_id)?;
        let plot = archive
            .plots
            .get(plot)
            .ok_or("The result diagram no longer exists.")?;
        let binding = match axis {
            ArchiveAxis::RowX(row) | ArchiveAxis::RowY(row) => {
                &plot
                    .saved_rows
                    .get(row)
                    .ok_or("The saved diagram row no longer exists.")?
                    .axes
            }
            ArchiveAxis::Lane(id) => {
                let lane = plot
                    .digital
                    .as_ref()
                    .and_then(|lanes| lanes.iter().find(|lane| lane.y_axis == id))
                    .ok_or("The selected digital lane does not belong to this diagram.")?;
                if lane.shared_axis {
                    return Err("The digital lane shares its axis with another curve.".into());
                }
                &plot.axes
            }
            ArchiveAxis::X | ArchiveAxis::Y if plot.saved_rows.is_empty() => &plot.axes,
            _ => return Err("Select a saved diagram row before editing its axes.".into()),
        };
        let id = match axis {
            ArchiveAxis::Lane(id) => id,
            ArchiveAxis::X | ArchiveAxis::RowX(_) => binding.x_axis,
            ArchiveAxis::Y | ArchiveAxis::RowY(_) => {
                binding.y_axis.ok_or("This diagram has no shared Y axis.")?
            }
        };
        let current = archive.draft.clone();
        let draft = tdr::decode(&current).map_err(|error| error.to_string())?;
        let pages = draft.chart_pages().map_err(|error| error.to_string())?;
        let native = pages
            .iter()
            .find(|page| page.id == archive.native_page)
            .into_iter()
            .flat_map(|page| &page.coordinates)
            .flat_map(|group| &group.axes)
            .find(|axis| axis.id == id)
            .ok_or("The axis no longer belongs to this page.")?;
        if matches!(axis, ArchiveAxis::Lane(_)) {
            check_lane_edit(native, previous, &accepted)?;
        }
        let edit = axis_edit(native, previous, &accepted)?;
        self.commit_archive_draft(
            &archive.bytes.clone(),
            &current,
            &draft,
            &[PresentationEdit::Axis {
                id,
                edit: edit.as_edit(),
            }],
        )
    }

    /// Applies presentation edits atomically to the selected curves or lanes.
    ///
    /// # Errors
    /// Refuses stale selections, invalid pen values or a malformed source archive.
    pub fn stage_result_archive_pens(
        &mut self,
        page_id: &str,
        plot: usize,
        curves: &[usize],
        previous: &CurvePresentation,
        presentation: CurvePresentation,
    ) -> Result<(), String> {
        let accepted = presentation.validated()?;
        let pen = pen_edit(previous, &accepted)?;
        let archive = self.archive_page(page_id)?;
        let plot = archive
            .plots
            .get(plot)
            .ok_or("The result diagram no longer exists.")?;
        let ids = curves
            .iter()
            .map(|&index| {
                plot.native_curve(index)
                    .ok_or("A selected curve no longer exists.")
            })
            .collect::<Result<BTreeSet<_>, _>>()?;
        let first = curves
            .first()
            .and_then(|&i| plot.native_curve(i))
            .ok_or("Select a curve first.")?;
        let source = archive.bytes.clone();
        let current = archive.draft.clone();
        let page = archive.native_page;
        let settings = curves::encode_settings(archive, first, &ids, previous, &accepted)?;
        let draft =
            tdr::decode(settings.as_deref().unwrap_or(&current)).map_err(|why| why.to_string())?;
        let mut view = draft
            .chart_pages()
            .map_err(|why| why.to_string())?
            .into_iter()
            .find(|p| p.id == page)
            .ok_or("Missing diagram page.")?
            .view;
        let mut edits = Vec::new();
        for id in ids {
            if accepted.visible {
                view.hidden.remove(&id);
            } else {
                view.hidden.insert(id);
            }
            if let Some(edit) = pen {
                edits.push(PresentationEdit::CurvePen { id, edit });
            }
        }
        edits.push(PresentationEdit::PageView {
            id: page,
            view: &view,
        });
        self.commit_archive_draft(&source, &current, &draft, &edits)
    }

    fn commit_archive_draft(
        &mut self,
        source: &Arc<[u8]>,
        current: &[u8],
        draft: &tdr::Archive<'_>,
        edits: &[PresentationEdit<'_>],
    ) -> Result<(), String> {
        let bytes = tdr::encode_edited(draft, edits).map_err(|error| error.to_string())?;
        if bytes != current {
            let bytes: Arc<[u8]> = bytes.into();
            self.result_pages
                .update_archive(source, |archive, _, _| archive.draft = bytes.clone());
        }
        Ok(())
    }

    /// Captures the whole imported archive owning the selected page.
    ///
    /// # Errors
    /// Refuses a missing page or a result with no native archive.
    pub fn prepare_result_archive_save(
        &self,
        page_id: &str,
    ) -> Result<PreparedResultArchiveSave, String> {
        let archive = self.archive_page(page_id)?;
        Ok(PreparedResultArchiveSave {
            page_id: page_id.into(),
            path: archive.path.clone(),
            saved: archive.bytes.clone(),
            draft: archive.draft.clone(),
        })
    }

    fn finish_result_archive_save(
        &mut self,
        prepared: &PreparedResultArchiveSave,
        destination: &Path,
    ) -> Result<AnalysisStatus, String> {
        if !prepared.is_current(self.archive_page(&prepared.page_id)?) {
            return Err("The result archive changed while the save dialog was open.".into());
        }
        if let Some(path) = prepared.path() {
            verify_archive_destination(path, &prepared.saved, destination)?;
        }
        // Prepare the replacement presentation before any filesystem mutation.
        let mut projections = prepare_pages(destination.into(), prepared.draft.to_vec())?
            .into_iter()
            .filter_map(|run| {
                run.archive
                    .map(|archive| (archive.native_page, (archive, run.title, run.summary)))
            })
            .collect::<BTreeMap<_, _>>();
        tiara_formats::atomic_file::write(destination, &prepared.draft)
            .map_err(|error| format!("The diagram archive could not be saved: {error}"))?;
        self.result_pages
            .update_archive(&prepared.saved, |archive, title, summary| {
                if let Some((saved, saved_title, saved_summary)) =
                    projections.remove(&archive.native_page)
                {
                    let revision = archive.figure_revision;
                    *archive = saved;
                    archive.figure_revision = revision;
                    *title = saved_title;
                    *summary = saved_summary;
                }
            });
        Ok(self.analysis_status())
    }
}

fn verify_archive_destination(
    saved_path: &Path,
    saved: &[u8],
    destination: &Path,
) -> Result<(), String> {
    let same_target = destination == saved_path
        || (saved_path.try_exists().map_err(|error| error.to_string())?
            && same_destination(saved_path, destination)?);
    if same_target {
        let disk = std::fs::read(destination)
            .map_err(|error| format!("The original diagram archive could not be read: {error}"))?;
        if disk.as_slice() != saved {
            return Err("The diagram archive changed on disk. Use Save As to keep your edits in a different file.".into());
        }
    }
    Ok(())
}

impl Workspace {
    /// Writes an imported archive and updates the source of all its open pages.
    ///
    /// # Errors
    /// Refuses replacements of open circuits, stale archives and failed file operations.
    pub fn finish_result_archive_save(
        &mut self,
        prepared: &PreparedResultArchiveSave,
        destination: &Path,
    ) -> Result<AnalysisStatus, String> {
        self.protect_output_path(destination)?;
        self.active_mut()
            .finish_result_archive_save(prepared, destination)
    }
}
