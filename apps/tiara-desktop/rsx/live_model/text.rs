use super::{LiveQuery, Mapping, samples::Cursor, states::State};
use js_sys::Function;
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Label {
    anchor: Option<usize>,
    sample: Option<u32>,
    #[serde(default)]
    curve_position: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase", tag = "type")]
enum LabelPatch {
    Detached {
        row: usize,
        position: [f64; 2],
        #[serde(rename = "curvePosition")]
        curve_position: bool,
        #[serde(rename = "needsAnchor")]
        needs_anchor: bool,
    },
    Attached {
        anchor: usize,
        row: usize,
        sample: Option<u32>,
    },
}

#[derive(Serialize)]
struct TextResponse {
    from: usize,
    to: usize,
    labels: Vec<Option<LabelPatch>>,
}

impl Label {
    fn patch(
        &self,
        mapping: Option<&Mapping>,
        state: Option<&State>,
        query: &LiveQuery,
        read: &Function,
    ) -> Option<LabelPatch> {
        if !self.curve_position {
            return None;
        }
        let curve = self.anchor?;
        let groups = state
            .and_then(|s| s.groups.as_ref())
            .or(query.groups.as_ref());
        let target = mapping.and_then(|m| {
            let anchor = *m.curves.get(&curve)?;
            let row = groups.map_or(Some(0), |rows| {
                rows.iter().position(|row| row.contains(&anchor))
            })?;
            Some((m, anchor, row))
        });
        let Some((mapping, anchor, row)) = target else {
            // Keep displaced notes reachable even on logarithmic replacement axes.
            return Some(LabelPatch::Detached {
                row: 0,
                position: [0.1, 0.1],
                curve_position: false,
                needs_anchor: true,
            });
        };
        let sample = self.sample.and_then(|sample| {
            mapping
                .cursor(
                    Cursor { curve, sample },
                    state.and_then(|s| s.axes.as_ref()),
                    query.frequency,
                    read,
                )
                .map(|c| c.sample)
        });
        Some(LabelPatch::Attached {
            anchor,
            row,
            sample,
        })
    }
}

#[wasm_bindgen(js_name = liveText)]
pub fn live_text(input: &str, read: &Function) -> Result<String, JsError> {
    let query: LiveQuery = serde_json::from_str(input)?;
    let mut result = Vec::new();
    for (&from, labels) in query.pages.iter().flatten() {
        if labels.is_empty() {
            continue;
        }
        let mapping = query.mapping(from);
        let to = mapping
            .as_ref()
            .map_or(if from < query.next.len() { from } else { 0 }, |m| m.to);
        let state = query.states.get(&to);
        result.push(TextResponse {
            from,
            to,
            labels: labels
                .iter()
                .map(|label| label.patch(mapping.as_ref(), state, &query, read))
                .collect(),
        });
    }
    Ok(serde_json::to_string(&result)?)
}
