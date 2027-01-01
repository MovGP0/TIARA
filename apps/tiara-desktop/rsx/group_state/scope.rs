use super::{Id, Identity};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use wasm_bindgen::prelude::*;

#[derive(Deserialize)]
pub(super) struct Group {
    pub id: Id,
    pub name: String,
    pub parent: Option<Id>,
    pub members: Vec<Id>,
}

#[derive(Deserialize)]
struct Label {
    id: Option<Id>,
    end: Identity,
}

#[derive(Deserialize)]
struct ScopeQuery {
    groups: Vec<Group>,
    active: Option<Id>,
    labels: Vec<Label>,
    selected: Vec<Id>,
    parts: Vec<Id>,
    draft: bool,
}

// Keep the original symbol and port objects in the host. Indices into the
// sheet's group list preserve identity through selection and movement.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ScopeResponse {
    active: Option<usize>,
    children: Vec<usize>,
    child: Vec<(Id, usize)>,
    inside: Option<BTreeSet<Id>>,
    selected_groups: Vec<usize>,
    partial: bool,
    can_group: bool,
}

impl ScopeQuery {
    fn resolve(&self) -> ScopeResponse {
        let active = self.groups.iter().position(|g| Some(g.id) == self.active);
        let parent = active.map(|index| self.groups[index].id);
        let mut inside = active.map(|index| {
            self.groups[index]
                .members
                .iter()
                .copied()
                .collect::<BTreeSet<_>>()
        });
        if let Some(ids) = &mut inside {
            for label in &self.labels {
                if let Some(id) = label.id
                    && ids.contains(&label.end.id)
                {
                    ids.insert(id);
                }
            }
        }
        let selected: BTreeSet<_> = self.selected.iter().copied().collect();
        let outside = |id: &Id| inside.as_ref().is_some_and(|ids| !ids.contains(id));
        let mut partial = self.selected.iter().any(outside);
        let mut children = Vec::new();
        let mut child = Vec::new();
        let mut selected_groups = Vec::new();
        for (index, group) in self
            .groups
            .iter()
            .enumerate()
            .filter(|(_, group)| group.parent == parent)
        {
            children.push(index);
            child.extend(group.members.iter().map(|&id| (id, index)));
            if group.members.iter().any(|id| selected.contains(id)) {
                selected_groups.push(index);
                partial |= group.members.iter().any(|id| !selected.contains(id));
            }
        }
        let can_group = self.draft
            && !partial
            && selected_groups.is_empty()
            && self
                .parts
                .iter()
                .filter(|id| selected.contains(id))
                .nth(1)
                .is_some();
        ScopeResponse {
            active,
            children,
            child,
            inside,
            selected_groups,
            partial,
            can_group,
        }
    }
}

#[wasm_bindgen]
pub fn schematic_group_scope(input: &str) -> Result<String, JsError> {
    let query: ScopeQuery = serde_json::from_str(input)?;
    Ok(serde_json::to_string(&query.resolve())?)
}

#[derive(Deserialize)]
struct ExpandQuery {
    inside: Option<BTreeSet<Id>>,
    children: Vec<Group>,
    ids: Vec<Id>,
}

#[wasm_bindgen]
pub fn expand_schematic_groups(input: &str) -> Result<String, JsError> {
    let query: ExpandQuery = serde_json::from_str(input)?;
    let mut owners = BTreeMap::new();
    for group in &query.children {
        for &id in &group.members {
            owners.insert(id, &group.members);
        }
    }
    let mut result = BTreeSet::new();
    for id in query.ids {
        if query
            .inside
            .as_ref()
            .is_some_and(|inside| !inside.contains(&id))
            || result.contains(&id)
        {
            continue;
        }
        if let Some(&members) = owners.get(&id) {
            result.extend(members.iter().copied());
        } else {
            result.insert(id);
        }
    }
    Ok(serde_json::to_string(&result)?)
}
