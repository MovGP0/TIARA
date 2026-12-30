//! Check element ownership at the point where a candidate is committed.
//! The webview also dims outside elements, but focus is a document constraint.
use super::{BTreeSet, Document, Id, Sheet};

const OUTSIDE: &str =
    "This item is outside the focused group. Choose its group or the whole sheet in Groups.";

fn unchanged<T: PartialEq>(
    before: &[T],
    after: &[T],
    members: &BTreeSet<Id>,
    id: impl Fn(&T) -> Id,
) -> bool {
    before
        .iter()
        .filter(|x| !members.contains(&id(x)))
        .eq(after.iter().filter(|x| !members.contains(&id(x))))
}

impl Document {
    fn focused_ids(&self) -> Option<BTreeSet<Id>> {
        let id = self.active_group()?;
        let view = self.group_tree().into_iter().find(|g| g.id == id)?;
        Some(view.members.into_iter().collect())
    }

    fn check_outside(
        &self,
        next: &Self,
        members: &BTreeSet<Id>,
        moving: bool,
    ) -> Result<(), String> {
        // The mover validates all old net and port identities and can adjust
        // exterior leads. Ordinary edits must preserve outside wires verbatim.
        if !unchanged(&self.parts, &next.parts, members, |p| p.id)
            || !unchanged(&self.shapes, &next.shapes, members, |p| p.id)
            || !unchanged(&self.notes, &next.notes, members, |p| p.id)
            || !unchanged(&self.pictures, &next.pictures, members, |p| p.id)
            || !unchanged(&self.title_blocks, &next.title_blocks, members, |p| p.id)
            || !unchanged(&self.virtual_labels, &next.virtual_labels, members, |l| {
                l.end.id
            })
            || (!moving && !unchanged(&self.wires, &next.wires, members, |w| w.id))
            || self
                .macro_bodies
                .iter()
                .any(|(id, body)| !members.contains(id) && next.macro_body(*id) != Some(body))
        {
            return Err(OUTSIDE.into());
        }
        Ok(())
    }
}

impl Sheet {
    /// Limit box selection, Select All and selections restored by Undo to the active subtree.
    pub fn filter_group_selection(&mut self) {
        if let Some(mut ids) = self.document.focused_ids() {
            for label in &self.document.virtual_labels {
                if ids.contains(&label.end.id) {
                    ids.insert(label.id);
                }
            }
            self.document.selection.retain(|id| ids.contains(id));
        }
    }

    /// Enforce the active group on an unpublished edit and adopt newly placed objects.
    /// # Errors
    /// Reject changes to pre-existing elements outside the current group.
    pub fn finish_group_edit(&mut self, before: &Document, moving: bool) -> Result<(), String> {
        let Some(active) = before.active_group() else {
            return Ok(());
        };
        let mut allowed = before.focused_ids().ok_or(OUTSIDE)?;
        let mut additions = Vec::new();
        // New IDs are monotonically allocated within a sheet. New route legs
        // on exterior wires must remain outside the focused group.
        for id in self.document.element_ids() {
            if id.number() <= before.next_id {
                continue;
            }
            allowed.insert(id);
            if !moving
                && !self
                    .document
                    .groups
                    .iter()
                    .any(|group| group.members.contains(&id))
            {
                additions.push(id);
            }
        }
        before.check_outside(&self.document, &allowed, moving)?;
        if !additions.is_empty() {
            self.assign_new_group_members(&additions, active)?;
        }
        self.filter_group_selection();
        Ok(())
    }
}
