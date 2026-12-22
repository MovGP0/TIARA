#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveCellEditor {
    pub column: Option<usize>,
    pub row: Option<usize>,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FinalizeOutcome {
    NoActiveEditor,
    ClosedWithoutWrite,
    Committed,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GridEditSession {
    edit_mode: bool,
    active_editor: Option<ActiveCellEditor>,
    repaint_on_close: bool,
    repaint_requested: bool,
}

impl GridEditSession {
    pub fn begin(&mut self, editor: ActiveCellEditor, repaint_on_close: bool) {
        self.edit_mode = true;
        self.active_editor = Some(editor);
        self.repaint_on_close = repaint_on_close;
        self.repaint_requested = false;
    }

    pub fn set_text(&mut self, text: String) {
        if let Some(editor) = &mut self.active_editor {
            editor.text = text;
        }
    }

    /// Reimplements Ghidra function `FUN_01788970` at `0x01788970`.
    ///
    /// Edit mode clears before the cell setter runs. A setter error leaves the
    /// editor and coordinates available and prevents modal acceptance. Missing
    /// coordinates close the editor without a cell write.
    ///
    /// # Errors
    ///
    /// Returns the cell setter error without closing the active editor.
    pub fn finalize<E>(
        &mut self,
        mut set_cell_text: impl FnMut(usize, usize, &str) -> Result<(), E>,
    ) -> Result<FinalizeOutcome, E> {
        self.edit_mode = false;
        let Some(editor) = self.active_editor.as_ref() else {
            return Ok(FinalizeOutcome::NoActiveEditor);
        };
        let outcome = if let (Some(column), Some(row)) = (editor.column, editor.row) {
            set_cell_text(column, row, &editor.text)?;
            FinalizeOutcome::Committed
        } else {
            FinalizeOutcome::ClosedWithoutWrite
        };
        self.active_editor = None;
        self.repaint_requested = self.repaint_on_close;
        Ok(outcome)
    }

    #[must_use]
    pub const fn edit_mode(&self) -> bool {
        self.edit_mode
    }

    #[must_use]
    pub const fn active_editor(&self) -> Option<&ActiveCellEditor> {
        self.active_editor.as_ref()
    }

    #[must_use]
    pub const fn repaint_requested(&self) -> bool {
        self.repaint_requested
    }
}

#[cfg(test)]
#[path = "grid_cell_commit_tests.rs"]
mod grid_cell_commit_tests;
