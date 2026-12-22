//! Iced print-abort dialog state and printer adapter.

use iced::widget::{button, column, text};
use iced::{Element, Length};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Message {
    Cancel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    AbortAndClose,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialogCloseOutcome {
    Closed,
    Rejected,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NativeWindowIdentity(pub u64);

pub trait PrintAbortActivationHost {
    fn active_window(&mut self) -> Option<NativeWindowIdentity>;
    fn focus_abort_dialog(&mut self) -> Option<NativeWindowIdentity>;
    fn restore_focus(&mut self, previous_focus: Option<NativeWindowIdentity>);
    fn activate_window(&mut self, window: NativeWindowIdentity);
}

pub trait PrintAbortHost {
    type Error;

    /// Aborts the process-wide active print job.
    ///
    /// # Errors
    ///
    /// Returns the printer-state or native abort error.
    fn abort_active_print_job(&mut self) -> Result<(), Self::Error>;

    /// Runs the modeless dialog close pipeline.
    ///
    /// # Errors
    ///
    /// Returns a close-pipeline error after the print job has been aborted.
    fn request_dialog_close(&mut self) -> Result<DialogCloseOutcome, Self::Error>;
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Window {
    previous_focus: Option<NativeWindowIdentity>,
    previous_active_window: Option<NativeWindowIdentity>,
}

impl Window {
    #[must_use]
    pub const fn previous_focus(&self) -> Option<NativeWindowIdentity> {
        self.previous_focus
    }

    #[must_use]
    pub const fn previous_active_window(&self) -> Option<NativeWindowIdentity> {
        self.previous_active_window
    }

    /// Captures activation state and focuses the modeless print-abort dialog.
    ///
    /// Ports Ghidra function `0x018006A0`, symbol `FUN_018006a0`, recovered as
    /// `PrinterAbortDlg.OnShow`. It records the active native window first, then
    /// focuses this dialog and records the prior focus target for later restore.
    pub fn on_show(&mut self, host: &mut impl PrintAbortActivationHost) {
        self.previous_active_window = host.active_window();
        self.previous_focus = host.focus_abort_dialog();
    }

    /// Restores focus and activation after the modeless dialog is hidden.
    ///
    /// Ports Ghidra function `0x018006E0`, symbol `FUN_018006e0`, recovered as
    /// `PrinterAbortDlg.OnHide`. It restores the saved focus target first,
    /// including a missing target, then activates the saved window only when one
    /// was captured. The saved identities remain available after the operation.
    pub fn on_hide(&self, host: &mut impl PrintAbortActivationHost) {
        host.restore_focus(self.previous_focus);
        if let Some(window) = self.previous_active_window {
            host.activate_window(window);
        }
    }

    #[must_use]
    pub const fn update(&self, message: Message) -> Action {
        match message {
            Message::Cancel => Action::AbortAndClose,
        }
    }

    /// Aborts printing and then requests closure of the modeless progress dialog.
    ///
    /// Ports Ghidra function `0x01800670`, symbol `FUN_01800670`, recovered as
    /// `TPrinterAbortDlg.CancelBtnClick`. The printer abort always precedes the
    /// close pipeline. An abort error prevents the close request. A rejected
    /// close does not undo the completed print abort.
    ///
    /// # Errors
    ///
    /// Returns printer or close-pipeline errors without local recovery.
    pub fn cancel<Host: PrintAbortHost>(
        &self,
        host: &mut Host,
    ) -> Result<DialogCloseOutcome, Host::Error> {
        host.abort_active_print_job()?;
        host.request_dialog_close()
    }

    #[must_use]
    pub fn view(&self) -> Element<'_, Message> {
        column![text("Printing"), button("Abort").on_press(Message::Cancel),]
            .spacing(8)
            .width(Length::Shrink)
            .into()
    }
}

#[cfg(test)]
#[path = "printer_abort_dialog_tests.rs"]
mod printer_abort_dialog_tests;
