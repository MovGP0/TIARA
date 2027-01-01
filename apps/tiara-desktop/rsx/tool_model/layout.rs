//! A layout owns tab identities. Documents and their undo stacks remain in the workspace.
use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

use super::{decode, encode};

#[path = "../dock_space/workspace.rs"]
mod workspace;

#[derive(Deserialize, Serialize)]
#[serde(untagged)]
enum Layout {
    Group(Group),
    Split(Box<Split>),
}

#[derive(Deserialize, Serialize)]
struct Group {
    id: String,
    tabs: Vec<String>,
    #[serde(default)]
    selected: String,
}

#[derive(Deserialize, Serialize)]
struct Split {
    id: String,
    axis: Axis,
    ratio: f64,
    first: Layout,
    second: Layout,
}

#[derive(Deserialize, Serialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum Axis {
    X,
    Y,
}

use crate::dock_space::Zone;

#[derive(Deserialize)]
struct Target {
    group: String,
    zone: Zone,
    before: Option<String>,
}

impl Layout {
    fn find(&self, matches: impl Fn(&Group) -> bool + Copy) -> Option<&Group> {
        match self {
            Self::Group(group) => matches(group).then_some(group),
            Self::Split(split) => split
                .first
                .find(matches)
                .or_else(|| split.second.find(matches)),
        }
    }

    fn transform(self, change: &mut impl FnMut(Group) -> Option<Self>) -> Option<Self> {
        match self {
            Self::Group(group) => change(group),
            Self::Split(mut split) => {
                match (
                    split.first.transform(change),
                    split.second.transform(change),
                ) {
                    (Some(first), Some(second)) => {
                        split.first = first;
                        split.second = second;
                        Some(Self::Split(split))
                    }
                    (first, second) => first.or(second),
                }
            }
        }
    }

    fn reconcile(self, ids: Vec<String>, active: &str) -> Option<Self> {
        // Keep the user's order, appending only genuinely new tabs.
        let mut valid: HashSet<_> = ids.iter().map(String::as_str).collect();
        let Some(pruned) = self.transform(&mut |mut group| {
            group.retain(|tab| valid.remove(tab));
            (!group.tabs.is_empty()).then_some(Self::Group(group))
        }) else {
            let selected = ids
                .iter()
                .find(|id| *id == active)
                .or_else(|| ids.first())
                .cloned()
                .unwrap_or_default();
            return Some(Self::Group(Group {
                id: "root".into(),
                tabs: ids,
                selected,
            }));
        };
        let target = pruned
            .find(|group| group.contains(active))
            .or_else(|| pruned.find(|_| true))?
            .id
            .clone();
        pruned.transform(&mut |mut group| {
            if group.id == target {
                group
                    .tabs
                    .extend(ids.iter().filter(|id| valid.remove(id.as_str())).cloned());
                if group.contains(active) {
                    active.clone_into(&mut group.selected);
                }
            }
            Some(Self::Group(group))
        })
    }

    fn move_tab(self, tab: &str, target: &Target, key: &str) -> Option<Self> {
        let from = self.find(|group| group.contains(tab))?;
        let to = self.find(|group| group.id == target.group)?;
        if from.id == to.id && (target.before.as_deref() == Some(tab) || from.tabs.len() == 1) {
            return None;
        }
        let source = from.id.clone();
        self.transform(&mut |mut group| {
            if group.id == source {
                group.retain(|id| id != tab);
            }
            if group.id != target.group {
                return (!group.tabs.is_empty()).then_some(Self::Group(group));
            }
            if matches!(target.zone, Zone::Center) {
                let index = target
                    .before
                    .as_ref()
                    .and_then(|before| group.tabs.iter().position(|id| id == before))
                    .unwrap_or(group.tabs.len());
                group.tabs.insert(index, tab.to_owned());
                tab.clone_into(&mut group.selected);
                return Some(Self::Group(group));
            }
            let added = Self::Group(Group {
                id: key.to_owned(),
                tabs: vec![tab.to_owned()],
                selected: tab.to_owned(),
            });
            let remaining = Self::Group(group);
            let (first, second) = if matches!(target.zone, Zone::Left | Zone::Top) {
                (added, remaining)
            } else {
                (remaining, added)
            };
            Some(Self::Split(Box::new(Split {
                id: format!("split-{key}"),
                axis: if matches!(target.zone, Zone::Left | Zone::Right) {
                    Axis::X
                } else {
                    Axis::Y
                },
                ratio: 0.5,
                first,
                second,
            })))
        })
    }

