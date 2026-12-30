//! An editor pane names the document it owns. Never temporarily switch the
//! active index: that would redirect main-window tools and stop live sessions.
use super::{PreparedSave, Snapshot, Workspace};
use crate::Edit;

impl Workspace {
    fn pane_index(&self, id: &str, owner: Option<&str>) -> Result<usize, String> {
        let index = self
            .open
            .iter()
            .position(|doc| doc.id() == id)
            .ok_or("This circuit is no longer open.")?;
        if owner.is_some_and(|key| key != self.open[index].editor.interactive_owner()) {
            return Err("The circuit scope changed. Refresh the editor before continuing.".into());
        }
        Ok(index)
    }

    pub(crate) fn preview_route(
        &self,
        id: &str,
        owner: &str,
        edit: &Edit,
        automatic: bool,
    ) -> Result<crate::editor::RoutePreview, String> {
        let index = self.pane_index(id, Some(owner))?;
        self.open[index].editor.route_preview(edit, automatic)
    }

    pub(crate) fn pane_title(&self, id: &str) -> Result<String, String> {
        let index = self.pane_index(id, None)?;
        Ok(self.open[index].name())
    }

    pub(crate) fn pane_snapshot(&self, id: &str, owner: Option<&str>) -> Result<Snapshot, String> {
        let index = self.pane_index(id, owner)?;
        Ok(self.decorate_at(index, self.open[index].editor.snapshot()))
    }

    pub(crate) fn prepare_pane_save(
        &self,
        id: &str,
        owner: Option<&str>,
    ) -> Result<PreparedSave, String> {
        let index = self.pane_index(id, owner)?;
        Ok(self.open[index].prepare_save())
    }

    pub(crate) fn edit_pane(
        &mut self,
        id: &str,
        owner: Option<&str>,
        edit: Edit,
        automatic: bool,
    ) -> Result<Snapshot, String> {
        let index = self.pane_index(id, owner)?;
        if matches!(&edit, Edit::Copy {} | Edit::Cut {} | Edit::Paste {}) {
            return Err("Use the main editor for clipboard operations.".into());
        }
        let snapshot = self.edit_at(index, edit, automatic)?;
        Ok(self.decorate_at(index, snapshot))
    }
}
