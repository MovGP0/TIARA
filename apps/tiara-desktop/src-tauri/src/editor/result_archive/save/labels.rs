//! Map accepted diagram edits onto native text. Only the format adapter
//! knows how to allocate IDs and update the underlying records.
use super::super::{display_color, project_font, text};
use super::{
    Editor,
    presentation::{NativeFont, native_color},
    tdr,
};
use crate::ResultTextDraft;
use serde::Deserialize;
use std::sync::Arc;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArchiveLabel {
    pub draft: ResultTextDraft,
    pub position: [f64; 2],
    pub row: usize,
    pub anchor: Option<usize>,
    pub point_to: Option<[f64; 2]>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum ArchiveTextAction {
    Insert {
        label: ArchiveLabel,
    },
    Move {
        id: u32,
        position: [f64; 2],
    },
    Edit {
        id: u32,
        draft: ResultTextDraft,
    },
    Point {
        id: u32,
        anchor: usize,
        row: usize,
        position: [f64; 2],
        #[serde(rename = "pointTo")]
        point_to: [f64; 2],
    },
    Delete {
        id: u32,
    },
}

fn validate(draft: &ResultTextDraft, content_type: u8) -> Result<(), String> {
    let accepted = draft.prepare()?;
    if accepted != text::interpret(&draft.body, content_type)?.1 {
        return Err(
            "The native diagram would display this formatting differently. Check TINA formatting."
                .into(),
        );
    }
    Ok(())
}

impl ArchiveLabel {
    pub(super) fn check_owner(&self, index: usize, curve_row: Option<usize>) -> Result<(), String> {
        if self.anchor.is_some() {
            if curve_row != Some(self.row) {
                return Err("The selected curve no longer belongs to this diagram row.".into());
            }
        } else if self.point_to.is_some() {
            return Err("A diagram pointer requires a curve.".into());
        } else if index != 0 || self.row != 0 {
            return Err(
                "Free TDR text belongs to the page. Place it on the first diagram and first row."
                    .into(),
            );
        }
        Ok(())
    }

    fn insert<'a>(
        &'a self,
        font: &'a NativeFont,
        curve: Option<u32>,
    ) -> Result<tdr::TextEdit<'a>, String> {
        validate(&self.draft, 0)?;
        let background = self
            .draft
            .background
            .as_deref()
            .map(|value| native_color(Some(value)))
            .transpose()?;
        Ok(tdr::TextEdit::Insert(tdr::NewChartText {
            anchor: curve.map(|curve| tdr::TextAnchor {
                curve,
                point_to: self.point_to,
            }),
            body: &self.draft.body,
            font: font.as_font(),
            position: self.position,
            background,
            border: u32::from(self.draft.border),
        }))
    }
}

pub(super) fn on_computed(
    bytes: Vec<u8>,
    labels: &[(usize, ArchiveLabel)],
) -> Result<Vec<u8>, String> {
    if labels.is_empty() {
        return Ok(bytes);
    }
    let archive = tdr::decode(&bytes).map_err(|error| error.to_string())?;
    // Chart generation preserves plot and curve order. A signal ID can be
    // shared by multiple plots, so bind only after native object allocation.
    let pages = archive.chart_pages().map_err(|error| error.to_string())?;
    let [page] = pages.as_slice() else {
        return Err("Expected one computed TDR page.".into());
    };
    let fonts = labels
        .iter()
        .map(|(_, label)| NativeFont::from_view(&label.draft.font))
        .collect::<Result<Vec<_>, _>>()?;
    let edits = labels
        .iter()
        .zip(&fonts)
        .map(|((index, label), font)| {
            let curve = label
                .anchor
                .map(|i| {
                    page.coordinates
                        .get(*index)
                        .and_then(|group| group.curves.get(i))
                        .map(|c| c.id)
                        .ok_or("Missing computed TDR curve.")
                })
                .transpose()?;
            label.insert(font, curve)
        })
        .collect::<Result<Vec<_>, _>>()?;
    tdr::encode_text(&archive, page.id, &edits)
        .map(|(data, _)| data)
        .map_err(|error| error.to_string())
}

