//! Results dialog controls share one snapshot and one set of typed actions.
//! The parent keeps the native page session and applies acknowledged changes.
mod commands;
mod controls;
mod menus;
mod views;

use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

#[derive(Clone, Copy, PartialEq, Deserialize)]
enum Mode {
    Curves,
    Table,
}

#[derive(Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Tool {
    Select,
    Pointer,
    Zoom,
    A,
    B,
}

#[derive(Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Drawing {
    Line,
    Circle,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(
    clippy::struct_excessive_bools,
    reason = "Independent capabilities and toggles of the active page"
)]
struct Window {
    mode: Mode,
    tool: Tool,
    drawing: Option<Drawing>,
    busy: bool,
    graph: bool,
    plot: bool,
    digital: bool,
    smith: bool,
    phasor: bool,
    run: bool,
    comparing: bool,
    auto_label: bool,
    pending: bool,
    defaults: bool,
    can_copy: bool,
    can_copy_all: bool,
    can_paste: bool,
    working: bool,
    can_save: bool,
    save_reason: Option<String>,
    can_print: bool,
    selected: bool,
    can_arrange: bool,
    can_collect: bool,
    nyquist: bool,
    axes: bool,
    grid: bool,
    black: bool,
    frequency_slope: bool,
    adjust: Option<[bool; 2]>,
    unavailable: bool,
    limit: Option<String>,
    fourier: bool,
    // Hosts that omit helpAvailable leave the Contents command disabled.
    #[serde(default)]
    help: bool,
    reference: bool,
    annotations: bool,
    can_annotate: bool,
    list: bool,
    cursors: bool,
    playing: bool,
    playable: bool,
    curves_available: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Label {
    needs_anchor: Option<bool>,
    curve_position: Option<bool>,
    row: Option<usize>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(
    clippy::struct_excessive_bools,
    reason = "Independent page and source properties"
)]
struct PageQuery {
    id: bool,
    engine: Option<String>,
    domain: Option<String>,
    archive: bool,
    fourier: bool,
    noise: bool,
    columns: Vec<String>,
    labels: std::collections::BTreeMap<usize, Vec<Label>>,
    comparisons: bool,
    curves: bool,
    traces: bool,
    busy: bool,
    mode: Mode,
    phasor: bool,
    plot: bool,
    rows: bool,
    drawing: bool,
    smith: bool,
}

impl PageQuery {
    fn save_reason(&self) -> Option<&'static str> {
        if self
            .labels
            .values()
            .flatten()
            .any(|label| label.needs_anchor == Some(true))
        {
            return Some(
                "A label lost its curve. Use Pointer to attach it again or remove the label.",
            );
        }
        if self.comparisons {
            return Some("Remove pasted comparison curves before saving the original page.");
        }
        let misplaced = !self.archive
            && self.labels.iter().any(|(&index, labels)| {
                labels.iter().any(|label| {
                    label.curve_position != Some(true)
                        && (index != 0 || label.row.unwrap_or_default() != 0)
                })
            });
        misplaced.then_some(
            "Free TDR text belongs to the page. Place it on the first diagram and first row.",
        )
    }

    fn analog(&self) -> bool {
        self.engine.as_deref() != Some("Built-in logic solver")
            && match self.domain.as_deref() {
                Some("point" | "sweep" | "time") => true,
                Some("frequency") => {
                    self.fourier
                        || self.noise
                        || self
                            .columns
                            .first()
                            .is_some_and(|name| name.eq_ignore_ascii_case("frequency"))
                }
                _ => false,
            }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PageResponse {
    save_reason: Option<&'static str>,
    can_save: bool,
    can_print: bool,
    unavailable: bool,
    frequency_column: Option<usize>,
}

#[wasm_bindgen]
pub fn results_page(input: &str) -> Result<String, JsError> {
    let page: PageQuery = serde_json::from_str(input)?;
    let save_reason = page.save_reason();
    let response = PageResponse {
        save_reason,
        can_save: save_reason.is_none()
            && page.id
            && (page.archive || (page.analog() && page.curves)),
        can_print: page.id
            && !page.busy
            && (page.phasor || page.plot || (page.mode == Mode::Table && page.rows)),
        unavailable: !page.id
            || !page.traces
            || page.busy
            || page.comparisons
            || page.drawing
            || page.smith,
        frequency_column: page
            .columns
            .iter()
            .position(|name| name.eq_ignore_ascii_case("frequency") || name == "Frequency [Hz]"),
    };
    Ok(serde_json::to_string(&response)?)
}
