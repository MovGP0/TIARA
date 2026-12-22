use iced::widget::{button, column, container, progress_bar, row, text};
use iced::{Element, Length, Task};
use tiara_core::trial_notice::{StartupOutcome, TrialPage, TrialPeriod};

pub const TITLE: &str = "TINA Notice";
pub const FORM_RESOURCE: &str = "TrialForm";
pub const PROGRESS_MAXIMUM: u16 = 100;
pub const LIBRARY_EVALUATION: &str = "iced 0.13 supplies modal UI state and messages; Rust enums supply typed startup and URL decisions; std has no cross-platform browser launcher, and the maintained webbrowser crate is not otherwise needed, so a narrow UrlLauncher adapter keeps external navigation host-owned and testable";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Message {
    BuyNow,
    Continue,
    Distributors,
}

pub trait UrlLauncher {
    type Error;

    /// Opens the fixed page with the host's external browser integration.
    ///
    /// # Errors
    ///
    /// Returns the host launcher error when the browser cannot be opened. The
    /// recovered trial-notice actions intentionally ignore this result.
    fn open(&mut self, page: TrialPage) -> Result<(), Self::Error>;
}

pub trait TrialNoticeStartupAdapter {
    fn trial_period(&mut self) -> TrialPeriod;
    fn show_trial_notice(&mut self, period: TrialPeriod) -> StartupOutcome;
    fn request_termination(&mut self);
}

pub trait TrialExpiryDateSource {
    type Error;

    /// Returns the host's current calendar-day value.
    ///
    /// # Errors
    ///
    /// Returns a host error when the current day is unavailable.
    fn current_day(&mut self) -> Result<i64, Self::Error>;

    /// Returns the modification day when the named application file exists.
    ///
    /// # Errors
    ///
    /// Returns a host error when file metadata cannot be read.
    fn modified_day(&mut self, file_name: &str) -> Result<Option<i64>, Self::Error>;

    /// Returns the date stored in the executable's comment information.
    ///
    /// # Errors
    ///
    /// Returns a host error when the version information is absent or invalid.
    fn executable_comment_day(&mut self) -> Result<i64, Self::Error>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NoticeMessageMode {
    Welcome,
    Expired,
}

#[derive(Debug)]
pub struct Window {
    period: TrialPeriod,
    close_allowed: bool,
    visible: bool,
    outcome: Option<StartupOutcome>,
    pending_page: Option<TrialPage>,
    progress_position: u16,
    days_left_label: String,
    total_days_label: String,
    message_mode: NoticeMessageMode,
    expiry_message: String,
}

impl Window {
    #[must_use]
    pub fn new(period: TrialPeriod) -> Self {
        let mut window = Self {
            period,
            close_allowed: false,
            visible: true,
            outcome: None,
            pending_page: None,
            progress_position: PROGRESS_MAXIMUM,
            days_left_label: String::new(),
            total_days_label: String::new(),
            message_mode: NoticeMessageMode::Welcome,
            expiry_message: String::new(),
        };
        window.form_activate();
        window
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::BuyNow => self.buy_now(),
            Message::Continue => self.continue_startup(),
            Message::Distributors => self.open_distributors(),
        }
        Task::none()
    }

    /// Implements Ghidra function `FUN_01545dc0` at `0x01545DC0`.
    ///
    /// The fixed order page is queued for the host launcher. The modal can
    /// close and reports that normal startup must stop, regardless of whether
    /// the later external launch succeeds.
    pub const fn buy_now(&mut self) {
        self.choose_external_page(TrialPage::Order);
    }

    /// Implements Ghidra function `FUN_01545ef0` at `0x01545EF0`.
    ///
    /// Continue permits the modal to close without setting the independent
    /// stop-startup state or requesting an external page.
    pub const fn continue_startup(&mut self) {
        self.close_allowed = true;
        self.visible = false;
        self.outcome = Some(StartupOutcome::Continue);
    }

    /// Implements Ghidra function `FUN_01545f10` at `0x01545F10`.
    ///
    /// The fixed distributor page is queued for the host launcher. The modal
    /// then closes with the stop-startup result even when launching fails.
    pub const fn open_distributors(&mut self) {
        self.choose_external_page(TrialPage::Distributors);
    }

    pub fn launch_pending_page(&mut self, launcher: &mut impl UrlLauncher) -> bool {
        let Some(page) = self.pending_page.take() else {
            return false;
        };
        let _ = launcher.open(page);
        true
    }

    /// Refreshes the progress bar and trial-day labels when the form activates.
    ///
    /// Reimplements Ghidra function `FUN_01546070` at `0x01546070`. The
    /// remaining-day ratio is scaled to the progress bar's recovered maximum
    /// and rounded to the nearest position. The labels show the remaining days
    /// and the total trial length. Iced supplies the progress widget and Rust's
    /// standard formatting supplies the label text.
    pub fn form_activate(&mut self) {
        let days_left = self.period.remaining_days();
        self.progress_position = if self.period.total_days == 0 {
            0
        } else {
            scale_trial_progress(days_left, self.period.total_days)
        };
        self.days_left_label = format!("{days_left} days left");
        self.total_days_label = self.period.total_days.to_string();
    }

