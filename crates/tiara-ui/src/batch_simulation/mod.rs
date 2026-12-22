use std::array;
use std::fmt;

use iced::widget::{button, checkbox, column, container, row, text, text_input};
use iced::{Element, Length};

pub const TITLE: &str = "Batch simulation";
pub const SCREENSHOT: &str = "screenshots/Batch_Simulation.png";
pub const ORIGINAL_FUNCTION: Option<&str> = Some("01c49730");
pub const FORM_RESOURCE: &str = "BatchSimulationDlg";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnalysisKind {
    Transient,
    AcTransfer,
    DcTransfer,
    Noise,
}

impl AnalysisKind {
    pub const ALL: [Self; 4] = [
        Self::Transient,
        Self::AcTransfer,
        Self::DcTransfer,
        Self::Noise,
    ];

    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::Transient => 0,
            Self::AcTransfer => 1,
            Self::DcTransfer => 2,
            Self::Noise => 3,
        }
    }

    #[must_use]
    pub const fn caption(self) -> &'static str {
        match self {
            Self::Transient => "Transient",
            Self::AcTransfer => "AC Transfer",
            Self::DcTransfer => "DC Transfer",
            Self::Noise => "Noise",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AcCoreSettings {
    pub start_frequency: String,
    pub end_frequency: String,
    pub points: u16,
    pub logarithmic: bool,
    pub diagram_flags: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BatchIncludeFlags([bool; 4]);

impl BatchIncludeFlags {
    #[must_use]
    pub const fn contains(&self, kind: AnalysisKind) -> bool {
        self.0[kind.index()]
    }

    pub const fn set(&mut self, kind: AnalysisKind, included: bool) {
        self.0[kind.index()] = included;
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchSettings {
    frame_values: [String; 4],
    ac_core: AcCoreSettings,
    include: BatchIncludeFlags,
}

impl Default for BatchSettings {
    fn default() -> Self {
        Self {
            frame_values: array::from_fn(|_| String::new()),
            ac_core: AcCoreSettings::default(),
            include: BatchIncludeFlags::default(),
        }
    }
}

impl BatchSettings {
    #[must_use]
    pub fn frame_value(&self, kind: AnalysisKind) -> &str {
        &self.frame_values[kind.index()]
    }

    #[must_use]
    pub const fn ac_core(&self) -> &AcCoreSettings {
        &self.ac_core
    }

    #[must_use]
    pub const fn include(&self) -> &BatchIncludeFlags {
        &self.include
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum FrameValidation {
    #[default]
    Valid,
    CrossField(String),
    Parser(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FrameDraft {
    value: String,
    ac_core: Option<AcCoreSettings>,
    validation: FrameValidation,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FirstErrorLatch {
    message: Option<String>,
}

impl FirstErrorLatch {
    /// Implements Ghidra function `FUN_01b1cf30` at `0x01B1CF30`.
    ///
    /// Stores and presents only the first validation error until the latch is reset.
    pub fn report_first(&mut self, message: impl Into<String>) -> Option<&str> {
        if self.message.is_none() {
            self.message = Some(message.into());
            return self.message.as_deref();
        }
        None
    }

    #[must_use]
    pub const fn is_set(&self) -> bool {
        self.message.is_some()
    }

    pub fn clear(&mut self) {
        self.message = None;
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchCollectionError {
    pub frame: AnalysisKind,
    pub message: String,
}

impl fmt::Display for BatchCollectionError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.frame.caption(), self.message)
    }
}

impl std::error::Error for BatchCollectionError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    IncludeChanged(AnalysisKind, bool),
    FrameValueChanged(AnalysisKind, String),
    Accept,
    Cancel,
}

#[derive(Debug, Clone)]
pub struct Window {
    drafts: [FrameDraft; 4],
    include: BatchIncludeFlags,
    settings: BatchSettings,
    errors: [FirstErrorLatch; 4],
    displayed_errors: Vec<(AnalysisKind, String)>,
    parser_error: Option<BatchCollectionError>,
    modal_result: Option<u8>,
}

impl Default for Window {
    fn default() -> Self {
        Self {
            drafts: array::from_fn(|_| FrameDraft::default()),
            include: BatchIncludeFlags::default(),
            settings: BatchSettings::default(),
            errors: array::from_fn(|_| FirstErrorLatch::default()),
            displayed_errors: Vec::new(),
            parser_error: None,
            modal_result: None,
        }
    }
}

impl Window {
    pub fn update(&mut self, message: Message) {
        match message {
            Message::IncludeChanged(kind, included) => self.include.set(kind, included),
            Message::FrameValueChanged(kind, value) => {
                self.drafts[kind.index()].value = value;
            }
            Message::Accept => self.attempt_accept(),
            Message::Cancel => self.modal_result = Some(2),
        }
    }

    pub fn set_frame_validation(&mut self, kind: AnalysisKind, validation: FrameValidation) {
        self.drafts[kind.index()].validation = validation;
    }

    pub fn set_ac_core_draft(&mut self, settings: AcCoreSettings) {
        self.drafts[AnalysisKind::AcTransfer.index()].ac_core = Some(settings);
    }

    /// Implements Ghidra function `FUN_01c49890` at `0x01C49890`.
    ///
    /// Collects all four frames in fixed order without using the include flags as guards.
    /// Valid frames commit independently. Include flags commit after all collectors return.
    ///
    /// # Errors
    ///
    /// Returns the first parser error. Earlier frame commits remain, and later frames and
    /// include flags are not processed.
    pub fn validate_and_commit(&mut self) -> Result<(), BatchCollectionError> {
        for kind in AnalysisKind::ALL {
            let index = kind.index();
            match self.drafts[index].validation.clone() {
                FrameValidation::Valid => {
                    self.settings.frame_values[index].clone_from(&self.drafts[index].value);
                    if kind == AnalysisKind::AcTransfer
                        && let Some(ac_core) = &self.drafts[index].ac_core
                    {
                        self.settings.ac_core.clone_from(ac_core);
                    }
                }
                FrameValidation::CrossField(message) => {
                    let presented = self.errors[index].report_first(message).map(str::to_owned);
                    if let Some(message) = presented {
                        self.displayed_errors.push((kind, message));
                    }
                }
                FrameValidation::Parser(message) => {
                    return Err(BatchCollectionError {
                        frame: kind,
                        message,
                    });
                }
            }
        }
        self.settings.include.clone_from(&self.include);
        Ok(())
    }

    /// Implements Ghidra function `FUN_01c496b0` at `0x01C496B0`.
    ///
    /// Allows closing only when every frame error latch is clear, then resets all latches.
    #[must_use]
    pub fn query_close(&mut self) -> bool {
        let can_close = self.errors.iter().all(|error| !error.is_set());
        for error in &mut self.errors {
            error.clear();
        }
        can_close
    }

    fn attempt_accept(&mut self) {
        self.parser_error = None;
        match self.validate_and_commit() {
            Ok(()) => {
                if self.query_close() {
                    self.modal_result = Some(1);
                }
            }
            Err(error) => self.parser_error = Some(error),
        }
    }

    #[must_use]
    pub const fn settings(&self) -> &BatchSettings {
        &self.settings
    }

    #[must_use]
    pub const fn modal_result(&self) -> Option<u8> {
        self.modal_result
    }

    #[must_use]
    pub const fn parser_error(&self) -> Option<&BatchCollectionError> {
        self.parser_error.as_ref()
    }

    #[must_use]
    pub fn view(&self) -> Element<'_, Message> {
        let frames = AnalysisKind::ALL
            .into_iter()
            .map(|kind| frame_controls(kind, &self.drafts[kind.index()], &self.include));
        let error_text = self
            .parser_error
            .as_ref()
            .map_or_else(String::new, ToString::to_string);
        container(
            column(frames)
                .push(row![
                    button("OK").on_press(Message::Accept),
                    button("Cancel").on_press(Message::Cancel),
                ])
                .push(text(error_text))
                .spacing(10),
        )
        .padding(16)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }
}

fn frame_controls<'a>(
    kind: AnalysisKind,
    draft: &'a FrameDraft,
    include: &BatchIncludeFlags,
) -> Element<'a, Message> {
    column![
        text(kind.caption()).size(18),
        text_input("Frame settings", &draft.value)
            .on_input(move |value| Message::FrameValueChanged(kind, value)),
        checkbox(
            format!("Add {} analysis to batch", kind.caption()),
            include.contains(kind)
        )
        .on_toggle(move |included| Message::IncludeChanged(kind, included)),
    ]
    .spacing(4)
    .into()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreflightOutcome {
    Ready,
    Skip,
}

pub trait BatchAnalysisRunner {
    fn preflight(&mut self, kind: AnalysisKind) -> PreflightOutcome;
    fn run(&mut self, kind: AnalysisKind);
}

/// Implements Ghidra function `FUN_01c92e80` at `0x01C92E80`.
///
/// Dispatches enabled analyses in fixed order. A skipped preflight does not stop later work.
pub fn dispatch_enabled_analyses(settings: &BatchSettings, runner: &mut impl BatchAnalysisRunner) {
    for kind in AnalysisKind::ALL {
        if settings.include.contains(kind) && runner.preflight(kind) == PreflightOutcome::Ready {
            runner.run(kind);
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DialogLauncher {
    generation: u64,
    open: bool,
    destroyed_count: u64,
}

impl DialogLauncher {
    pub const fn open_dialog(&mut self) {
        self.generation = self.generation.saturating_add(1);
        self.open = true;
    }

    /// Implements Ghidra function `FUN_01c93120` at `0x01C93120`.
    ///
    /// Destroys the modal dialog before dispatching an accepted batch.
    pub fn finish_modal_dialog(
        &mut self,
        modal_result: u8,
        settings: &BatchSettings,
        runner: &mut impl BatchAnalysisRunner,
    ) {
        self.open = false;
        self.destroyed_count = self.destroyed_count.saturating_add(1);
        if modal_result == 1 {
            dispatch_enabled_analyses(settings, runner);
        }
    }

    #[must_use]
    pub const fn is_open(&self) -> bool {
        self.open
    }

    #[must_use]
    pub const fn generation(&self) -> u64 {
        self.generation
    }

    #[must_use]
    pub const fn destroyed_count(&self) -> u64 {
        self.destroyed_count
    }
}

#[cfg(test)]
mod batch_simulation_tests;

/// The help topic the batch simulation dialog registers for itself.
pub const BATCH_HELP_CONTEXT: u32 = 0x04b1;

/// The four saved options the dialog restores its check boxes from.
///
/// Part of Ghidra function `FUN_01c49730` at `0x01C49730`.
///
/// They sit at four consecutive bytes of the settings block, which is why
/// they are restored together rather than each being looked up by name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[allow(clippy::struct_excessive_bools)]
pub struct BatchOptions {
    /// The first saved option.
    pub first: bool,
    /// The second.
    pub second: bool,
    /// The third.
    pub third: bool,
    /// The fourth.
    pub fourth: bool,
}

impl BatchOptions {
    /// The four options in the recovered order.
    #[must_use]
    pub const fn as_array(self) -> [bool; 4] {
        [self.first, self.second, self.third, self.fourth]
    }

    /// Reads them back from four consecutive saved bytes.
    #[must_use]
    pub const fn from_array(saved: [bool; 4]) -> Self {
        Self {
            first: saved[0],
            second: saved[1],
            third: saved[2],
            fourth: saved[3],
        }
    }
}

/// What building the batch simulation dialog needs from the application.
pub trait BatchSimulationCreateHost {
    /// The circuit the dialog runs against.
    fn current_circuit(&mut self) -> CircuitHandle;

    /// Binds the file list to one circuit.
    fn bind_file_list(&mut self, circuit: CircuitHandle);

    /// Binds the results list to the same circuit.
    fn bind_results_list(&mut self, circuit: CircuitHandle);

    /// Restores the analysis settings from the saved block.
    fn restore_analysis_settings(&mut self);

    /// Clears the progress display.
    fn clear_progress(&mut self);

    /// The four saved option bytes.
    fn saved_options(&mut self) -> [bool; 4];

    /// Applies the four options to their check boxes.
    fn apply_options(&mut self, options: BatchOptions);

    /// Hides the sub-control of the settings panel that this dialog does not
    /// offer.
    fn hide_unavailable_control(&mut self);

    /// Registers the form's help topic.
    fn set_help_context(&mut self, context: u32);
}

/// A circuit the dialog binds its lists to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CircuitHandle(pub usize);

/// Implements Ghidra function `FUN_01c49730` at `0x01C49730`.
///
/// Handles `BatchSimulationDlg.OnCreate`.
///
/// Builds the batch simulation dialog from the current circuit and the saved
/// settings.
///
/// Both lists are bound to the *same* circuit, read twice rather than once —
/// the dialog runs a batch against whatever is open when it is built, and
/// nothing rebinds them afterwards.
///
/// The four check boxes come from four consecutive bytes of the settings
/// block rather than from four named keys, which is why they are restored in
/// one pass; and one control of the settings panel is hidden outright,
/// because the panel is shared with a dialog that offers more than this one
/// does.
///
/// Returns the options it restored.
pub fn create_batch_simulation(host: &mut impl BatchSimulationCreateHost) -> BatchOptions {
    let circuit = host.current_circuit();
    host.bind_file_list(circuit);
    host.restore_analysis_settings();

    let circuit = host.current_circuit();
    host.bind_results_list(circuit);
    host.clear_progress();

    let options = BatchOptions::from_array(host.saved_options());
    host.apply_options(options);

    host.hide_unavailable_control();
    host.set_help_context(BATCH_HELP_CONTEXT);
    options
}
