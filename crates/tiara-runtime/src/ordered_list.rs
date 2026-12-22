//! Reusable ordered-list value model.
//!
//! Library evaluation: `Vec::swap` provides the exact adjacent exchange, and
//! `Option<usize>` represents the VCL no-selection value without a sentinel.
//! No collection crate is required.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveOutcome {
    Moved,
    Unchanged,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrderedList<T> {
    values: Vec<T>,
    selected: Option<usize>,
}

impl<T> OrderedList<T> {
    #[must_use]
    pub const fn new(values: Vec<T>) -> Self {
        Self {
            values,
            selected: None,
        }
    }

    pub fn select(&mut self, index: Option<usize>) {
        self.selected = index.filter(|index| *index < self.values.len());
    }

    /// Ports Ghidra function `FUN_01781830` at `0x01781830`.
    ///
    /// Exchanges the selected value with its predecessor and follows the moved
    /// value with the selection. No selection and index zero are no-ops.
    pub fn move_selected_up(&mut self) -> MoveOutcome {
        let Some(selected) = self.selected else {
            return MoveOutcome::Unchanged;
        };
        if selected == 0 || selected >= self.values.len() {
            return MoveOutcome::Unchanged;
        }

        self.values.swap(selected, selected - 1);
        self.selected = Some(selected - 1);
        MoveOutcome::Moved
    }

    /// Ports Ghidra function `FUN_01781890` at `0x01781890`.
    ///
    /// Exchanges the selected value with its successor and follows the moved
    /// value with the selection. No selection and the last index are no-ops.
    pub fn move_selected_down(&mut self) -> MoveOutcome {
        let Some(selected) = self.selected else {
            return MoveOutcome::Unchanged;
        };
        let Some(next) = selected.checked_add(1) else {
            return MoveOutcome::Unchanged;
        };
        if next >= self.values.len() {
            return MoveOutcome::Unchanged;
        }

        self.values.swap(selected, next);
        self.selected = Some(next);
        MoveOutcome::Moved
    }

    #[must_use]
    pub fn can_move_up(&self) -> bool {
        self.selected.is_some_and(|selected| selected > 0)
    }

    #[must_use]
    pub fn can_move_down(&self) -> bool {
        self.selected
            .is_some_and(|selected| selected.saturating_add(1) < self.values.len())
    }

    #[must_use]
    pub fn values(&self) -> &[T] {
        &self.values
    }

    #[must_use]
    pub const fn selected(&self) -> Option<usize> {
        self.selected
    }

    #[must_use]
    pub fn into_values(self) -> Vec<T> {
        self.values
    }
}

#[cfg(test)]
#[path = "ordered_list_tests.rs"]
mod ordered_list_tests;