    fn resize(&mut self, id: &str, ratio: f64) {
        if let Self::Split(split) = self {
            if split.id == id {
                split.ratio = ratio.clamp(0.15, 0.85);
            } else {
                split.first.resize(id, ratio);
                split.second.resize(id, ratio);
            }
        }
    }
}

impl Group {
    fn contains(&self, tab: &str) -> bool {
        self.tabs.iter().any(|id| id == tab)
    }

    fn retain(&mut self, mut keep: impl FnMut(&str) -> bool) {
        let selected = self
            .tabs
            .iter()
            .position(|id| id == &self.selected)
            .unwrap_or_default();
        self.tabs.retain(|id| keep(id));
        if !self.contains(&self.selected)
            && let Some(next) = self.tabs.get(selected).or_else(|| self.tabs.last())
        {
            self.selected.clone_from(next);
        }
    }
}

#[derive(Serialize, Clone, Copy)]
struct Rect {
    left: f64,
    top: f64,
    width: f64,
    height: f64,
}

#[derive(Default, Serialize)]
struct GeometryResponse<'a> {
    panes: Vec<Pane<'a>>,
    bars: Vec<Bar<'a>>,
}

#[derive(Serialize)]
struct Pane<'a> {
    group: &'a Group,
    rect: Rect,
}

#[derive(Serialize)]
struct Bar<'a> {
    split: &'a Split,
    bounds: Rect,
    rect: Rect,
}

impl<'a> GeometryResponse<'a> {
    fn visit(&mut self, layout: &'a Layout, bounds: Rect) {
        match layout {
            Layout::Group(group) => self.panes.push(Pane {
                group,
                rect: bounds,
            }),
            Layout::Split(split) => {
                let (first, rect, second) = bounds.partition(split.axis, split.ratio);
                self.visit(&split.first, first);
                self.bars.push(Bar {
                    split,
                    bounds,
                    rect,
                });
                self.visit(&split.second, second);
            }
        }
    }
}

impl Rect {
    fn partition(self, axis: Axis, ratio: f64) -> (Self, Self, Self) {
        const BAR: f64 = 6.0;
        let (length, minimum) = match axis {
            Axis::X => (self.width, 190.0),
            Axis::Y => (self.height, 130.0),
        };
        let free = (length - BAR).max(0.0);
        let min = (free / 2.0).min(minimum);
        let first = (free * ratio).round().clamp(min, free - min);
        match axis {
            Axis::X => {
                let left = self.left + first;
                (
                    Self {
                        width: first,
                        ..self
                    },
                    Self {
                        left,
                        width: BAR,
                        ..self
                    },
                    Self {
                        left: left + BAR,
                        width: free - first,
                        ..self
                    },
                )
            }
            Axis::Y => {
                let top = self.top + first;
                (
                    Self {
                        height: first,
                        ..self
                    },
                    Self {
                        top,
                        height: BAR,
                        ..self
                    },
                    Self {
                        top: top + BAR,
                        height: free - first,
                        ..self
                    },
                )
            }
        }
    }
}

#[wasm_bindgen]
pub fn dock_reconcile(json: &str, ids: Vec<String>, active: &str) -> Result<String, JsValue> {
    encode(&decode::<Layout>(json)?.reconcile(ids, active))
}

#[wasm_bindgen]
pub fn dock_move(
    json: &str,
    tab: &str,
    target: &str,
    key: &str,
) -> Result<Option<String>, JsValue> {
    decode::<Layout>(json)?
        .move_tab(tab, &decode(target)?, key)
        .as_ref()
        .map(encode)
        .transpose()
}

#[wasm_bindgen]
pub fn dock_resize(json: &str, id: &str, ratio: f64) -> Result<String, JsValue> {
    let mut layout = decode::<Layout>(json)?;
    layout.resize(id, ratio);
    encode(&layout)
}

#[wasm_bindgen]
pub fn dock_geometry(json: &str, width: f64, height: f64) -> Result<String, JsValue> {
    let layout = decode::<Layout>(json)?;
    let mut geometry = GeometryResponse::default();
    geometry.visit(
        &layout,
        Rect {
            left: 0.0,
            top: 0.0,
            width,
            height,
        },
    );
    encode(&geometry)
}

#[wasm_bindgen]
pub fn dock_zone(x: f64, y: f64) -> Result<String, JsValue> {
    encode(&crate::dock_space::zone_at(x, y))
}
