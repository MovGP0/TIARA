//! Lifecycle coordination for the modeless Ask Voltages picker.
//!
//! Library evaluation: Iced 0.13.1 supplies the deferred release task and
//! typed lifecycle message. Plain Rust ownership models the drawing-list and
//! Schematic Editor coordination. No additional lifecycle crate is needed.

use iced::Task;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum DialogLifecycle {
    #[default]
    Visible,
    ReleasePending,
    Released,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Message {
    CompleteDeferredRelease,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DrawingList {
    pub id: u64,
    pub refresh_generation: u64,
    pub selected_object: Option<u64>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SchematicEditorOwner {
    pub current_drawing_list_id: Option<u64>,
    pub active_controller_id: Option<u64>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum CleanupEffect {
    #[default]
    Skipped,
    Applied,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DestructionSummary {
    pub drawing_list_refreshed: CleanupEffect,
    pub selection_cleared: CleanupEffect,
    pub release_scheduled: CleanupEffect,
    pub owner_registration_removed: CleanupEffect,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Controller {
    id: u64,
    tracked_drawing_list_id: u64,
    destroyed: bool,
    dialog_lifecycle: DialogLifecycle,
}

impl Controller {
    #[must_use]
    pub const fn new(id: u64, tracked_drawing_list_id: u64) -> Self {
        Self {
            id,
            tracked_drawing_list_id,
            destroyed: false,
            dialog_lifecycle: DialogLifecycle::Visible,
        }
    }

    /// Ports Ghidra function `FUN_0136ad30` at `0x0136AD30`.
    pub fn destroy(
        &mut self,
        owner: &mut SchematicEditorOwner,
        drawing_list: &mut DrawingList,
    ) -> (DestructionSummary, Task<Message>) {
        if self.destroyed {
            return (DestructionSummary::default(), Task::none());
        }

        let is_current_list = owner.current_drawing_list_id == Some(self.tracked_drawing_list_id)
            && drawing_list.id == self.tracked_drawing_list_id;
        let mut summary = DestructionSummary::default();
        if is_current_list {
            drawing_list.refresh_generation = drawing_list.refresh_generation.saturating_add(1);
            summary.drawing_list_refreshed = CleanupEffect::Applied;
            if drawing_list.selected_object.take().is_some() {
                summary.selection_cleared = CleanupEffect::Applied;
            }
        }

        self.dialog_lifecycle = DialogLifecycle::ReleasePending;
        summary.release_scheduled = CleanupEffect::Applied;
        if owner.active_controller_id == Some(self.id) {
            owner.active_controller_id = None;
            summary.owner_registration_removed = CleanupEffect::Applied;
        }
        self.destroyed = true;

        (summary, Task::done(Message::CompleteDeferredRelease))
    }

    pub const fn update(&mut self, message: Message) {
        match message {
            Message::CompleteDeferredRelease => {
                if matches!(self.dialog_lifecycle, DialogLifecycle::ReleasePending) {
                    self.dialog_lifecycle = DialogLifecycle::Released;
                }
            }
        }
    }

    #[must_use]
    pub const fn dialog_lifecycle(&self) -> DialogLifecycle {
        self.dialog_lifecycle
    }

    #[must_use]
    pub const fn is_destroyed(&self) -> bool {
        self.destroyed
    }
}

#[cfg(test)]
mod ask_voltages_controller_tests;
