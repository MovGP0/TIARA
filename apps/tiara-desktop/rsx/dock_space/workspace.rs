//! Reconcile document IDs and Gerber source panes in one pass per workspace snapshot.
use super::{GeometryResponse, Group, Layout, Rect, Target, Zone, decode, encode};
use serde::Deserialize;
use wasm_bindgen::prelude::*;

#[derive(Deserialize)]
struct WorkspaceQuery {
    saved: Layout,
    active: String,
    docked: Vec<String>,
    panels: Vec<String>,
    width: f64,
    height: f64,
}

fn is_source(id: &str) -> bool {
    id.strip_prefix("gerber-source-")
        .is_some_and(|s| s == "-1" || (!s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())))
}

fn source_target(layout: &Layout, active: &str) -> Option<Target> {
    let editor = layout.find(|g| g.tabs.iter().any(|id| id != active && is_source(id)));
    let group = editor.or_else(|| layout.find(|g| g.contains("gerber")))?;
    Some(Target {
        group: group.id.clone(),
        zone: if editor.is_some() {
            Zone::Center
        } else {
            Zone::Right
        },
        before: None,
    })
}

fn reconcile(saved: Layout, docked: &[String], active: &str) -> Option<Layout> {
    let new_source = is_source(active) && saved.find(|g| g.contains(active)).is_none();
    let layout = saved.reconcile(docked.to_vec(), active)?;
    if new_source && let Some(target) = source_target(&layout, active) {
        let placed = layout.move_tab(active, &target, &format!("pane-{active}"))?;
        if matches!(target.zone, Zone::Right) {
            return placed.reconcile(docked.to_vec(), "gerber");
        }
        return Some(placed);
    }
    Some(layout)
}

fn body(rect: Rect) -> Rect {
    const STRIP: f64 = 41.0;
    Rect {
        top: rect.top + STRIP,
        height: (rect.height - STRIP).max(0.0),
        ..rect
    }
}

#[wasm_bindgen]
pub fn dock_workspace(snapshot: &str) -> Result<String, JsValue> {
    let WorkspaceQuery {
        saved,
        active,
        docked,
        panels,
        width,
        height,
    } = decode(snapshot)?;
    let layout = reconcile(saved, &docked, &active)
        .ok_or_else(|| JsValue::from_str("Cannot reconcile editor panes"))?;
    let mut geometry = GeometryResponse::default();
    geometry.visit(
        &layout,
        Rect {
            left: 0.,
            top: 0.,
            width,
            height,
        },
    );
    let panes: Vec<_> = geometry
        .panes
        .iter()
        .map(|p| {
            serde_json::json!({
                "group":p.group,
                "rect":p.rect,
                "body":body(p.rect),
            })
        })
        .collect();
    let bars: Vec<_> = geometry
        .bars
        .iter()
        .map(|bar| {
            serde_json::json!({
                "id":bar.split.id,
                "row":matches!(bar.split.axis,super::Axis::X),
                "ratio":bar.split.ratio,
                "bounds":bar.bounds,
                "rect":bar.rect,
            })
        })
        .collect();
    let order = geometry
        .panes
        .iter()
        .flat_map(|p| p.group.tabs.iter().cloned())
        .collect();
    let combined = Group {
        id: "root".into(),
        tabs: order,
        selected: active,
    };
    let source = geometry
        .panes
        .iter()
        .map(|p| &p.group.selected)
        .find(|id| is_source(id));
    let circuits: Vec<_> = docked
        .iter()
        .filter(|id| id.as_str() != "python" && !panels.contains(id))
        .collect();
    encode(
        &serde_json::json!({"layout":layout,"panes":panes,"bars":bars,"combined":combined,"source":source,"circuits":circuits}),
    )
}
