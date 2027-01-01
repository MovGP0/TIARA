use super::{Actions, EditCommand, Parent, Source, Tree, rows::token};
use crate::group_state::{Id, dialog::Confirmation};
use dioxus::prelude::*;

enum Operation {
    Create,
    Rename { id: Id, parent: Parent },
    Delete(Id),
    Move(Source),
}

pub(super) struct Draft {
    action: Operation,
    name: String,
    target: Parent,
}

impl Actions {
    pub(super) fn create(mut self) {
        self.form.set(Some(Draft {
            action: Operation::Create,
            name: String::new(),
            target: self.tree.peek().sheet.active,
        }));
    }

    pub(super) fn move_to(mut self) {
        let tree = self.tree.peek();
        let Some(source) = tree.source() else { return };
        let Some(target) = tree.destinations(&source).next().map(|(id, _)| *id) else {
            return;
        };
        self.form.set(Some(Draft {
            action: Operation::Move(source),
            name: String::new(),
            target,
        }));
    }

    fn existing(mut self, action: impl FnOnce(Id, Parent) -> Operation) {
        let tree = self.tree.peek();
        let Some(group) = tree.sheet.active.and_then(|id| tree.group(id)) else {
            return;
        };
        self.form.set(Some(Draft {
            action: action(group.id, group.parent),
            name: group.name.clone(),
            target: group.parent,
        }));
    }

    pub(super) fn rename(self) {
        self.existing(|id, parent| Operation::Rename { id, parent });
    }
    pub(super) fn delete(self) {
        self.existing(|id, _| Operation::Delete(id));
    }

    fn submit(mut self, confirm: bool) {
        let Some(draft) = self.form.write().take() else {
            return;
        };
        if !confirm || !self.tree.peek().sheet.editable {
            return;
        }
        let name = draft.name.trim().to_owned();
        let command = match draft.action {
            Operation::Create => {
                self.show(draft.target, true);
                EditCommand::CreateGroup {
                    name,
                    parent: draft.target,
                }
            }
            Operation::Rename { id, .. } => EditCommand::RenameGroup { id, name },
            Operation::Delete(id) => EditCommand::DeleteGroup { id },
            Operation::Move(source) => return self.transfer(source, draft.target),
        };
        self.edit.call(vec![command]);
    }
}

impl Draft {
    pub(super) fn render(&self, tree: &Tree, mut actions: Actions) -> Element {
        let (title, submit, naming) = match self.action {
            Operation::Create => ("New group", "Create", Some((self.target, None))),
            Operation::Rename { id, parent } => {
                ("Rename group", "Rename", Some((parent, Some(id))))
            }
            Operation::Move(_) => ("Move to group", "Move", None),
            Operation::Delete(_) => ("Delete group", "Delete group", None),
        };
        let name = self.name.trim().to_lowercase();
        let duplicate = naming.is_some_and(|(parent, exclude)| {
            tree.sheet.groups.iter().any(|g| {
                g.parent == parent && Some(g.id) != exclude && g.name.to_lowercase() == name
            })
        });
        let error = if duplicate {
            "Choose a unique name at this level."
        } else {
            ""
        };
        rsx! {
            Confirmation {
                class:"groups-dialog",
                title,
                submit,
                busy:!tree.sheet.editable,
                disabled:duplicate || (naming.is_some() && name.is_empty()),
                error:error.to_owned(),
                onchoice:move |confirm|actions.submit(confirm),
                if let Operation::Move(source) = &self.action {
                    label {
                        "Destination"
                        select {
                            value:token(self.target),
                            onchange:move |event| {
                                if let Some(form)=actions.form.write().as_mut(){form.target=event.value().parse().ok();}
                            },
                            for (id,path) in tree.destinations(source) {
                                option {value:token(*id),"{path}"}
                            }
                        }
                    }
                } else if naming.is_some() {
                    label {
                        "Group name"
                        input {
                            value:"{self.name}",
                            maxlength:128,
                            oninput:move |event| {
                                if let Some(form)=actions.form.write().as_mut(){form.name=event.value();}
                            },
                        }
                    }
                } else {
                    p {"Remove " strong {"{self.name}"} "? Its contents move to the parent. Wiring stays connected."}
                }
            }
        }
    }
}
