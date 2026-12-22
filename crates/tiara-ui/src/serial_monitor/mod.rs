//! Iced adapter for the `HTerm` serial-monitor window.
//!
//! Library evaluation: Iced 0.13.1 supplies the window state and typed
//! messages. `tiara-core` prepares the exact CR/LF and NUL-terminated payload.
//! The host supplies an adapter for default-ANSI conversion and the existing
//! `HTerm` backend. A serial-port crate was rejected because this window does not
//! open a device; it dispatches through an already configured backend handle.

use std::fmt;
use std::path::Path;

use iced::widget::{button, checkbox, column, row, scrollable, text, text_input};
use iced::{Element, Length};
use tiara_core::hterm::{
    EncodedTimedSequence, LineEndings, RuntimeApplyOutcome, RuntimeBackend, RuntimeError,
    RuntimeFileStore, TimedSequenceConfig, apply_runtime_sequence, prepare_nul_terminated_payload,
};

use crate::hterm_timed_sequence;
use crate::shared::window_shell;

pub const TITLE: &str = "Serial monitor";
pub const SCREENSHOT: &str = "screenshots/Serial_Monitor_Window.png";
pub const FORM_RESOURCE: &str = "HTerm";
pub const ORIGINAL_FUNCTION: Option<&str> = Some("014ba210");
const STATUS: &str = "Serial data";
const DEFAULT_SERIAL_MONITOR_OPTIONS: u32 = 1;
const ENTER_KEY_CODE: u16 = 0x0d;

/// The recovered `HTerm` configuration words whose Delphi field names are not
/// present in the executable evidence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NativeStartupConfiguration {
    pub field_0730: u32,
    pub field_0734: u32,
    pub field_0738: u32,
    pub field_073c: u32,
    pub field_0744: u32,
}

