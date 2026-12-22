//! Iced state for the recovered DFS axis configuration dialog.

use iced::widget::{button, column, text};
use iced::{Element, Task};
use tiara_core::equation_style::EquationFont;

pub const HELP_CONTEXT: u32 = 0x20a;
pub const AXIS_CONFIGURATION_TOOL_STATE: u8 = 9;

#[derive(Debug, Clone)]
pub enum Message {
    RequestNumberFont,
    NumberFontSelected(Option<EquationFont>),
}

pub trait AxisFontDialogAdapter {
    fn select_font(&mut self, current: &EquationFont) -> Option<EquationFont>;
}

pub trait AxisDialogLifecycleHost {
    fn tool_state(&mut self) -> u8;
    fn set_tool_state(&mut self, state: u8);
}

#[derive(Debug, Clone)]
pub struct Window {
    staged_axis_font: EquationFont,
    staged_number_font: EquationFont,
    number_font_summary: String,
    number_format_index: usize,
    divide_by_factor: f64,
    precision: u8,
    number_font_dialog_requested: bool,
    help_context: u32,
    saved_tool_state: Option<u8>,
}

impl Window {
    #[must_use]
    pub fn new(
        staged_number_font: EquationFont,
        number_format_index: usize,
        divide_by_factor: f64,
        precision: u8,
    ) -> Self {
        let number_font_summary = staged_number_font.summary();
        Self {
            staged_axis_font: EquationFont::default(),
            staged_number_font,
            number_font_summary,
            number_format_index,
            divide_by_factor,
            precision,
            number_font_dialog_requested: false,
            help_context: 0,
            saved_tool_state: None,
        }
    }

    /// Implements Ghidra function `FUN_01ac5120` at `0x01AC5120`.
    /// Also implements Ghidra function `FUN_01ac5c80` at `0x01AC5C80`.
    ///
    /// Initializes either recovered axis form's help context and two owned
    /// staging fonts. It saves the prior shared tool state before selecting the
    /// axis-dialog state.
    pub fn on_create(&mut self, host: &mut impl AxisDialogLifecycleHost) {
        self.help_context = HELP_CONTEXT;
        self.staged_axis_font = EquationFont::default();
        self.staged_number_font = EquationFont::default();
        self.number_font_summary = self.staged_number_font.summary();
        self.saved_tool_state = Some(host.tool_state());
        host.set_tool_state(AXIS_CONFIGURATION_TOOL_STATE);
    }

    /// Implements Ghidra function `FUN_01ac5180` at `0x01AC5180`.
    /// Also implements Ghidra function `FUN_01ac5ce0` at `0x01AC5CE0`.
    ///
    /// Both recovered axis forms restore the shared tool state captured during
    /// creation. Consuming the window then releases both owned staging fonts
    /// through Rust ownership.
    pub fn on_destroy(mut self, host: &mut impl AxisDialogLifecycleHost) {
        if let Some(state) = self.saved_tool_state.take() {
            host.set_tool_state(state);
        }
    }

    /// Implements Ghidra function `FUN_01ac5000` at `0x01AC5000`.
    /// Also implements Ghidra function `FUN_01ac5b60` at `0x01AC5B60`.
    ///
    /// Both recovered DFS and DFP forms seed the font picker from their staged
    /// number font. Cancellation keeps all staged values unchanged. Acceptance
    /// replaces only that font and its name, size, and style summary.
    pub fn choose_number_font(&mut self, dialog: &mut impl AxisFontDialogAdapter) {
        let Some(font) = dialog.select_font(&self.staged_number_font) else {
            return;
        };
        self.apply_number_font(font);
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::RequestNumberFont => self.number_font_dialog_requested = true,
            Message::NumberFontSelected(selection) => {
                self.number_font_dialog_requested = false;
                if let Some(font) = selection {
                    self.apply_number_font(font);
                }
            }
        }
        Task::none()
    }

    pub fn take_number_font_dialog_request(&mut self) -> Option<EquationFont> {
        self.number_font_dialog_requested.then(|| {
            self.number_font_dialog_requested = false;
            self.staged_number_font.clone()
        })
    }

    #[must_use]
    pub fn view(&self) -> Element<'_, Message> {
        column![
            text(&self.number_font_summary),
            button("Font ...").on_press(Message::RequestNumberFont)
        ]
        .into()
    }

    #[must_use]
    pub const fn staged_number_font(&self) -> &EquationFont {
        &self.staged_number_font
    }

    #[must_use]
    pub const fn staged_axis_font(&self) -> &EquationFont {
        &self.staged_axis_font
    }

    #[must_use]
    pub fn number_font_summary(&self) -> &str {
        &self.number_font_summary
    }

    #[must_use]
    pub const fn number_format_index(&self) -> usize {
        self.number_format_index
    }

    #[must_use]
    pub const fn divide_by_factor(&self) -> f64 {
        self.divide_by_factor
    }

    #[must_use]
    pub const fn precision(&self) -> u8 {
        self.precision
    }

    #[must_use]
    pub const fn help_context(&self) -> u32 {
        self.help_context
    }

    fn apply_number_font(&mut self, font: EquationFont) {
        self.number_font_summary = font.summary();
        self.staged_number_font = font;
    }
}

#[cfg(test)]
mod dfs_axis_configuration_tests;
