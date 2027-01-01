mod form;
mod rows;

use super::{Id, scope::Group};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

type Parent = Option<Id>;

#[derive(Deserialize)]
struct Icons {
    chevron: String,
    circuit: String,
    groups: String,
}

#[derive(Deserialize)]
struct Part {
    id: Id,
    label: String,
    kind: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Sheet {
    active: Parent,
    owner: Option<String>,
    can_group: bool,
    editable: bool,
    groups: Vec<Group>,
    parts: Vec<Part>,
    selected: BTreeSet<Id>,
    wires: usize,
    icons: Icons,
}

#[derive(Deserialize)]
#[serde(from = "Sheet")]
struct Tree {
    sheet: Sheet,
    indices: BTreeMap<Id, usize>,
    branches: BTreeMap<Parent, Vec<usize>>,
    parts: BTreeMap<Parent, Vec<usize>>,
    paths: Vec<(Parent, String)>,
    direct: Vec<Id>,
}

impl From<Sheet> for Tree {
    fn from(sheet: Sheet) -> Self {
        let mut branches = BTreeMap::<Parent, Vec<usize>>::new();
        let mut indices = BTreeMap::new();
        for (index, group) in sheet.groups.iter().enumerate() {
            indices.insert(group.id, index);
            branches.entry(group.parent).or_default().push(index);
        }
        let mut owners = BTreeMap::new();
        let mut paths = vec![(None, "All".to_owned())];
        let mut pending = vec![(None, String::new())];
        while let Some((parent, name)) = pending.pop() {
            if let Some(id) = parent {
                let group = &sheet.groups[indices[&id]];
                owners.extend(group.members.iter().map(|&member| (member, id)));
                paths.push((parent, name.clone()));
            }
            if let Some(children) = branches.get(&parent) {
                for &index in children.iter().rev() {
                    let child = &sheet.groups[index];
                    let label = if parent.is_some() {
                        format!("{name} / {}", child.name)
                    } else {
                        child.name.clone()
                    };
                    pending.push((Some(child.id), label));
                }
            }
        }
        let mut parts = BTreeMap::<Parent, Vec<usize>>::new();
        let mut direct = Vec::new();
        for (index, part) in sheet.parts.iter().enumerate() {
            let parent = owners.get(&part.id).copied();
            parts.entry(parent).or_default().push(index);
            if sheet.active == parent && sheet.selected.contains(&part.id) {
                direct.push(part.id);
            }
        }
        Self {
            sheet,
            indices,
            branches,
            parts,
            paths,
            direct,
        }
    }
}

#[derive(Clone)]
enum Source {
    Group { id: Id, parent: Parent },
    Parts { ids: Vec<Id>, parent: Parent },
}

impl Tree {
    fn group(&self, id: Id) -> Option<&Group> {
        self.indices
            .get(&id)
            .map(|&index| &self.sheet.groups[index])
    }

    fn source(&self) -> Option<Source> {
        if self.direct.is_empty() {
            Some(Source::Group {
                id: self.sheet.active?,
                parent: self.group(self.sheet.active?)?.parent,
            })
        } else {
            Some(Source::Parts {
                ids: self.direct.clone(),
                parent: self.sheet.active,
            })
        }
    }

    fn can_move(&self, source: &Source, target: Parent) -> bool {
        let Source::Group { id, parent } = source else {
            return matches!(source, Source::Parts{parent,..} if *parent != target);
        };
        if *parent == target {
            return false;
        }
        let mut ancestor = target;
        while let Some(value) = ancestor {
            if value == *id {
                return false;
            }
            ancestor = self.group(value).and_then(|row| row.parent);
        }
        true
    }

    fn destinations<'a>(
        &'a self,
        source: &'a Source,
    ) -> impl Iterator<Item = &'a (Parent, String)> {
        self.paths
            .iter()
            .filter(|(id, _)| self.can_move(source, *id))
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase", tag = "type")]
enum EditCommand {
    Group,
    FocusGroup { id: Parent },
    Select { id: Id },
    CreateGroup { name: String, parent: Parent },
    RenameGroup { name: String, id: Id },
    DeleteGroup { id: Id },
    AssignGroup { ids: Vec<Id>, target: Parent },
    ReparentGroup { id: Id, parent: Parent },
}

#[derive(Clone, Copy)]
struct Actions {
    tree: Signal<Tree>,
    edit: Callback<Vec<EditCommand>>,
    collapsed: Signal<BTreeSet<Parent>>,
    form: Signal<Option<form::Draft>>,
    drag: Signal<Option<Source>>,
    over: Signal<Option<Parent>>,
}

impl Actions {
    fn show(mut self, id: Parent, expand: bool) {
        if expand {
            self.collapsed.write().remove(&id);
        } else {
            self.collapsed.write().insert(id);
        }
    }

    fn transfer(self, source: Source, target: Parent) {
        if !self.tree.peek().sheet.editable || !self.tree.peek().can_move(&source, target) {
            return;
        }
        self.show(target, true);
        self.edit.call(vec![match source {
            Source::Group { id, .. } => EditCommand::ReparentGroup { id, parent: target },
            Source::Parts { ids, .. } => EditCommand::AssignGroup { ids, target },
        }]);
    }
}

crate::instrument_view!(SchematicGroupTree, Tree, Vec<EditCommand>, render);

fn render(tree: &Tree, edit: Callback<Vec<EditCommand>>) -> Element {
    let actions = Actions {
        tree: use_context(),
        edit,
        collapsed: use_signal(BTreeSet::new),
        form: use_signal(|| None),
        drag: use_signal(|| None),
        over: use_signal(|| None),
    };
    let editable = tree.sheet.editable;
    let inactive = tree.sheet.active.is_none();
    let movable = tree
        .source()
        .is_some_and(|source| tree.destinations(&source).next().is_some());
    let dialog = actions.form.read();
    rsx! {
        div {
            class:"groups-actions",
            button {
                r#type:"button",
                disabled:!editable,
                onclick:move |_| actions.create(),
                "New group…"
            }
            button {
                r#type:"button",
                disabled:!editable || !tree.sheet.can_group,
                onclick:move |_| edit.call(vec![EditCommand::Group]),
                "Group selection"
            }
        }
        div {
            role:"tree",
            "aria-label":"Schematic groups",
            class:"groups-tree",
            onkeydown:move |event|actions.navigate(&event),
            {actions.branch(tree,None,0)}
        }
        div {
            class:"groups-actions",
            button {
                r#type:"button",
                disabled:!editable || !movable,
                onclick:move |_|actions.move_to(),
                "Move to…"
            }
            button {
                r#type:"button",
                disabled:!editable || inactive,
                onclick:move |_|actions.rename(),
                "Rename…"
            }
            button {
                r#type:"button",
                disabled:!editable || inactive,
                onclick:move |_|actions.delete(),
                "Delete group…"
            }
        }
        p { class:"groups-help", "Choose a group to edit its contents. Drag components or groups onto another group or All." }
        if let Some(draft) = dialog.as_ref() {
            {draft.render(tree,actions)}
        }
    }
}
