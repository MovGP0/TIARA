use super::{Document, Edit, Sheet};

pub(super) enum Policy {
    Hierarchy,
    Motion,
    Content,
}

impl Policy {
    pub(super) const fn for_edit(edit: &Edit) -> Self {
        match edit {
            Edit::FocusGroup { .. }
            | Edit::CreateGroup { .. }
            | Edit::RenameGroup { .. }
            | Edit::DeleteGroup { .. }
            | Edit::AssignGroup { .. }
            | Edit::ReparentGroup { .. }
            | Edit::Group {}
            | Edit::Ungroup {}
            | Edit::Undo {}
            | Edit::Redo {} => Self::Hierarchy,
            Edit::Drag { .. } | Edit::Move { .. } | Edit::ComponentPlacement(_) => Self::Motion,
            _ => Self::Content,
        }
    }
    pub(super) fn check(self, candidate: &mut Sheet, before: &Document) -> Result<(), String> {
        match self {
            Self::Hierarchy => {
                candidate.filter_group_selection();
                Ok(())
            }
            Self::Motion => candidate.finish_group_edit(before, true),
            Self::Content => candidate.finish_group_edit(before, false),
        }
    }
}

pub(super) fn needs_routing(doc: &Document, edit: &Edit) -> bool {
    if doc.groups().is_empty() {
        return false;
    }
    match edit {
        Edit::Drag { id, .. } => {
            doc.move_touches_group()
                || doc
                    .groups()
                    .iter()
                    .any(|g| g.members.iter().any(|member| member.number() == *id))
        }
        Edit::Move { .. } | Edit::ComponentPlacement(_) => doc.move_touches_group(),
        _ => false,
    }
}

pub(super) fn apply(sheet: &mut Sheet, edit: Edit, native: bool) -> Result<(), String> {
    if native {
        return Err("Use a TIARA draft (.tsm) to organize schematic groups.".into());
    }
    match edit {
        Edit::Group {} => sheet.group_selection_in(sheet.document().active_group())?,
        Edit::Ungroup {} => sheet.ungroup_selection()?,
        Edit::FocusGroup { id } => sheet.focus_group(id)?,
        Edit::CreateGroup { name, parent } => sheet.create_group(&name, parent)?,
        Edit::RenameGroup { id, name } => sheet.rename_group(id, &name)?,
        Edit::DeleteGroup { id } => sheet.dissolve_group(id)?,
        Edit::AssignGroup { ids, target } => sheet.assign_group(&ids, target)?,
        Edit::ReparentGroup { id, parent } => sheet.reparent_group(id, parent)?,
        _ => return Err("Choose a group command.".into()),
    }
    Ok(())
}
