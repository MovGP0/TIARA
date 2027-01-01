use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use wasm_bindgen::prelude::{JsError, wasm_bindgen};

type Groups = Vec<Vec<usize>>;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum CurveLayout {
    Collect,
    Outputs,
    Curves,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Annotation {
    anchor: Option<usize>,
    row: Option<usize>,
    #[serde(default)]
    curve_position: bool,
}

#[derive(Deserialize)]
struct ArrangementQuery {
    count: usize,
    layout: CurveLayout,
    previous: Option<Groups>,
    outputs: Option<Groups>,
    archive: bool,
    #[serde(default)]
    annotations: Vec<Annotation>,
}

#[derive(Serialize)]
struct Position {
    anchor: usize,
    row: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ArrangementResponse {
    groups: Groups,
    old_keys: Vec<String>,
    keys: Vec<String>,
    annotations: Vec<Option<Position>>,
}

fn diagram_rows(count: usize, layout: CurveLayout, outputs: Option<Groups>) -> Groups {
    match (layout, outputs) {
        (CurveLayout::Collect, _) => Vec::new(),
        (CurveLayout::Outputs, Some(groups)) => groups,
        (CurveLayout::Curves, Some(groups)) => {
            groups.into_iter().flatten().map(|id| vec![id]).collect()
        }
        (_, None) => (0..count).map(|id| vec![id]).collect(),
    }
}

fn keys(groups: &[Vec<usize>]) -> Vec<String> {
    groups
        .iter()
        .map(|group| {
            group
                .iter()
                .map(usize::to_string)
                .collect::<Vec<_>>()
                .join(",")
        })
        .collect()
}

/// Preserve per-row axes by trace identity. Only annotations attached to
/// curves change rows on an archived page.
#[wasm_bindgen]
pub fn result_arrange(input: &str) -> Result<String, JsError> {
    let ArrangementQuery {
        count,
        layout,
        previous,
        outputs,
        archive,
        annotations,
    } = serde_json::from_str(input)?;
    let groups = diagram_rows(count, layout, outputs);
    let previous = previous.unwrap_or_default();
    if groups == previous {
        return Ok(String::new());
    }
    let mut destinations = BTreeMap::new();
    for (row, group) in groups.iter().enumerate() {
        for &curve in group {
            destinations.insert(curve, row);
        }
    }
    let annotations = annotations
        .into_iter()
        .map(|item| {
            if archive && !item.curve_position {
                return None;
            }
            let anchor = item
                .anchor
                .or_else(|| previous.get(item.row.unwrap_or_default())?.first().copied())
                .unwrap_or_default();
            Some(Position {
                anchor,
                row: destinations.get(&anchor).copied().unwrap_or_default(),
            })
        })
        .collect();
    Ok(serde_json::to_string(&ArrangementResponse {
        keys: keys(&groups),
        old_keys: keys(&previous),
        groups,
        annotations,
    })?)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AppendQuery {
    visible: Vec<usize>,
    groups: Option<Groups>,
    first: usize,
    end: usize,
    row: Option<usize>,
    #[serde(default)]
    selected: Vec<usize>,
}

#[derive(Serialize)]
struct AppendResponse {
    visible: Vec<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    groups: Option<Groups>,
}

#[wasm_bindgen]
pub fn result_append(input: &str) -> Result<String, JsError> {
    let AppendQuery {
        mut visible,
        mut groups,
        first,
        end,
        row,
        selected,
    } = serde_json::from_str(input)?;
    visible.extend(selected);
    visible.extend(first..end);
    if let Some(rows) = groups.as_mut().filter(|rows| !rows.is_empty()) {
        if let Some(target) = row {
            let at = if target < rows.len() { target } else { 0 };
            rows[at].extend(first..end);
        } else if rows.len() == 1 {
            rows[0].extend(first..end);
        } else {
            rows.extend((first..end).map(|id| vec![id]));
        }
    }
    Ok(serde_json::to_string(&AppendResponse { visible, groups })?)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TableQuery {
    title: String,
    domain: Option<String>,
    columns: Vec<String>,
    rows: Vec<Vec<Cell>>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Cell {
    Number(f64),
    Gap(serde::de::IgnoredAny),
}

impl Cell {
    const fn value(&self) -> Option<f64> {
        match self {
            Self::Number(value) => Some(*value),
            Self::Gap(_) => None,
        }
    }
}

#[derive(Serialize)]
struct Curve {
    name: String,
    points: Vec<Option<[f64; 2]>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TableResponse {
    title: String,
    transient_time: bool,
    x_label: String,
    y_label: &'static str,
    logarithmic: bool,
    curves: Vec<Curve>,
}

#[wasm_bindgen]
pub fn result_table_plot(input: &str) -> Result<String, JsError> {
    let TableQuery {
        title,
        domain,
        columns,
        rows,
    } = serde_json::from_str(input)?;
    let point = domain.as_deref() == Some("point") || (domain.is_none() && rows.len() == 1);
    let x_label = if point {
        "Point result".to_owned()
    } else {
        columns.first().cloned().unwrap_or_default()
    };
    let transient_time = domain.as_deref() == Some("time") && x_label.eq_ignore_ascii_case("time");
    let curves = columns
        .into_iter()
        .enumerate()
        .skip(usize::from(!point))
        .map(|(index, name)| {
            let points = rows
                .iter()
                .map(|row| {
                    let y = row.get(index)?.value()?;
                    let x = if point { 0.0 } else { row.first()?.value()? };
                    Some([x, y])
                })
                .collect();
            Curve { name, points }
        })
        .collect();
    Ok(serde_json::to_string(&TableResponse {
        title,
        transient_time,
        x_label,
        y_label: "Value",
        logarithmic: false,
        curves,
    })?)
}