    /// Prepares the optional expired-trial display from read-only date data.
    ///
    /// Reimplements Ghidra function `FUN_015461c0` at `0x015461C0`. The
    /// guarded path hides the normal welcome label and shows the expiry label.
    /// It selects `license.ini`, then `setup.ini`, then the executable comment
    /// date as its display reference. It subtracts the total trial length from
    /// the absolute day difference and clamps the displayed result to zero.
    /// This method does not decide whether a license is valid.
    ///
    /// Rust's standard result and integer types provide the error and date-day
    /// contract. The host adapter owns platform file and version-information
    /// access, so no extra filesystem or licensing crate is required.
    ///
    /// # Errors
    ///
    /// Returns the host adapter error. Visibility changes made before a date
    /// error remain in place, as they do in the recovered event order.
    pub fn form_create<S>(&mut self, show_expiry: bool, dates: &mut S) -> Result<bool, S::Error>
    where
        S: TrialExpiryDateSource,
    {
        if !show_expiry {
            return Ok(false);
        }

        self.message_mode = NoticeMessageMode::Expired;

        let reference_day = if let Some(day) = dates.modified_day("license.ini")? {
            day
        } else if let Some(day) = dates.modified_day("setup.ini")? {
            day
        } else {
            dates.executable_comment_day()?
        };
        let elapsed_days = dates.current_day()?.abs_diff(reference_day);
        let expired_days = elapsed_days.saturating_sub(u64::from(self.period.total_days));
        let expired_days = u32::try_from(expired_days).unwrap_or(u32::MAX);
        self.expiry_message = format!("Trial expired {expired_days} days ago.");
        Ok(true)
    }

    /// Returns the close permission without changing dialog state.
    ///
    /// Reimplements Ghidra function `FUN_015461b0` at `0x015461B0`.
    /// The boolean is held directly in iced dialog state, so no additional
    /// close-policy library is required.
    #[must_use]
    pub const fn query_close(&self) -> bool {
        self.close_allowed
    }

    #[must_use]
    pub fn view(&self) -> Element<'_, Message> {
        container(
            column![
                text(TITLE).size(24),
                text(if self.message_mode == NoticeMessageMode::Expired {
                    &self.expiry_message
                } else {
                    "Trial period"
                }),
                text(&self.days_left_label),
                row![
                    text("0"),
                    progress_bar(
                        0.0..=f32::from(PROGRESS_MAXIMUM),
                        f32::from(self.progress_position)
                    ),
                    text(&self.total_days_label),
                ]
                .spacing(8),
                row![
                    button("Buy Now").on_press(Message::BuyNow),
                    button("Continue").on_press(Message::Continue),
                ]
                .spacing(8),
                button("Distributors").on_press(Message::Distributors),
            ]
            .spacing(12),
        )
        .padding(16)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }

    #[must_use]
    pub const fn period(&self) -> TrialPeriod {
        self.period
    }

    #[must_use]
    pub const fn outcome(&self) -> Option<StartupOutcome> {
        self.outcome
    }

    #[must_use]
    pub const fn pending_page(&self) -> Option<TrialPage> {
        self.pending_page
    }

    #[must_use]
    pub const fn is_visible(&self) -> bool {
        self.visible
    }

    #[must_use]
    pub const fn progress_position(&self) -> u16 {
        self.progress_position
    }

    #[must_use]
    pub fn days_left_label(&self) -> &str {
        &self.days_left_label
    }

    #[must_use]
    pub fn total_days_label(&self) -> &str {
        &self.total_days_label
    }

    #[must_use]
    pub const fn welcome_visible(&self) -> bool {
        matches!(self.message_mode, NoticeMessageMode::Welcome)
    }

    #[must_use]
    pub const fn expiry_message_visible(&self) -> bool {
        matches!(self.message_mode, NoticeMessageMode::Expired)
    }

    #[must_use]
    pub fn expiry_message(&self) -> &str {
        &self.expiry_message
    }

    const fn choose_external_page(&mut self, page: TrialPage) {
        self.pending_page = Some(page);
        self.close_allowed = true;
        self.visible = false;
        self.outcome = Some(StartupOutcome::Stop);
    }
}

fn scale_trial_progress(days_left: u32, total_days: u32) -> u16 {
    let denominator = u64::from(total_days);
    let numerator = u64::from(days_left) * u64::from(PROGRESS_MAXIMUM);
    let quotient = numerator / denominator;
    let remainder = numerator % denominator;
    let complement = denominator - remainder;
    let round_up = remainder > complement || (remainder == complement && quotient % 2 == 1);
    let rounded = quotient + u64::from(round_up);
    u16::try_from(rounded).unwrap_or(PROGRESS_MAXIMUM)
}

/// Implements Ghidra function `FUN_01546460` at `0x01546460`.
///
/// When the caller does not request the notice, startup continues without
/// calculating state or constructing a modal. Otherwise, the adapter supplies
/// the trial display, runs the modal, and receives a termination request only
/// for the modal's stop result. Rust ownership destroys the modal after use.
pub fn run_startup_gate(
    show_notice: bool,
    adapter: &mut impl TrialNoticeStartupAdapter,
) -> StartupOutcome {
    if !show_notice {
        return StartupOutcome::Continue;
    }
    let period = adapter.trial_period();
    let outcome = adapter.show_trial_notice(period);
    if outcome == StartupOutcome::Stop {
        adapter.request_termination();
    }
    outcome
}

#[cfg(test)]
mod trial_notice_startup_tests;