fn patch(
    archive: &tdr::Archive<'_>,
    page: u32,
    id: u32,
    draft: &ResultTextDraft,
) -> Result<Vec<u8>, String> {
    let old = archive
        .chart_text()
        .map_err(|error| error.to_string())?
        .into_iter()
        .find(|label| label.id == id && label.page == Some(page))
        .ok_or("Missing diagram text.")?;
    validate(draft, old.content_type)?;
    let body = old
        .lines
        .iter()
        .map(|line| line.text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    if old.content_type != 0 && draft.body != body {
        return Err("The contents of interpreter labels cannot be edited.".into());
    }
    let font = NativeFont::changed(old.font, &project_font(old.font), &draft.font)?;
    let background = match draft.background.as_deref() {
        None if old.background_mode == 1 && display_color(old.background_color).is_some() => {
            Some((0, old.background_color))
        }
        Some(color)
            if old.background_mode != 1
                || display_color(old.background_color).as_deref() != Some(color) =>
        {
            Some((1, native_color(Some(color))?))
        }
        _ => None,
    };
    if old.curve.is_some() && !draft.border {
        return Err("Linked TDR labels require a border.".into());
    }
    let border = (draft.border != (old.border != 0 || old.curve.is_some()))
        .then_some(u32::from(draft.border));
    let patch = tdr::TextPatch {
        body: (body != draft.body).then_some(draft.body.as_str()),
        font: font.as_ref().map(NativeFont::as_font),
        border,
        background,
        position: None,
        anchor: None,
    };
    tdr::encode_text(archive, page, &[tdr::TextEdit::Update { id, patch }])
        .map(|(data, _)| data)
        .map_err(|error| error.to_string())
}

fn curve_owner(plot: &super::super::ArchivedPlot, index: usize) -> Result<(u32, usize), String> {
    let curve = plot.curves.get(index).ok_or("Missing analog curve.")?;
    let row = if plot.saved_rows.is_empty() {
        0
    } else {
        plot.saved_rows
            .iter()
            .position(|row| row.indexes.contains(&index))
            .ok_or("Missing diagram row.")?
    };
    Ok((curve.native_curve, row))
}

impl Editor {
    /// Update the shared native draft and return the affected object ID.
    /// # Errors
    /// Refuses edits to other plots and changes that cannot be reopened faithfully.
    pub fn stage_result_archive_text(
        &mut self,
        page_id: &str,
        index: usize,
        action: &ArchiveTextAction,
    ) -> Result<u32, String> {
        let source = self.archive_page(page_id)?;
        let page = source.native_page;
        let plot = source.plots.get(index).ok_or("Missing diagram.")?;
        let archive = tdr::decode(&source.draft).map_err(|error| error.to_string())?;
        let encode =
            |edit| tdr::encode_text(&archive, page, &[edit]).map_err(|error| error.to_string());
        let (bytes, id) = match action {
            ArchiveTextAction::Insert { label } => {
                let owner = label.anchor.map(|i| curve_owner(plot, i)).transpose()?;
                label.check_owner(index, owner.map(|(_, row)| row))?;
                let font = NativeFont::from_view(&label.draft.font)?;
                let (bytes, ids) = encode(label.insert(&font, owner.map(|(curve, _)| curve))?)?;
                (bytes, ids[0])
            }
            ArchiveTextAction::Move { id, .. }
            | ArchiveTextAction::Point { id, .. }
            | ArchiveTextAction::Edit { id, .. }
            | ArchiveTextAction::Delete { id }
                if !plot.saved_text.iter().any(|label| label.id == *id) =>
            {
                return Err("That text no longer belongs to this diagram.".into());
            }
            ArchiveTextAction::Point {
                id,
                anchor,
                row,
                position,
                point_to,
            } => {
                let (curve, owner) = curve_owner(plot, *anchor)?;
                if owner != *row
                    || !plot
                        .saved_text
                        .iter()
                        .any(|label| label.id == *id && label.row == owner)
                {
                    return Err("Select a curve in the same diagram row as the label.".into());
                }
                let patch = tdr::TextPatch {
                    position: Some(*position),
                    anchor: Some(tdr::TextAnchor {
                        curve,
                        point_to: Some(*point_to),
                    }),
                    ..Default::default()
                };
                (encode(tdr::TextEdit::Update { id: *id, patch })?.0, *id)
            }
            ArchiveTextAction::Move { id, position } => {
                let patch = tdr::TextPatch {
                    position: Some(*position),
                    ..Default::default()
                };
                (encode(tdr::TextEdit::Update { id: *id, patch })?.0, *id)
            }
            ArchiveTextAction::Edit { id, draft } => (patch(&archive, page, *id, draft)?, *id),
            ArchiveTextAction::Delete { id } => (encode(tdr::TextEdit::Delete { id: *id })?.0, *id),
        };
        if bytes != source.draft.as_ref() {
            let labels = tdr::decode(&bytes)
                .and_then(|draft| draft.chart_text())
                .map_err(|error| error.to_string())?
                .into_iter()
                .filter(|label| label.page == Some(page))
                .collect();
            let projected = text::project(&source.plots, labels)?;
            let saved = source.bytes.clone();
            let bytes: Arc<[u8]> = bytes.into();
            self.result_pages.update_archive(&saved, |entry, _, _| {
                entry.draft = bytes.clone();
                if entry.native_page == page {
                    for (plot, items) in entry.plots.iter_mut().zip(&projected) {
                        plot.saved_text.clone_from(items);
                    }
                }
            });
        }
        Ok(id)
    }
}
