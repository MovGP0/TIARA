use std::io::Cursor;
use std::path::{Path, PathBuf};

use iced::widget::{button, column, container, radio, row, text, text_input};
use iced::{Element, Length, Task};
use rfd::AsyncFileDialog;
use tiara_core::ic_wizard::{
    ParseSummary, PinLayout, PowerGroup, parse_vendor_pin_list, shorten_middle,
};

pub const TITLE: &str = "IC Wizard";
pub const FORM_RESOURCE: &str = "frmICWizard";
pub const LIBRARY_EVALUATION: &str = "iced supplies the IC Wizard message, state, widgets, and asynchronous file selection. Rust PathBuf builds the configuration path, and the existing tiara-core PinLayout owns the four pin collections, so no INI or collection crate is needed at creation time.";
pub const COLOR_DIALOG_CUSTOM_COLORS_SECTION: &str = "Color Dialog Custom Colors";
const DEFAULT_PATH_DISPLAY_CHARACTERS: usize = 32;

pub type PowerGroupSelector = fn(&str) -> PowerGroup;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomColorEntry {
    pub name: String,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PinLabelColorChoice {
    pub color: u32,
    pub custom_colors: Vec<CustomColorEntry>,
}

pub trait PinLabelColorPort {
    /// Loads persisted custom color entries for a dialog section.
    ///
    /// # Errors
    ///
    /// Returns an error when the configuration store cannot be read.
    fn load_custom_colors(&mut self, section: &str) -> Result<Vec<CustomColorEntry>, String>;

    /// Opens the color dialog with its current color and custom entries.
    ///
    /// # Errors
    ///
    /// Returns an error when the native color dialog cannot complete.
    fn choose_color(
        &mut self,
        current: u32,
        custom_colors: &[CustomColorEntry],
    ) -> Result<Option<PinLabelColorChoice>, String>;

    /// Writes one accepted custom color entry to the configuration store.
    ///
    /// # Errors
    ///
    /// Returns an error when the entry cannot be persisted.
    fn write_custom_color(&mut self, section: &str, entry: &CustomColorEntry)
    -> Result<(), String>;
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PinLayoutMode {
    #[default]
    Generic,
    Vendor,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ModalResult {
    #[default]
    None,
    Ok,
    Cancel,
}

#[derive(Debug, Default)]
struct ValidationState {
    failed: bool,
    first_error: Option<String>,
}

#[derive(Debug, Clone)]
pub enum Message {
    Created(PathBuf),
    Destroyed,
    SelectMode(PinLayoutMode),
    PinCountChanged(String),
    PinNumberError(String),
    DecreasePinCount,
    IncreasePinCount,
    ChoosePinList,
    PinListChosen(Option<PathBuf>),
    PinListRead {
        path: PathBuf,
        contents: Result<String, String>,
    },
    Ok,
    Cancel,
}

#[derive(Debug)]
pub struct State {
    configuration_path: Option<PathBuf>,
    mode: PinLayoutMode,
    pin_label_color: u32,
    pin_count: u32,
    pin_count_text: String,
    up_down_position: u32,
    layout: PinLayout,
    validation: ValidationState,
    validation_message: String,
    modal_result: ModalResult,
    full_pin_list_path: Option<PathBuf>,
    load_button_text: String,
    maximum_path_characters: usize,
    load_error: Option<String>,
    power_group_selector: PowerGroupSelector,
}

impl State {
    #[must_use]
    pub fn new(
        validation_message: impl Into<String>,
        power_group_selector: PowerGroupSelector,
    ) -> Self {
        let mut state = Self {
            configuration_path: None,
            mode: PinLayoutMode::Generic,
            pin_label_color: 0,
            pin_count: 8,
            pin_count_text: String::new(),
            up_down_position: 8,
            layout: PinLayout::default(),
            validation: ValidationState::default(),
            validation_message: validation_message.into(),
            modal_result: ModalResult::None,
            full_pin_list_path: None,
            load_button_text: "Load pin list...".to_owned(),
            maximum_path_characters: DEFAULT_PATH_DISPLAY_CHARACTERS,
            load_error: None,
            power_group_selector,
        };
        state.select_generic_mode();
        state
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::ChoosePinList => self.choose_pin_list(),
            Message::PinListChosen(Some(path)) => Task::perform(
                async move {
                    let contents =
                        std::fs::read_to_string(&path).map_err(|error| error.to_string());
                    (path, contents)
                },
                |result| {
                    let (path, contents) = result;
                    Message::PinListRead { path, contents }
                },
            ),
            Message::PinListChosen(None) => Task::none(),
            Message::PinListRead { path, contents } => {
                self.finish_pin_list_read(&path, contents);
                Task::none()
            }
            immediate => {
                self.update_immediate(immediate);
                Task::none()
            }
        }
    }

    fn update_immediate(&mut self, message: Message) {
        match message {
            Message::Created(application_directory) => self.on_create(&application_directory),
            Message::Destroyed => self.on_destroy(),
            Message::SelectMode(PinLayoutMode::Generic) => self.select_generic_mode(),
            Message::SelectMode(PinLayoutMode::Vendor) => self.select_vendor_mode(),
            Message::PinCountChanged(value) => {
                if let Ok(count) = value.parse() {
                    self.pin_count = count;
                    self.up_down_position = count;
                    self.pin_count_text = value;
                }
            }
            Message::PinNumberError(message) => self.on_pin_number_error(message),
            Message::DecreasePinCount => {
                self.up_down_position = self.up_down_position.saturating_sub(1);
                self.synchronize_pin_count();
            }
            Message::IncreasePinCount => {
                self.up_down_position = self.up_down_position.saturating_add(1);
                self.synchronize_pin_count();
            }
            Message::Ok => self.click_ok(),
            Message::Cancel => self.modal_result = ModalResult::Cancel,
            Message::ChoosePinList | Message::PinListChosen(_) | Message::PinListRead { .. } => {}
        }
    }

    fn finish_pin_list_read(&mut self, path: &Path, contents: Result<String, String>) {
        match contents {
            Ok(contents) => {
                if let Err(error) = self.load_vendor_text(path, &contents) {
                    self.load_error = Some(error.to_string());
                }
            }
            Err(error) => self.load_error = Some(error),
        }
    }

    /// Initializes the IC Wizard configuration and pin collections.
    ///
    /// This is the original Rust implementation of Ghidra function
    /// `0x01784C80`, symbol `FUN_01784c80` (`TfrmICWizard.FormCreate`). It
    /// builds the application-local `tina.ini` path, creates four empty pin
    /// groups, and enters generic pin-layout mode. A later host adapter can
    /// open the configuration file when a recovered setting needs it.
    pub fn on_create(&mut self, application_directory: &Path) {
        self.configuration_path = Some(application_directory.join("tina.ini"));
        self.layout = PinLayout::default();
        self.select_generic_mode();
    }

    /// Releases the IC Wizard configuration and pin collections.
    ///
    /// This is the original Rust implementation of Ghidra function
    /// `0x01784D90`, symbol `FUN_01784d90` (`TfrmICWizard.FormDestroy`). It
    /// releases the four pin groups and the configuration object. Rust owns
    /// these values directly, so replacing them drops their allocations.
    pub fn on_destroy(&mut self) {
        self.layout = PinLayout::default();
        self.configuration_path = None;
    }

    /// Reimplements Ghidra function `FUN_01784e00` at `0x01784E00`.
    pub fn select_generic_mode(&mut self) {
        self.mode = PinLayoutMode::Generic;
        self.synchronize_pin_count();
    }

    /// Reimplements Ghidra function `FUN_01784ea0` at `0x01784EA0`.
    pub const fn select_vendor_mode(&mut self) {
        self.mode = PinLayoutMode::Vendor;
    }

    /// Forwards a numeric pin-count editor error to wizard validation.
    ///
    /// This is the original Rust implementation of Ghidra function
    /// `0x01784E80`, symbol `FUN_01784e80`
    /// (`TfrmICWizard.iePinNumberError`). The editor-provided message enters
    /// the existing first-error latch without modification.
    pub fn on_pin_number_error(&mut self, message: String) {
        self.report_validation_error(message);
    }

    /// Selects the pin-label color and persists accepted custom colors.
    ///
    /// This is the original Rust implementation of Ghidra function
    /// `0x01785020`, symbol `FUN_01785020`
    /// (`TfrmICWizard.shpColorMouseDown`). It loads the saved custom-color
    /// entries before opening the dialog with the current shape color. Cancel
    /// leaves state and configuration unchanged. Acceptance applies the new
    /// color and writes every returned custom-color entry to the same section.
    ///
    /// # Errors
    ///
    /// Returns a configuration or color-dialog adapter error. If an entry
    /// write fails, the accepted color and earlier writes remain applied.
    pub fn select_pin_label_color(
        &mut self,
        port: &mut impl PinLabelColorPort,
    ) -> Result<bool, String> {
        let custom_colors = port.load_custom_colors(COLOR_DIALOG_CUSTOM_COLORS_SECTION)?;
        let Some(choice) = port.choose_color(self.pin_label_color, &custom_colors)? else {
            return Ok(false);
        };

        self.pin_label_color = choice.color;
        for entry in &choice.custom_colors {
            port.write_custom_color(COLOR_DIALOG_CUSTOM_COLORS_SECTION, entry)?;
        }
        Ok(true)
    }

    /// Reimplements Ghidra function `FUN_01784f10` at `0x01784F10`.
    pub fn click_ok(&mut self) {
        self.modal_result = ModalResult::Ok;
        self.validate_ok_attempt();
    }

    /// Reimplements Ghidra function `FUN_01784f20` at `0x01784F20`.
    pub fn choose_pin_list(&self) -> Task<Message> {
        if matches!(self.mode, PinLayoutMode::Vendor) {
            Task::perform(select_pin_list(), Message::PinListChosen)
        } else {
            Task::none()
        }
    }

    /// Reimplements Ghidra function `FUN_017851f0` at `0x017851F0`.
    pub fn report_validation_error(&mut self, message: String) {
        if self.validation.failed {
            return;
        }
        self.validation.first_error = Some(message);
        self.validation.failed = true;
    }

    /// Reimplements Ghidra function `FUN_01785270` at `0x01785270`.
    pub fn validate_ok_attempt(&mut self) {
        self.validation = ValidationState::default();
        if matches!(self.mode, PinLayoutMode::Generic) && !self.pin_count.is_multiple_of(2) {
            self.report_validation_error(self.validation_message.clone());
        }
    }

    /// Reimplements Ghidra function `FUN_01784de0` at `0x01784DE0`.
    #[must_use]
    pub const fn query_close(&self) -> bool {
        !matches!(self.modal_result, ModalResult::Ok) || !self.validation.failed
    }

    /// Loads already-selected vendor data without clearing the four pin lists.
    ///
    /// # Errors
    ///
    /// Returns a line-read error from the standard-library parser.
    pub fn load_vendor_text(
        &mut self,
        path: &Path,
        contents: &str,
    ) -> std::io::Result<ParseSummary> {
        let summary = parse_vendor_pin_list(
            Cursor::new(contents),
            &mut self.layout,
            self.power_group_selector,
        )?;
        self.full_pin_list_path = Some(path.to_path_buf());
        self.load_button_text =
            shorten_middle(&path.display().to_string(), self.maximum_path_characters);
        self.load_error = None;
        Ok(summary)
    }

    #[must_use]
    pub fn view(&self) -> Element<'_, Message> {
        let pin_count_input = text_input("Number of pins", &self.pin_count_text);
        let pin_count_input = if matches!(self.mode, PinLayoutMode::Generic) {
            pin_count_input.on_input(Message::PinCountChanged)
        } else {
            pin_count_input
        };
        let load_button = button(text(&self.load_button_text));
        let load_button = if matches!(self.mode, PinLayoutMode::Vendor) {
            load_button.on_press(Message::ChoosePinList)
        } else {
            load_button
        };
        let validation = self.validation.first_error.as_ref().map_or_else(
            || text(""),
            |error| text(error).style(iced::widget::text::danger),
        );
        let load_error = self.load_error.as_ref().map_or_else(
            || text(""),
            |error| text(error).style(iced::widget::text::danger),
        );
        container(
            column![
                text(TITLE).size(24),
                row![
                    radio(
                        "Generic",
                        PinLayoutMode::Generic,
                        Some(self.mode),
                        Message::SelectMode,
                    ),
                    radio(
                        "Vendor specified pin list",
                        PinLayoutMode::Vendor,
                        Some(self.mode),
                        Message::SelectMode,
                    ),
                ]
                .spacing(12),
                row![
                    pin_count_input,
                    button("-").on_press_maybe(
                        matches!(self.mode, PinLayoutMode::Generic)
                            .then_some(Message::DecreasePinCount),
                    ),
                    button("+").on_press_maybe(
                        matches!(self.mode, PinLayoutMode::Generic)
                            .then_some(Message::IncreasePinCount),
                    ),
                ]
                .spacing(4),
                load_button,
                validation,
                load_error,
                row![
                    button("OK").on_press(Message::Ok),
                    button("Cancel").on_press(Message::Cancel),
                ]
                .spacing(8),
            ]
            .spacing(10),
        )
        .padding(16)
        .width(Length::Fill)
        .into()
    }

    fn synchronize_pin_count(&mut self) {
        self.pin_count = self.up_down_position;
        self.pin_count_text = self.up_down_position.to_string();
    }

    #[must_use]
    pub const fn mode(&self) -> PinLayoutMode {
        self.mode
    }

    #[must_use]
    pub const fn pin_count(&self) -> u32 {
        self.pin_count
    }

    #[must_use]
    pub const fn pin_label_color(&self) -> u32 {
        self.pin_label_color
    }

    #[must_use]
    pub const fn layout(&self) -> &PinLayout {
        &self.layout
    }

    #[must_use]
    pub const fn modal_result(&self) -> ModalResult {
        self.modal_result
    }

    #[must_use]
    pub fn validation_error(&self) -> Option<&str> {
        self.validation.first_error.as_deref()
    }

    #[must_use]
    pub fn full_pin_list_path(&self) -> Option<&Path> {
        self.full_pin_list_path.as_deref()
    }

    #[must_use]
    pub fn configuration_path(&self) -> Option<&Path> {
        self.configuration_path.as_deref()
    }

    #[must_use]
    pub fn load_button_text(&self) -> &str {
        &self.load_button_text
    }
}

async fn select_pin_list() -> Option<PathBuf> {
    AsyncFileDialog::new()
        .add_filter("Pin list", &["csv", "txt"])
        .pick_file()
        .await
        .map(|handle| handle.path().to_path_buf())
}

#[cfg(test)]
mod ic_wizard_tests;
