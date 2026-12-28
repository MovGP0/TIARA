//! Transactional editing of a single TCR registry. Includes are never resolved
//! here. Only the catalogue loader may read other files.

use serde::{Deserialize, Serialize};
use wire::Line;

mod validate;
mod wire;

#[cfg(test)]
mod tests;

/// Working copy of one registry, including its non-editable source lines.
#[derive(Clone, Debug)]
pub struct Document {
    lines: Vec<Line>,
    next_id: usize,
    ending: &'static str,
    terminated: bool,
}

/// An editable record or a locked include in file order.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Row {
    /// Stable identifier in this working copy, independent of display order.
    pub id: usize,
    /// The fields of this record.
    #[serde(flatten)]
    pub item: Item,
}

/// Component Bar Editor fields. Names are registry identifiers, not captions.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Item {
    /// A group header. An empty icon means the header has no assigned icon.
    Group {
        name: String,
        visible: bool,
        icon: String,
    },
    /// A component registration, preserving handler and model binding.
    Component {
        name: String,
        code: i32,
        handler: String,
        source: String,
        icon: u32,
        path: String,
    },
    /// A read-only reference to another registry.
    Include { name: String },
}

/// One operation on the current document. IDs come from [`Document::rows`].
#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase")]
pub enum Change {
    /// Append a new group at the end of the document.
    AddGroup { item: Item },
    /// Append to a group or insert after a component in that group.
    Add { parent: usize, item: Item },
    /// Edit a single group or component without changing its type.
    Replace { id: usize, item: Item },
    /// Copy a component immediately after itself with a new identifier.
    Duplicate { id: usize, name: String },
    /// Remove a component or a group and its components.
    Remove { id: usize },
    /// Exchange adjacent groups or a pair of components in one group.
    Move { id: usize, up: bool },
}

const LOCKED: &str =
    "An include can change the active group. This edit is not safe across an include.";

impl Document {
    /// Return the recognized rows, excluding comments and unrecognized text.
    #[must_use]
    pub fn rows(&self) -> Vec<Row> {
        self.lines
            .iter()
            .filter_map(|line| line.row.clone())
            .collect()
    }

    /// Apply one operation atomically, retaining the previous document on error.
    ///
    /// # Errors
    /// Reports invalid identifiers, fields, moves and protected include boundaries.
    pub fn apply(&mut self, change: Change) -> Result<(), String> {
        let mut next = self.clone();
        next.edit(change)?;
        next.encode()?;
        *self = next;
        Ok(())
    }

    fn edit(&mut self, change: Change) -> Result<(), String> {
        match change {
            Change::AddGroup { item } => {
                if !matches!(item, Item::Group { .. }) {
                    return Err("Add group needs a group header.".into());
                }
                self.insert(self.lines.len(), item, None)
            }
            Change::Add { parent, item } => {
                if !matches!(item, Item::Component { .. }) {
                    return Err("Add component needs a component registration.".into());
                }
                let index = self.locate(parent)?;
                let position = if self.lines[index].group() {
                    let end = self.boundary(index);
                    self.lines[index..end]
                        .iter()
                        .rposition(|line| line.row.is_some())
                        .unwrap_or_default()
                        + index
                        + 1
                } else {
                    index + 1
                };
                self.insert(position, item, None)
            }
            Change::Replace { id, item } => {
                let index = self.locate(id)?;
                let previous = self.lines[index].row.as_ref().ok_or(LOCKED)?;
                match (&previous.item, &item) {
                    (Item::Component { .. }, Item::Component { .. }) => {}
                    (
                        Item::Group { name, visible, .. },
                        Item::Group {
                            name: new_name,
                            visible: new,
                            ..
                        },
                    ) => {
                        if name != new_name || visible != new {
                            self.ensure_independent(index)?;
                        }
                    }
                    _ => return Err("Cannot change a registry record's type.".into()),
                }
                if previous.item != item {
                    self.check_item(&item, Some(previous))?;
                    self.lines[index] =
                        Line::write(id, item, Some(&self.lines[index]), self.ending)?;
                }
                Ok(())
            }
            Change::Duplicate { id, name } => {
                let index = self.locate(id)?;
                let mut item = self.lines[index].row.as_ref().ok_or(LOCKED)?.item.clone();
                let Item::Component { name: target, .. } = &mut item else {
                    return Err("Only a component can be duplicated.".into());
                };
                *target = name;
                self.insert(index + 1, item, Some(index))
            }
            Change::Remove { id } => {
                let index = self.locate(id)?;
                if self.lines[index].group() {
                    let end = self.ensure_independent(index)?;
                    // Keep comments and opaque source lines, even inside a deleted group.
                    let kept: Vec<_> = self.lines[index..end]
                        .iter()
                        .filter(|line| line.row.is_none())
                        .cloned()
                        .collect();
                    self.lines.splice(index..end, kept);
                } else {
                    self.lines.remove(index);
                }
                Ok(())
            }
            Change::Move { id, up } => self.move_row(id, up),
        }
    }

    fn insert(
        &mut self,
        position: usize,
        item: Item,
        template: Option<usize>,
    ) -> Result<(), String> {
        self.check_item(&item, None)?;
        let line = Line::write(
            self.next_id,
            item,
            template.map(|i| &self.lines[i]),
            self.ending,
        )?;
        self.next_id += 1;
        self.lines.insert(position, line);
        Ok(())
    }

    /// Orphan components and the region after an include have no provable owner.
    fn locate(&self, id: usize) -> Result<usize, String> {
        let index = self
            .lines
            .iter()
            .position(|line| line.row.as_ref().is_some_and(|row| row.id == id))
            .ok_or("Select a current registry row.")?;
        if !self.lines[..=index]
            .iter()
            .rev()
            .find(|line| line.boundary())
            .is_some_and(Line::group)
        {
            return Err(LOCKED.into());
        }
        Ok(index)
    }

    fn boundary(&self, index: usize) -> usize {
        (index + 1..self.lines.len())
            .find(|&i| self.lines[i].boundary())
            .unwrap_or(self.lines.len())
    }

    fn ensure_independent(&self, index: usize) -> Result<usize, String> {
        let end = self.boundary(index);
        if self.lines.get(end).is_some_and(|line| !line.group()) {
            return Err(LOCKED.into());
        }
        Ok(end)
    }

    fn move_row(&mut self, id: usize, up: bool) -> Result<(), String> {
        let index = self.locate(id)?;
        let group = self.lines[index].group();
        let candidate = |i: &usize| {
            if group {
                self.lines[*i].boundary()
            } else {
                self.lines[*i].row.is_some()
            }
        };
        let other = if up {
            (0..index).rev().find(candidate)
        } else {
            (index + 1..self.lines.len()).find(candidate)
        }
        .ok_or("This item is already at the edge of its list.")?;
        if self.lines[other].group() != group || (!group && self.lines[other].boundary()) {
            return Err("Cannot move a component across a group or include boundary.".into());
        }
        if group {
            let first = index.min(other);
            let second = index.max(other);
            let end = self.ensure_independent(second)?;
            self.lines[first..end].rotate_left(second - first);
        } else {
            self.lines.swap(index, other);
        }
        Ok(())
    }
}
