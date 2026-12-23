use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};
use tiara_circuit::page_setup::PageSetup;
use tiara_circuit::schematic_drawing::{Bounds, PrintItem, place_items};

use super::{Editor, Snapshot, context::DocumentContext, schematic_pictures};
use crate::PageInfo;

static NEXT_PRINT: AtomicU64 = AtomicU64::new(1);

/// Renderer units per grid square, matching `GRID` in the frontend geometry.
const RENDER_UNITS_PER_GRID: f64 = 12.0;

impl schematic_pictures::PictureProjection {
    /// Whether measured SVG bounds contain the whole projected frame, border included.
    fn covered_by(&self, bounds: Bounds) -> bool {
        covered(bounds, self.x, self.y, self.width, self.height)
    }
}
fn covered(bounds: Bounds, x: f64, y: f64, width: f64, height: f64) -> bool {
    let unit = RENDER_UNITS_PER_GRID;
    let left = x * unit;
    let top = y * unit;
    let right = (x + width) * unit;
    let bottom = (y + height) * unit;
    f64::from(bounds.left) <= left + slack(left)
        && f64::from(bounds.top) <= top + slack(top)
        && f64::from(bounds.right) >= right - slack(right)
        && f64::from(bounds.bottom) >= bottom - slack(bottom)
}

/// Allowance for the single-precision measurement of a double-precision frame.
const fn slack(value: f64) -> f64 {
    value.abs().mul_add(1e-6, 0.01)
}

#[derive(Debug)]
pub(super) struct PrintSession {
    id: String,
    revision: Option<String>,
    source: DocumentContext,
    page: PageSetup,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PrintPreviewInfo {
    pub session: String,
    pub document: Snapshot,
    pub page: PageInfo,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PrintMeasurement {
    pub id: u32,
    pub bounds: Bounds,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PrintLayout {
    pub revision: String,
    pub left: f32,
    pub top: f32,
    pub scale: f32,
}

fn token() -> String {
    format!("print-{}", NEXT_PRINT.fetch_add(1, Ordering::Relaxed))
}

impl Editor {
    /// # Errors
    /// Matches the reference component-presence boundary for printing commands.
    pub fn open_print_preview(&mut self, page: PageInfo) -> Result<PrintPreviewInfo, String> {
        if self.sheet.document().parts().is_empty() {
            return Err("Add a component before opening Print Preview.".into());
        }
        let id = token();
        self.printing = Some(PrintSession {
            id: id.clone(),
            revision: None,
            source: DocumentContext::capture(self),
            page: page.setup,
        });
        Ok(PrintPreviewInfo {
            session: id,
            document: self.snapshot(),
            page,
        })
    }

    fn print_session(&self, id: &str, page: &PageSetup) -> Result<&PrintSession, String> {
        let session = self
            .printing
            .as_ref()
            .filter(|session| session.id == id)
            .ok_or("This print preview is no longer active.")?;
        if !session.source.is_current(self) {
            return Err("The circuit or scope changed. Close and reopen Print Preview.".into());
        }
        if &session.page != page {
            return Err("The page settings changed. Close and reopen Print Preview.".into());
        }
        Ok(session)
    }

    /// Uses the shared page-layout engine over complete renderer measurements.
    /// No SVG markup, file path, or circuit data is accepted from the frontend.
    /// # Errors
    /// Refuses stale owners/pages, incomplete IDs, invalid bounds or no print area.
    pub fn layout_print_preview(
        &mut self,
        id: &str,
        page: &PageSetup,
        measured: &[PrintMeasurement],
    ) -> Result<PrintLayout, String> {
        self.print_session(id, page)?;
        if let Some(session) = &mut self.printing {
            session.revision = None;
        }
        let document = self.sheet.document();
        let frames = schematic_pictures::project(document)
            .into_iter()
            .map(|frame| (frame.id, frame))
            .collect::<BTreeMap<_, _>>();
        let titles = super::title_blocks::project(document)
            .into_iter()
            .map(|b| (b.id, b))
            .collect::<BTreeMap<_, _>>();
        let expected = document
            .parts()
            .iter()
            .map(|item| item.id.number())
            .chain(document.wires().iter().map(|item| item.id.number()))
            .chain(document.shapes().iter().map(|item| item.id.number()))
            .chain(document.notes().iter().map(|item| item.id.number()))
            .chain(frames.keys().copied())
            .chain(titles.keys().copied())
            .collect::<BTreeSet<_>>();
        let ids = measured.iter().map(|item| item.id).collect::<BTreeSet<_>>();
        if ids != expected || ids.len() != measured.len() {
            return Err(
                "Print Preview needs one complete measurement for every circuit object.".into(),
            );
        }
        let (_, _, width, height) = page.printable();
        if width <= 0.0 || height <= 0.0 {
            return Err("The page margins leave no printable area.".into());
        }
        let mut items = Vec::with_capacity(measured.len());
        for item in measured {
            let bounds = item.bounds;
            if ![
                bounds.left,
                bounds.top,
                bounds.right,
                bounds.bottom,
                bounds.right - bounds.left,
                bounds.bottom - bounds.top,
            ]
            .into_iter()
            .all(f32::is_finite)
                || bounds.right < bounds.left
                || bounds.bottom < bounds.top
            {
                return Err(format!("Object {} has invalid print bounds.", item.id));
            }
            if frames
                .get(&item.id)
                .is_some_and(|frame| !frame.covered_by(bounds))
            {
                return Err(format!(
                    "Picture {} was measured short of its frame.",
                    item.id
                ));
            }
            if let Some(block) = titles.get(&item.id) {
                if let Some(error) = &block.error {
                    return Err(error.clone());
                }
                if !covered(bounds, block.x, block.y, block.width, block.height) {
                    return Err(format!(
                        "Title block {} was measured short of its frame.",
                        item.id
                    ));
                }
            }
            items.push(PrintItem {
                svg: String::new(),
                bounds,
            });
        }
        let placed = place_items(&items, page);
        if ![placed.left, placed.top, placed.scale]
            .into_iter()
            .all(f32::is_finite)
            || placed.scale <= 0.0
        {
            return Err("The measured circuit exceeds the supported print layout.".into());
        }
        let revision = token();
        if let Some(session) = &mut self.printing {
            session.revision = Some(revision.clone());
        }
        Ok(PrintLayout {
            revision,
            left: placed.left,
            top: placed.top,
            scale: placed.scale,
        })
    }

    /// # Errors
    /// Only the latest complete layout of this unchanged source/page may print.
    pub fn validate_print_preview(
        &self,
        id: &str,
        revision: &str,
        page: &PageSetup,
    ) -> Result<(), String> {
        let session = self.print_session(id, page)?;
        if session.revision.as_deref() != Some(revision) {
            return Err(
                "The print layout changed or is not ready. Wait for the current preview.".into(),
            );
        }
        Ok(())
    }

    pub fn close_print_preview(&mut self, id: &str) {
        if self
            .printing
            .as_ref()
            .is_some_and(|session| session.id == id)
        {
            self.printing = None;
        }
    }
}

#[cfg(test)]
#[path = "printing_tests.rs"]
mod tests;
