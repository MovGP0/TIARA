//! Lifecycle state for `FastReport` popup forms.

use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PopupCloseOutcome {
    Closed,
    Rejected,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PopupCloseAction {
    None,
    Hide,
    Free,
    Minimize,
}

pub trait PopupDeactivationHost {
    type Error;

    fn monotonic_now(&mut self) -> Instant;

    /// Runs the popup form close pipeline.
    ///
    /// # Errors
    ///
    /// Returns a close-pipeline error after the deactivation time is retained.
    fn request_close(&mut self) -> Result<PopupCloseOutcome, Self::Error>;
}

#[derive(Debug, Clone, Default)]
pub struct PopupLifecycleState {
    last_deactivated_at: Option<Instant>,
    pub modal_result: i32,
}

impl PopupLifecycleState {
    #[must_use]
    pub const fn last_deactivated_at(&self) -> Option<Instant> {
        self.last_deactivated_at
    }

    /// Chooses lifetime handling when the popup closes.
    ///
    /// Ports Ghidra function `0x0186C0B0`, symbol `FUN_0186c0b0`, recovered as
    /// `frxPopupForm.OnClose`. A zero modal result changes the close action to
    /// Free. A nonzero modal result preserves the action supplied by the caller.
    pub const fn form_close(&self, action: &mut PopupCloseAction) {
        if self.modal_result == 0 {
            *action = PopupCloseAction::Free;
        }
    }

    /// Records popup deactivation time and requests form closure.
    ///
    /// Ports Ghidra function `0x0186BF90`, symbol `FUN_0186bf90`, recovered as
    /// `frxPopupForm.OnDeactivate`. The monotonic timestamp is stored before the
    /// close pipeline starts. A rejected close or close error does not roll it back.
    ///
    /// # Errors
    ///
    /// Returns a close-pipeline error after the timestamp is retained.
    pub fn deactivate<Host: PopupDeactivationHost>(
        &mut self,
        host: &mut Host,
    ) -> Result<PopupCloseOutcome, Host::Error> {
        self.last_deactivated_at = Some(host.monotonic_now());
        host.request_close()
    }
}

#[cfg(test)]
#[path = "popup_tests.rs"]
mod popup_tests;