impl Default for NativeStartupConfiguration {
    fn default() -> Self {
        Self {
            field_0730: 0,
            field_0734: 8,
            field_0738: 1,
            field_073c: 115_200,
            field_0744: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TerminalState {
    #[default]
    Inactive,
    Active {
        handle: u64,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    Encoding(String),
    Backend(String),
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Encoding(message) | Self::Backend(message) => formatter.write_str(message),
        }
    }
}

pub trait Backend {
    /// Converts Unicode input with the process default ANSI code page.
    ///
    /// # Errors
    ///
    /// Returns an encoding error if the platform adapter cannot convert text.
    fn encode_default_ansi(&mut self, text: &str) -> Result<Vec<u8>, Error>;

    /// Sends a NUL-terminated byte buffer through a configured `HTerm` handle.
    ///
    /// # Errors
    ///
    /// Returns a backend error if dispatch does not return normally.
    fn send_text(&mut self, handle: u64, nul_terminated_payload: &[u8]) -> Result<(), Error>;
}

/// Supplies the registry and global-window effects owned by the application
/// shell rather than this Iced model.
pub trait LifecycleAdapter {
    /// Reads the `SermonOptions` registry value. `None` means that the value is
    /// absent and the recovered default value must be used.
    ///
    /// # Errors
    ///
    /// Returns a backend error when the settings store cannot be opened or
    /// read.
    fn load_serial_monitor_options(&mut self) -> Result<Option<u32>, Error>;

    /// Writes the `SermonOptions` registry value.
    ///
    /// # Errors
    ///
    /// Returns a backend error when the settings store cannot be opened or
    /// written.
    fn save_serial_monitor_options(&mut self, options: u32) -> Result<(), Error>;

    /// Selects the Delphi `caFree` close action.
    fn request_release_on_close(&mut self);

    /// Clears the application-owned reference to the serial-monitor window.
    fn clear_window_registration(&mut self);
}

/// Supplies native receive polling and the application refresh performed by
/// each active timer tick.
pub trait PollAdapter {
    /// Polls one configured `HTerm` handle and converts the returned native
    /// string to Unicode.
    ///
    /// # Errors
    ///
    /// Returns a backend error if native polling or conversion fails.
    fn poll_text(&mut self, handle: u64) -> Result<Option<String>, Error>;

    fn refresh_application(&mut self);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SendOutcome {
    Inactive,
    Sent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyDownOutcome {
    Ignored,
    Sent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PollOutcome {
    Inactive,
    NoData,
    Appended,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PendingAction {
    SendNow,
    OpenTimedSequence,
}

#[derive(Debug)]
pub struct Window {
    send_text: String,
    received_text: String,
    line_endings: LineEndings,
    native_startup_configuration: NativeStartupConfiguration,
    terminal_state: TerminalState,
    timed_sequence: EncodedTimedSequence,
    pending_action: Option<PendingAction>,
    error: Option<Error>,
}

impl Default for Window {
    fn default() -> Self {
        Self::new()
    }
}

impl Window {
    /// Ports Ghidra function `FUN_014ba210` at `0x014BA210`.
    #[must_use]
    pub fn new() -> Self {
        Self {
            send_text: String::new(),
            received_text: String::new(),
            line_endings: LineEndings {
                carriage_return: true,
                line_feed: false,
            },
            native_startup_configuration: NativeStartupConfiguration::default(),
            terminal_state: TerminalState::Inactive,
            timed_sequence: EncodedTimedSequence::default(),
            pending_action: None,
            error: None,
        }
    }
}

#[derive(Debug, Clone)]
pub enum Message {
    SendTextChanged(String),
    AddCarriageReturnChanged(bool),
    AddLineFeedChanged(bool),
    ClearReceived,
    SendRequested,
    OpenTimedSequence,
}

impl Window {
    pub fn update(&mut self, message: Message) {
        match message {
            Message::SendTextChanged(value) => self.send_text = value,
            Message::AddCarriageReturnChanged(value) => {
                self.line_endings.carriage_return = value;
            }
            Message::AddLineFeedChanged(value) => self.line_endings.line_feed = value,
            Message::ClearReceived => self.clear_received(),
            Message::SendRequested => self.pending_action = Some(PendingAction::SendNow),
            Message::OpenTimedSequence => {
                self.pending_action = Some(PendingAction::OpenTimedSequence);
            }
        }
    }

    /// Ports Ghidra function `FUN_014ba1a0` at `0x014BA1A0`.
    pub fn clear_received(&mut self) {
        self.received_text.clear();
    }

    /// Ports Ghidra function `FUN_014ba1e0` at `0x014BA1E0`.
    ///
    /// # Errors
    ///
    /// Returns a settings error before changing the close action or clearing
    /// the application window reference.
    pub fn close(&mut self, adapter: &mut impl LifecycleAdapter) -> Result<(), Error> {
        adapter.save_serial_monitor_options(line_ending_options(self.line_endings))?;
        adapter.request_release_on_close();
        adapter.clear_window_registration();
        self.deactivate();
        Ok(())
    }

    /// Ports Ghidra function `FUN_014ba280` at `0x014BA280`.
    ///
    /// # Errors
    ///
    /// Returns a settings error without changing the current check-box state.
    pub fn show(&mut self, adapter: &mut impl LifecycleAdapter) -> Result<(), Error> {
        let options = adapter
            .load_serial_monitor_options()?
            .unwrap_or(DEFAULT_SERIAL_MONITOR_OPTIONS);
        self.line_endings = line_endings_from_options(options);
        Ok(())
    }

    /// Ports Ghidra function `FUN_014ba290` at `0x014BA290`.
    ///
    /// # Errors
    ///
    /// Returns a backend error if the active handle cannot be polled. As in
    /// the recovered handler, the application refresh occurs after a normal
    /// poll even when it returns no text.
    pub fn poll_timer(&mut self, adapter: &mut impl PollAdapter) -> Result<PollOutcome, Error> {
        let TerminalState::Active { handle } = self.terminal_state else {
            return Ok(PollOutcome::Inactive);
        };
        let received = adapter.poll_text(handle)?;
        let outcome = match received.as_deref() {
            Some(text) if !text.is_empty() => {
                self.received_text.push_str(text);
                PollOutcome::Appended
            }
            Some(_) | None => PollOutcome::NoData,
        };
        adapter.refresh_application();
        Ok(outcome)
    }

    /// Ports Ghidra function `FUN_014ba450` at `0x014BA450`.
    ///
    /// The recovered handler does not consume or rewrite the key value.
    ///
    /// # Errors
    ///
    /// Returns an encoding or backend error from the Enter-key send path.
    pub fn send_key_down(
        &mut self,
        key_code: u16,
        backend: &mut impl Backend,
    ) -> Result<KeyDownOutcome, Error> {
        if key_code != ENTER_KEY_CODE {
            return Ok(KeyDownOutcome::Ignored);
        }
        match self.send_now(backend)? {
            SendOutcome::Inactive => Ok(KeyDownOutcome::Ignored),
            SendOutcome::Sent => Ok(KeyDownOutcome::Sent),
        }
    }

    /// Ports Ghidra function `FUN_014ba4f0` at `0x014BA4F0`.
    ///
    /// # Errors
    ///
    /// Returns an encoding or backend error. The input remains available when
    /// either adapter fails before normal backend return.
    pub fn send_now(&mut self, backend: &mut impl Backend) -> Result<SendOutcome, Error> {
        let TerminalState::Active { handle } = self.terminal_state else {
            return Ok(SendOutcome::Inactive);
        };
        let encoded = backend.encode_default_ansi(&self.send_text)?;
        self.dispatch_prepared(handle, encoded, backend)?;
        Ok(SendOutcome::Sent)
    }

    /// Ports Ghidra function `FUN_014ba390` at `0x014BA390`.
    ///
    /// # Errors
    ///
    /// Returns a backend error without clearing the input if dispatch does not
    /// return normally.
    pub fn dispatch_prepared(
        &mut self,
        handle: u64,
        encoded: Vec<u8>,
        backend: &mut impl Backend,
    ) -> Result<(), Error> {
        let payload = prepare_nul_terminated_payload(encoded, self.line_endings);
        backend.send_text(handle, &payload)?;
        self.send_text.clear();
        self.error = None;
        Ok(())
    }

    /// Ports Ghidra function `FUN_014ba580` at `0x014BA580`.
    #[must_use]
    pub fn open_timed_sequence_editor(&self) -> hterm_timed_sequence::Window {
        hterm_timed_sequence::Window::from_encoded(&self.timed_sequence)
    }

    pub const fn activate(&mut self, handle: u64) {
        self.terminal_state = TerminalState::Active { handle };
    }

    pub const fn deactivate(&mut self) {
        self.terminal_state = TerminalState::Inactive;
    }

    pub fn append_received(&mut self, text: &str) {
        self.received_text.push_str(text);
    }

    pub fn set_send_text(&mut self, text: impl Into<String>) {
        self.send_text = text.into();
    }

    pub fn set_timed_sequence(&mut self, config: &TimedSequenceConfig) {
        self.timed_sequence = EncodedTimedSequence::from_config(config);
    }

    pub fn set_encoded_timed_sequence(&mut self, config: EncodedTimedSequence) {
        self.timed_sequence = config;
    }

    pub fn load_serialized_timed_sequence(&mut self, text: &str, enabled: bool) {
        self.timed_sequence.replace_from_text(text, enabled);
    }

    /// Applies the stored timed sequence to a configured runtime backend.
    ///
    /// # Errors
    ///
    /// Returns a transport-file or backend-adapter error.
    pub fn apply_timed_sequence_runtime(
        &self,
        handle: u64,
        working_directory: &Path,
        store: &mut impl RuntimeFileStore,
        backend: &mut impl RuntimeBackend,
    ) -> Result<RuntimeApplyOutcome, RuntimeError> {
        apply_runtime_sequence(
            &self.timed_sequence,
            handle,
            working_directory,
            store,
            backend,
        )
    }

    #[must_use]
    pub fn send_text(&self) -> &str {
        &self.send_text
    }

    #[must_use]
    pub fn received_text(&self) -> &str {
        &self.received_text
    }

    #[must_use]
    pub fn timed_sequence(&self) -> TimedSequenceConfig {
        self.timed_sequence.decode()
    }

    #[must_use]
    pub const fn encoded_timed_sequence(&self) -> &EncodedTimedSequence {
        &self.timed_sequence
    }

    #[must_use]
    pub const fn line_endings(&self) -> LineEndings {
        self.line_endings
    }

    #[must_use]
    pub const fn native_startup_configuration(&self) -> NativeStartupConfiguration {
        self.native_startup_configuration
    }

    #[must_use]
    pub const fn take_pending_action(&mut self) -> Option<PendingAction> {
        self.pending_action.take()
    }

    #[must_use]
    pub const fn error(&self) -> Option<&Error> {
        self.error.as_ref()
    }

    /// Builds the controls associated with `SCREENSHOT` and `FORM_RESOURCE`.
    /// `ORIGINAL_FUNCTION` preserves the recovered function connection when available.
    pub fn view(&self) -> Element<'_, Message> {
        let received = column![
            row![
                button("Clear received").on_press(Message::ClearReceived),
                text("Received data"),
            ]
            .spacing(20),
            scrollable(text(&self.received_text)).height(Length::Fill),
        ]
        .height(Length::FillPortion(3));
        let transmitted = column![
            text("Transmitted data"),
            row![
                text("Send now:"),
                text_input("", &self.send_text).on_input(Message::SendTextChanged),
                button("Send").on_press(Message::SendRequested),
                checkbox("Add \\r", self.line_endings.carriage_return)
                    .on_toggle(Message::AddCarriageReturnChanged),
                checkbox("Add \\n", self.line_endings.line_feed)
                    .on_toggle(Message::AddLineFeedChanged),
            ]
            .spacing(8),
            row![
                text("Timed sequence:"),
                button("Set...").on_press(Message::OpenTimedSequence),
            ]
            .spacing(8),
        ]
        .spacing(8)
        .height(Length::FillPortion(1));
        let body = column![received, transmitted]
            .spacing(8)
            .padding(8)
            .height(Length::Fill);

        window_shell::frame(
            TITLE,
            window_shell::empty_menu(),
            window_shell::empty_menu(),
            body.into(),
            STATUS,
        )
    }
}

const fn line_endings_from_options(options: u32) -> LineEndings {
    LineEndings {
        carriage_return: options & 1 != 0,
        line_feed: options & 2 != 0,
    }
}

const fn line_ending_options(line_endings: LineEndings) -> u32 {
    let carriage_return = if line_endings.carriage_return { 1 } else { 0 };
    let line_feed = if line_endings.line_feed { 2 } else { 0 };
    carriage_return | line_feed
}

#[cfg(test)]
mod serial_monitor_tests;
