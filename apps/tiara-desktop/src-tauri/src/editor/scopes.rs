use super::{Editor, Snapshot};

impl Editor {
    /// Opens a selected macro body or the selected-part editing scope.
    /// # Errors
    /// Refuses a selection without components and leaves the sheet unchanged.
    pub fn enter_macro_scope(&mut self) -> Result<Snapshot, String> {
        let mut candidate = self.sheet.clone();
        if !candidate.enter_macro() {
            return Err("Select a component or macro to enter its editing scope.".into());
        }
        self.sheet = candidate;
        self.refresh_scope_symbols();
        Ok(self.snapshot())
    }

    /// Returns to the parent sheet and merges scope edits as one undo step.
    /// # Errors
    /// Refuses a request when the active sheet has no parent.
    pub fn leave_macro_scope(&mut self) -> Result<Snapshot, String> {
        if !self.sheet.leave_macro() {
            return Err("The active sheet has no parent.".into());
        }
        self.refresh_scope_symbols();
        Ok(self.snapshot())
    }

    pub(super) fn refresh_scope_symbols(&mut self) {
        self.clear_instruments();
        self.properties = None;
        self.refresh_symbol_projection();
    }
}
