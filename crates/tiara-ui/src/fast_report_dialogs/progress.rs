//! Iced state for the recovered `FastReport` progress dialog.

use iced::widget::{button, column, progress_bar, text};
use iced::{Element, Length};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OwnerIdentity(pub u64);

pub trait ProgressLifecycleHost {
    fn active_owner(&mut self) -> Option<OwnerIdentity>;
    fn set_owner_enabled(&mut self, owner: OwnerIdentity, enabled: bool);
    fn refresh_progress(&mut self, position: u16);
    fn creation_policy_allows_follow_up(&mut self) -> bool;
    fn apply_creation_follow_up(&mut self, enabled: bool);
}

pub trait ProgressCloseHost {
    type Error;

    /// Requests the normal Iced window close pipeline.
    ///
    /// # Errors
    ///
    /// Returns a close-pipeline error after cancellation state is stored.
    fn request_close(&mut self) -> Result<(), Self::Error>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Message {
    Cancel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    CancelRequested,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Window {
    owner: Option<OwnerIdentity>,
    pub message: String,
    pub minimum: u16,
    pub maximum: u16,
    pub position: u16,
    pub termination_requested: bool,
}

impl Default for Window {
    fn default() -> Self {
        Self {
            owner: None,
            message: String::new(),
            minimum: 0,
            maximum: 100,
            position: 0,
            termination_requested: false,
        }
    }
}

impl Window {
    #[must_use]
    pub const fn owner(&self) -> Option<OwnerIdentity> {
        self.owner
    }

    /// Initializes the `FastReport` progress form.
    ///
    /// Ports Ghidra function `0x0181C860`, symbol `FUN_0181c860`, recovered as
    /// `frxProgress.OnCreate`. It captures and disables an active owner, sets the
    /// progress range to 0 through 100, resets and refreshes position zero, then
    /// runs the recovered optional creation follow-up only when its query allows it.
    pub fn form_create(&mut self, host: &mut impl ProgressLifecycleHost) {
        self.owner = host.active_owner();
        if let Some(owner) = self.owner {
            host.set_owner_enabled(owner, false);
        }
        self.minimum = 0;
        self.maximum = 100;
        self.position = 0;
        host.refresh_progress(self.position);
        if host.creation_policy_allows_follow_up() {
            host.apply_creation_follow_up(true);
        }
    }

    /// Re-enables the captured progress-dialog owner during destruction.
    ///
    /// Ports Ghidra function `0x0181C8F0`, symbol `FUN_0181c8f0`, recovered as
    /// `frxProgress.OnDestroy`. A missing owner is a no-op. The saved identity
    /// and all progress state remain unchanged.
    pub fn form_destroy(&self, host: &mut impl ProgressLifecycleHost) {
        self.reenable_owner(host);
    }

    /// Re-enables the captured progress-dialog owner when the form is hidden.
    ///
    /// Ports Ghidra function `0x0181C920`, symbol `FUN_0181c920`, recovered as
    /// `frxProgress.OnHide`. It deliberately matches the destroy handler. A
    /// missing owner is a no-op, and all progress state remains unchanged.
    pub fn form_hide(&self, host: &mut impl ProgressLifecycleHost) {
        self.reenable_owner(host);
    }

    fn reenable_owner(&self, host: &mut impl ProgressLifecycleHost) {
        if let Some(owner) = self.owner {
            host.set_owner_enabled(owner, true);
        }
    }

    /// Requests report termination and closes the progress form.
    ///
    /// Ports Ghidra function `0x0181CCC0`, symbol `FUN_0181ccc0`, recovered as
    /// `TfrxProgress.CancelBClick`. It stores the request before entering the
    /// close pipeline. It does not stop report processing directly; the later
    /// progress callback consumes this state.
    ///
    /// # Errors
    ///
    /// Returns a close-pipeline error after the termination request is stored.
    pub fn cancel<Host: ProgressCloseHost>(&mut self, host: &mut Host) -> Result<(), Host::Error> {
        self.termination_requested = true;
        host.request_close()
    }

    #[must_use]
    pub const fn update(&self, message: Message) -> Action {
        match message {
            Message::Cancel => Action::CancelRequested,
        }
    }

    #[must_use]
    pub fn view(&self) -> Element<'_, Message> {
        column![
            text(&self.message),
            progress_bar(
                f32::from(self.minimum)..=f32::from(self.maximum),
                f32::from(self.position)
            ),
            button("Cancel").on_press(Message::Cancel),
        ]
        .spacing(8)
        .width(Length::Fill)
        .into()
    }
}

#[cfg(test)]
#[path = "progress_tests.rs"]
mod progress_tests;
