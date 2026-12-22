//! Single-calculation progress dialog controls.
//!
//! `iced` supplies the window state, messages, and widgets. The calculation
//! callback, main-window command route, and display timer remain host adapters
//! because they belong to the application runtime.

use std::time::Duration;

use iced::widget::{button, column, container, progress_bar, row, text};
use iced::{Alignment, Element, Length};

pub const TITLE: &str = "Calculating";
pub const FORM_RESOURCE: &str = "PercentageDlg";
pub const MAIN_WINDOW_CONTROL_MESSAGE: u32 = 0x123b;

const REQUEST_MODAL_RESULT: i16 = -11;
const NORMAL_MODAL_RESULT: i16 = 0;
const DISPLAY_UPDATE_INTERVAL: Duration = Duration::from_millis(100);
const PAUSE_CAPTION: &str = "Pause|Run";
const NOTEBOOK_PAGE_WIDTH: u16 = 150;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum CalculationPhase {
    #[default]
    Running,
    Paused,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum RequestState {
    #[default]
    Idle,
    Pending,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ClosePermission {
    #[default]
    Blocked,
    Allowed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MainWindowCommand {
    Cancel = 1,
    Preview = 2,
    Resume = 3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProgressTimeMarker(pub u64);

pub trait ProgressDialogHost {
    /// Invokes the calculation-owned cancel callback when one is available.
    fn cancel_running_calculation(&mut self);

    /// Sends one `0x123b` command when the main window is available.
    fn send_main_window_command(&mut self, command: MainWindowCommand);

    /// Removes the periodic display-update callback.
    fn remove_display_updates(&mut self);

    /// Registers the periodic display-update callback.
    fn schedule_display_updates(&mut self, interval: Duration);
}

pub trait ProgressDialogLifecycleHost {
    fn current_time_marker(&mut self) -> ProgressTimeMarker;
    fn automation_mode_active(&mut self) -> bool;
    fn main_window_available(&mut self) -> bool;
    fn set_main_controls_enabled(&mut self, enabled: bool);
    fn application_window_count(&mut self) -> usize;
    fn set_application_window_enabled(&mut self, index: usize, enabled: bool);
    fn set_main_close_command_enabled(&mut self, enabled: bool);
}

pub trait ProgressDialogCreationHost {
    fn layout_metrics(&mut self) -> [i32; 3];
    fn initialize_progress_display(&mut self);
    fn pause_caption(&mut self) -> String;
    fn reset_shared_percentage(&mut self);
    fn apply_dialog_theme(&mut self);
    fn application_title(&mut self) -> String;
    fn title_separator(&mut self) -> String;
    fn dialog_caption(&mut self) -> String;
}

pub trait ProgressDialogDestroyHost {
    fn remove_display_updates(&mut self);
    fn restore_application_title(&mut self, title: &str);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Message {
    CancelPressed,
    PreviewPressed,
    PauseResumePressed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Window {
    phase: CalculationPhase,
    close_permission: ClosePermission,
    preview_request: RequestState,
    pause_request: RequestState,
    modal_result: i16,
    stored_pause_caption: String,
    displayed_pause_caption: String,
    progress_percent: u8,
    status_text: String,
    shown_at: Option<ProgressTimeMarker>,
    layout_metrics: [i32; 3],
    title_template: String,
    application_title: String,
    button_page_width: u16,
    message_page_width: u16,
}

impl Default for Window {
    fn default() -> Self {
        Self {
            phase: CalculationPhase::Running,
            close_permission: ClosePermission::Blocked,
            preview_request: RequestState::Idle,
            pause_request: RequestState::Idle,
            modal_result: NORMAL_MODAL_RESULT,
            stored_pause_caption: PAUSE_CAPTION.to_owned(),
            displayed_pause_caption: caption_before_separator(PAUSE_CAPTION).to_owned(),
            progress_percent: 0,
            status_text: String::new(),
            shown_at: None,
            layout_metrics: [0; 3],
            title_template: String::new(),
            application_title: String::new(),
            button_page_width: 0,
            message_page_width: 0,
        }
    }
}

impl Window {
    pub fn update(&mut self, message: Message, host: &mut impl ProgressDialogHost) {
        match message {
            Message::CancelPressed => self.request_cancellation(host),
            Message::PreviewPressed => self.request_preview(host),
            Message::PauseResumePressed => self.request_pause_or_resume(host),
        }
    }

    /// Implements Ghidra function `FUN_01af1560` at `0x01AF1560`.
    ///
    /// Captures the three recovered layout metrics, initializes the progress
    /// display, stores the two-part Pause/Run caption while displaying its
    /// first part, resets the shared percentage, and applies the dialog theme.
    /// It also stores the application title and builds the percentage-bearing
    /// window-title template from the application and dialog captions.
    pub fn create(&mut self, host: &mut impl ProgressDialogCreationHost) {
        self.layout_metrics = host.layout_metrics();
        host.initialize_progress_display();
        self.stored_pause_caption = host.pause_caption();
        caption_before_separator(&self.stored_pause_caption)
            .clone_into(&mut self.displayed_pause_caption);
        host.reset_shared_percentage();
        host.apply_dialog_theme();

        let application_title = host.application_title();
        let separator = host.title_separator();
        let dialog_caption = host.dialog_caption();
        self.title_template =
            format!("{application_title}{separator}{dialog_caption} - {{percent}}%");
        self.application_title = application_title;
    }

    /// Implements Ghidra function `FUN_01af12a0` at `0x01AF12A0`.
    ///
    /// Records the progress dialog's show-time marker. In normal interactive
    /// mode with a main window, it disables the calculation-sensitive main
    /// controls, every current application window, and the main window close
    /// command. Automation mode and a missing main window keep the application
    /// controls unchanged.
    pub fn show(&mut self, host: &mut impl ProgressDialogLifecycleHost) {
        self.shown_at = Some(host.current_time_marker());
        if host.automation_mode_active() || !host.main_window_available() {
            return;
        }

        host.set_main_controls_enabled(false);
        let window_count = host.application_window_count();
        for index in 0..window_count {
            host.set_application_window_enabled(index, false);
        }
        host.set_main_close_command_enabled(false);
    }

    /// Implements Ghidra function `FUN_01af1410` at `0x01AF1410`.
    ///
    /// Restores the calculation-sensitive main controls, every current
    /// application window, and the main close command when the progress dialog
    /// hides. A missing main window is a no-op. This path does not repeat the
    /// show-time automation-mode check.
    pub fn hide(&mut self, host: &mut impl ProgressDialogLifecycleHost) {
        if !host.main_window_available() {
            return;
        }

        host.set_main_controls_enabled(true);
        let window_count = host.application_window_count();
        for index in 0..window_count {
            host.set_application_window_enabled(index, true);
        }
        host.set_main_close_command_enabled(true);
    }

    /// Implements Ghidra function `FUN_01af1790` at `0x01AF1790`.
    ///
    /// Removes the progress dialog's periodic display callback, then restores
    /// the application title captured during creation.
    pub fn destroy(&mut self, host: &mut impl ProgressDialogDestroyHost) {
        host.remove_display_updates();
        host.restore_application_title(&self.application_title);
    }

    /// Implements Ghidra function `FUN_01af17e0` at `0x01AF17E0`.
    ///
    /// Refreshes the Iced pause button from the stored two-part caption when
    /// the dialog activates. Running state displays the text before the `|`;
    /// paused state displays the text after it.
    pub fn activate(&mut self) {
        let caption = match self.phase {
            CalculationPhase::Running => caption_before_separator(&self.stored_pause_caption),
            CalculationPhase::Paused => caption_after_separator(&self.stored_pause_caption),
        };
        caption.clone_into(&mut self.displayed_pause_caption);
    }

    /// Implements Ghidra function `FUN_01af19d0` at `0x01AF19D0`.
    ///
    /// Sets the active Iced button notebook page to the recovered fixed width
    /// of 150 pixels after the selected page changes.
    pub const fn button_notebook_changed(&mut self) {
        self.button_page_width = NOTEBOOK_PAGE_WIDTH;
    }

    /// Implements Ghidra function `FUN_01af1a00` at `0x01AF1A00`.
    ///
    /// Sets the active Iced message notebook page to the recovered fixed width
    /// of 150 pixels after the selected page changes.
    pub const fn message_notebook_changed(&mut self) {
        self.message_page_width = NOTEBOOK_PAGE_WIDTH;
    }

    /// Ports Ghidra function `FUN_01af11d0` at `0x01AF11D0`.
    ///
    /// Cancellation always permits the modal dialog to close. Running state
    /// invokes the optional calculation callback through the host. Paused
    /// state sends main-window command 1 when that route is available.
    pub fn request_cancellation(&mut self, host: &mut impl ProgressDialogHost) {
        self.close_permission = ClosePermission::Allowed;
        match self.phase {
            CalculationPhase::Running => host.cancel_running_calculation(),
            CalculationPhase::Paused => {
                host.send_main_window_command(MainWindowCommand::Cancel);
            }
        }
    }

    /// Ports Ghidra function `FUN_01af1240` at `0x01AF1240`.
    ///
    /// Running state creates one pending preview request and sets modal result
    /// -11. A repeated request is a no-op. Paused state sends main-window
    /// command 2 without changing the one-shot request flag.
    pub fn request_preview(&mut self, host: &mut impl ProgressDialogHost) {
        match self.phase {
            CalculationPhase::Running => {
                if self.preview_request == RequestState::Idle {
                    self.preview_request = RequestState::Pending;
                    self.modal_result = REQUEST_MODAL_RESULT;
                }
            }
            CalculationPhase::Paused => {
                host.send_main_window_command(MainWindowCommand::Preview);
            }
        }
    }

    /// Ports Ghidra function `FUN_01af18b0` at `0x01AF18B0`.
    ///
    /// A new running-state pause request removes display updates, sets the
    /// one-shot request, and sets modal result -11. A repeated request is a
    /// no-op. Paused state sends command 3 when possible, resumes locally,
    /// displays `Pause`, and restarts 100 millisecond updates.
    pub fn request_pause_or_resume(&mut self, host: &mut impl ProgressDialogHost) {
        match self.phase {
            CalculationPhase::Running => {
                if self.pause_request == RequestState::Idle {
                    host.remove_display_updates();
                    self.pause_request = RequestState::Pending;
                    self.modal_result = REQUEST_MODAL_RESULT;
                }
            }
            CalculationPhase::Paused => {
                host.send_main_window_command(MainWindowCommand::Resume);
                self.phase = CalculationPhase::Running;
                caption_before_separator(&self.stored_pause_caption)
                    .clone_into(&mut self.displayed_pause_caption);
                host.schedule_display_updates(DISPLAY_UPDATE_INTERVAL);
            }
        }
    }

    /// Records that calculation code consumed the preview request.
    pub fn complete_preview_request(&mut self) {
        if self.preview_request == RequestState::Pending {
            self.preview_request = RequestState::Idle;
            self.modal_result = NORMAL_MODAL_RESULT;
        }
    }

    /// Records that calculation code consumed the pause request and paused.
    pub fn enter_paused_state(&mut self) {
        if self.pause_request == RequestState::Pending {
            self.pause_request = RequestState::Idle;
            self.modal_result = NORMAL_MODAL_RESULT;
            self.phase = CalculationPhase::Paused;
            caption_after_separator(&self.stored_pause_caption)
                .clone_into(&mut self.displayed_pause_caption);
        }
    }

    pub fn set_progress(&mut self, percent: u8, status: impl Into<String>) {
        self.progress_percent = percent.min(100);
        self.status_text = status.into();
    }

    #[must_use]
    pub const fn phase(&self) -> CalculationPhase {
        self.phase
    }

    /// Implements Ghidra function `FUN_01af18a0` at `0x01AF18A0`.
    ///
    /// Supplies the Iced close request with the stored close-permission state.
    /// Cancellation changes this state to allowed; otherwise the dialog blocks
    /// an external close request.
    #[must_use]
    pub const fn can_close(&self) -> bool {
        matches!(self.close_permission, ClosePermission::Allowed)
    }

    #[must_use]
    pub const fn preview_request(&self) -> RequestState {
        self.preview_request
    }

    #[must_use]
    pub const fn pause_request(&self) -> RequestState {
        self.pause_request
    }

    #[must_use]
    pub const fn modal_result(&self) -> i16 {
        self.modal_result
    }

    #[must_use]
    pub fn pause_button_caption(&self) -> &str {
        &self.displayed_pause_caption
    }

    #[must_use]
    pub const fn shown_at(&self) -> Option<ProgressTimeMarker> {
        self.shown_at
    }

    #[must_use]
    pub const fn layout_metrics(&self) -> [i32; 3] {
        self.layout_metrics
    }

    #[must_use]
    pub fn title_template(&self) -> &str {
        &self.title_template
    }

    #[must_use]
    pub fn application_title(&self) -> &str {
        &self.application_title
    }

    #[must_use]
    pub const fn button_page_width(&self) -> u16 {
        self.button_page_width
    }

    #[must_use]
    pub const fn message_page_width(&self) -> u16 {
        self.message_page_width
    }

    #[must_use]
    pub fn view(&self) -> Element<'_, Message> {
        container(
            column![
                text(&self.status_text),
                progress_bar(0.0..=100.0, f32::from(self.progress_percent)),
                row![
                    button("Cancel").on_press(Message::CancelPressed),
                    button("Preview").on_press(Message::PreviewPressed),
                    button(self.displayed_pause_caption.as_str())
                        .on_press(Message::PauseResumePressed),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            ]
            .spacing(12),
        )
        .padding(16)
        .width(Length::Fill)
        .into()
    }
}

fn caption_before_separator(caption: &str) -> &str {
    caption
        .split_once('|')
        .map_or(caption, |(before, _)| before)
}

fn caption_after_separator(caption: &str) -> &str {
    caption.split_once('|').map_or(caption, |(_, after)| after)
}

#[cfg(test)]
mod percentage_dialog_tests;
