//! Draft groups own drawing IDs, never nets. Their boundary ports are a view
//! of the existing electrical contacts, so editing the hierarchy cannot join nets.

use super::{BTreeMap, BTreeSet, Document, Id, Point, Sheet, WireKind};
use serde::{Deserialize, Serialize};

#[path = "schematic_group_ports.rs"]
mod ports;

#[cfg(test)]
#[path = "schematic_group_tests.rs"]
mod tests;

const MAX_DEPTH: usize = 64;
const MISSING: &str = "The schematic group no longer exists.";
const INVALID: &str = "Invalid group hierarchy, duplicate name or overlapping membership.";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Group {
    pub id: Id,
    pub name: String,
    pub parent: Option<Id>,
    /// Direct drawing objects only. Child groups point to their parent.
    #[serde(deserialize_with = "distinct_ids")]
    pub members: BTreeSet<Id>,
}

fn distinct_ids<'de, D: serde::Deserializer<'de>>(input: D) -> Result<BTreeSet<Id>, D::Error> {
    let ids = Vec::<Id>::deserialize(input)?;
    let count = ids.len();
    let members = ids.into_iter().collect::<BTreeSet<_>>();
    if members.len() != count {
        return Err(serde::de::Error::custom("Duplicate group member"));
    }
    Ok(members)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GroupView {
    pub id: Id,
    pub name: String,
    pub parent: Option<Id>,
    /// Includes members of every descendant group.
    pub members: Vec<Id>,
    pub ports: Vec<GroupPort>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GroupPort {
    pub key: String,
    pub at: Point,
    pub bus: bool,
    #[serde(skip)]
    pub(crate) owner: Id,
}

fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name == name.trim()
        && name.chars().count() <= 128
        && !name.chars().any(char::is_control)
}

fn valid_hierarchy(groups: &[Group]) -> bool {
    let mut names = BTreeSet::new();
    let parents: BTreeMap<_, _> = groups.iter().map(|g| (g.id, g.parent)).collect();
    groups.len() == parents.len()
        && groups.iter().all(|g| {
            if !valid_name(&g.name) || !names.insert((g.parent, g.name.to_lowercase())) {
                return false;
            }
            let mut current = Some(g.id);
            for _ in 0..MAX_DEPTH {
                let Some(id) = current else {
                    return true;
                };
                let Some(&next) = parents.get(&id) else {
                    return false;
                };
                current = next;
            }
            // A cycle cannot reach the root within the supported depth.
            current.is_none()
        })
}

impl Document {
    #[must_use]
    pub fn groups(&self) -> &[Group] {
        &self.groups
    }

    #[must_use]
    pub fn active_group(&self) -> Option<Id> {
        self.active_group
            .filter(|id| self.groups.iter().any(|g| g.id == *id))
    }

    /// Check all group references, including those in embedded sheets.
    #[must_use]
    pub fn valid_groups(&self) -> bool {
        if !self.groups.is_empty() {
            let elements = self.element_ids();
            let count = self.parts.len()
                + self.wires.len()
                + self.shapes.len()
                + self.notes.len()
                + self.pictures.len()
                + self.title_blocks.len()
                + self.virtual_labels.len();
            let mut used = BTreeSet::new();
            if elements.len() != count
                || !valid_hierarchy(&self.groups)
                || !self.groups.iter().all(|g| {
                    g.id != Id::none()
                        && g.id.number() <= self.next_id
                        && !elements.contains(&g.id)
                        && g.members.iter().all(|&id| {
                            id != Id::none()
                                && id.number() <= self.next_id
                                && elements.contains(&id)
                                && used.insert(id)
                        })
                })
            {
                return false;
            }
        }
        self.macro_bodies.values().all(Self::valid_groups)
    }

    pub(super) fn inherit_wire_group(&mut self, original: Id, added: Id) {
        if let Some(group) = self
            .groups
            .iter_mut()
            .find(|g| g.members.contains(&original))
        {
            group.members.insert(added);
        }
    }

    pub(super) fn prune_groups(&mut self, existing: &BTreeSet<Id>) {
        for group in &mut self.groups {
            group.members.retain(|id| existing.contains(id));
        }
    }

    // Reserve all group identities and check destination nesting before
    // touching the sheet. Match the append order in paste_selection_with_options.
    pub(super) fn plan_group_paste(
        &self,
        source: &Self,
        detached: usize,
    ) -> Result<Vec<Group>, String> {
        if source.groups.is_empty() {
            return Ok(Vec::new());
        }
        let order = source
            .parts
            .iter()
            .map(|p| p.id)
            .chain(source.wires.iter().map(|w| w.id))
            .chain(source.virtual_labels.iter().map(|l| l.id))
            .chain(std::iter::repeat_n(Id::none(), detached))
            .chain(source.shapes.iter().map(|s| s.id))
            .chain(source.notes.iter().map(|n| n.id))
            .chain(source.title_blocks.iter().map(|b| b.id))
            .chain(source.pictures.iter().map(|p| p.id))
            .chain(source.groups.iter().map(|g| g.id));
        let ids = order
            .zip((self.next_id..u32::MAX).map(|id| Id(id + 1)))
            .collect::<BTreeMap<_, _>>();
        let mut planned = self.groups.clone();
        let mut names = Names::from_groups(&planned);
        let target = self.active_group();
        for group in &source.groups {
            let parent = group.parent.map(|p| ids[&p]).or(target);
            planned.push(Group {
                id: ids[&group.id],
                name: names.reserve(parent, &group.name),
                parent,
                members: group.members.iter().map(|id| ids[id]).collect(),
            });
        }
        if !valid_hierarchy(&planned) {
            return Err(INVALID.into());
        }
        Ok(planned.split_off(self.groups.len()))
    }

    pub(super) fn complete_groups(&self, selected: &BTreeSet<Id>) -> Vec<Group> {
        let mut complete = BTreeSet::new();
        let mut empty = Vec::new();
        for view in self.group_tree() {
            if view.members.is_empty() {
                empty.push((view.id, view.parent));
            } else if view.members.iter().all(|id| selected.contains(id)) {
                complete.insert(view.id);
            }
        }
        // Empty descendants travel with a copied tree. Unrelated empty
        // groups do not belong to an arbitrary object selection.
        for _ in 0..MAX_DEPTH {
            let before = complete.len();
            for &(id, parent) in &empty {
                if parent.is_some_and(|p| complete.contains(&p)) {
                    complete.insert(id);
                }
            }
            if complete.len() == before {
                break;
            }
        }
        let mut groups = Vec::new();
        let mut names = Names::default();
        for mut group in self
            .groups
            .iter()
            .filter(|g| complete.contains(&g.id))
            .cloned()
        {
            group.parent = group.parent.filter(|p| complete.contains(p));
            group.name = names.reserve(group.parent, &group.name);
            groups.push(group);
        }
        groups
    }

    pub(super) fn merge_groups(&mut self, before: &Self, edited: &Self, existing: &BTreeSet<Id>) {
        if before.groups != edited.groups {
            let previous = before.groups.iter().map(|g| g.id).collect::<BTreeSet<_>>();
            self.groups.retain(|g| !previous.contains(&g.id));
            let moved = edited
                .groups
                .iter()
                .flat_map(|g| g.members.iter().copied())
                .collect();
            assign(&mut self.groups, &moved, None);
            let mut names = Names::from_groups(&self.groups);
            for mut group in edited.groups.iter().cloned() {
                group.name = names.reserve(group.parent, &group.name);
                self.groups.push(group);
            }
        }
        self.prune_groups(existing);
        self.active_group = self.active_group();
    }

    fn require_group(&self, id: Option<Id>) -> Result<(), String> {
        if id.is_some_and(|id| !self.groups.iter().any(|g| g.id == id)) {
            return Err(MISSING.into());
        }
        Ok(())
    }
}

fn assign(groups: &mut [Group], ids: &BTreeSet<Id>, target: Option<Id>) {
    for group in groups {
        if Some(group.id) == target {
            group.members.extend(ids);
        } else {
            group.members.retain(|id| !ids.contains(id));
        }
    }
}

#[derive(Default)]
struct Names(BTreeSet<(Option<Id>, String)>);

impl Names {
    fn from_groups(groups: &[Group]) -> Self {
        Self(
            groups
                .iter()
                .map(|g| (g.parent, g.name.to_lowercase()))
                .collect(),
        )
    }

    fn reserve(&mut self, parent: Option<Id>, base: &str) -> String {
        if self.0.insert((parent, base.to_lowercase())) {
            return base.to_owned();
        }
        // Leave space for a space and a decimal suffix under the name limit.
        let stem = base.chars().take(107).collect::<String>();
        let mut index = 2_usize;
        loop {
            let name = format!("{stem} {index}");
            if self.0.insert((parent, name.to_lowercase())) {
                return name;
            }
            index += 1;
        }
    }
}

impl Sheet {
    fn require_draft(&self) -> Result<(), String> {
        if self.document.native_source.is_some()
            || self
                .outer
                .iter()
                .any(|f| f.document.native_source.is_some())
        {
            return Err("Groups are available in TIARA drafts (.tsm) only.".into());
        }
        Ok(())
    }

    fn commit_groups(&mut self, groups: Vec<Group>) -> Result<(), String> {
        self.require_draft()?;
        if !valid_hierarchy(&groups) {
            return Err(INVALID.into());
        }
        if groups != self.document.groups {
            self.remember();
            self.document.groups = groups;
        }
        Ok(())
    }

    /// Change the editing scope without dirtying the sheet.
    /// # Errors
    /// The requested group must exist on this draft.
    pub fn focus_group(&mut self, id: Option<Id>) -> Result<(), String> {
        self.require_draft()?;
        self.document.require_group(id)?;
        self.document.active_group = id;
        self.clear_selection();
        Ok(())
    }

    fn add_group(
        &mut self,
        name: &str,
        parent: Option<Id>,
        members: BTreeSet<Id>,
    ) -> Result<(), String> {
        let mut groups = self.document.groups.clone();
        let id = Id(self
            .document
            .next_id
            .checked_add(1)
            .ok_or("No IDs left for groups.")?);
        self.document.require_group(parent)?;
        assign(&mut groups, &members, None);
        groups.push(Group {
            id,
            name: name.trim().into(),
            parent,
            members,
        });
        self.commit_groups(groups)?;
        self.document.take_id();
        Ok(())
    }

    /// Create an empty, named group.
    /// # Errors
    /// Rejects missing parents, invalid names and excessive nesting.
    pub fn create_group(&mut self, name: &str, parent: Option<Id>) -> Result<(), String> {
        self.add_group(name, parent, BTreeSet::new())
    }

    /// # Errors
    /// Rejects missing groups and invalid or duplicate sibling names.
    pub fn rename_group(&mut self, id: Id, name: &str) -> Result<(), String> {
        let mut groups = self.document.groups.clone();
        let group = groups.iter_mut().find(|g| g.id == id).ok_or(MISSING)?;
        name.trim().clone_into(&mut group.name);
        self.commit_groups(groups)
    }

    /// # Errors
    /// Rejects missing groups, cycles, duplicate siblings and excessive nesting.
    pub fn reparent_group(&mut self, id: Id, parent: Option<Id>) -> Result<(), String> {
        let mut groups = self.document.groups.clone();
        groups
            .iter_mut()
            .find(|g| g.id == id)
            .ok_or(MISSING)?
            .parent = parent;
        self.commit_groups(groups)
    }

    /// # Errors
    /// All drawing objects and the destination must exist on this draft.
    pub fn assign_group(&mut self, ids: &[Id], target: Option<Id>) -> Result<(), String> {
        self.document.require_group(target)?;
        let ids = ids.iter().copied().collect::<BTreeSet<_>>();
        if !ids.is_subset(&self.document.element_ids()) {
            return Err("Unknown group member.".into());
        }
        let mut groups = self.document.groups.clone();
        assign(&mut groups, &ids, target);
        self.commit_groups(groups)
    }

    /// Add new objects as part of the edit that just created them.
    /// # Errors
    /// Refuses nonexistent items and groups. Already grouped items, such as
    /// those in a pasted subtree, retain their owner.
    pub fn assign_new_group_members(&mut self, ids: &[Id], target: Id) -> Result<(), String> {
        self.require_draft()?;
        self.document.require_group(Some(target))?;
        let mut members = ids.iter().copied().collect::<BTreeSet<_>>();
        if !members.is_subset(&self.document.element_ids()) {
            return Err("Unknown group member.".into());
        }
        for g in &self.document.groups {
            members.retain(|id| !g.members.contains(id));
        }
        if let Some(group) = self.document.groups.iter_mut().find(|g| g.id == target) {
            group.members.extend(members);
        }
        Ok(())
    }

    /// # Errors
    /// Requires two or more ungrouped parts on a draft.
    pub fn group_selection(&mut self) -> Result<(), String> {
        self.group_selection_in(None)
    }

    /// # Errors
    /// The selection must belong directly to this scope and contain two parts.
    pub fn group_selection_in(&mut self, parent: Option<Id>) -> Result<(), String> {
        let doc = &self.document;
        if doc.selected_parts().len() < 2 {
            return Err("Select at least two components to group.".into());
        }
        let mut members = doc.selection.clone();
        if !members.is_subset(&doc.element_ids())
            || doc.groups.iter().any(|g| {
                if Some(g.id) == parent {
                    !members.is_subset(&g.members)
                } else {
                    !g.members.is_disjoint(&members)
                }
            })
        {
            return Err("Group only direct members of the current level.".into());
        }
        members.extend(doc.internal_wires(parent));
        let name = Names::from_groups(&doc.groups).reserve(parent, "Group");
        self.add_group(&name, parent, members.clone())?;
        self.document.selection = members;
        Ok(())
    }

    /// # Errors
    /// Requires a live group. Contents move up one level without rewiring.
    pub fn dissolve_group(&mut self, id: Id) -> Result<(), String> {
        self.dissolve_groups(&BTreeSet::from([id]))
    }

    /// # Errors
    /// Requires at least one selected group member.
    pub fn ungroup_selection(&mut self) -> Result<(), String> {
        // Dissolve the selected units at this level only. Their descendants
        // are promoted one level and remain independent units.
        let parent = self.document.active_group();
        let ids = self
            .document
            .group_tree()
            .into_iter()
            .filter(|g| {
                g.parent == parent && g.members.iter().any(|&id| self.document.is_selected(id))
            })
            .map(|g| g.id)
            .collect();
        self.dissolve_groups(&ids)
    }

    fn dissolve_groups(&mut self, ids: &BTreeSet<Id>) -> Result<(), String> {
        if ids.is_empty() {
            return Err("Select a group to ungroup.".into());
        }
        let mut groups = self.document.groups.clone();
        let mut active = self.document.active_group();
        for &id in ids {
            let index = groups.iter().position(|g| g.id == id).ok_or(MISSING)?;
            let group = groups.remove(index);
            if active == Some(id) {
                active = group.parent;
            }
            for other in &mut groups {
                if Some(other.id) == group.parent {
                    other.members.extend(&group.members);
                }
                if other.parent == Some(id) {
                    other.parent = group.parent;
                }
            }
        }
        self.commit_groups(groups)?;
        self.document.active_group = active;
        Ok(())
    }
}
