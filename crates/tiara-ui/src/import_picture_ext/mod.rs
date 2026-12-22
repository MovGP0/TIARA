//! Iced state for the external picture and netlist selector.

use iced::Element;
use iced::widget::{column, text_input};
use std::path::PathBuf;
use tiara_core::import_from_picture::{ExternalImportSelection, SettingStore};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TextSelection {
    pub start: usize,
    pub length: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    NetlistChanged(String),
    PictureChanged(String),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Window {
    selection: ExternalImportSelection,
    netlist_text: String,
    picture_text: String,
    netlist_selection: TextSelection,
    picture_selection: TextSelection,
}

impl Window {
    /// Restores saved picture and netlist paths and selects both edits.
    ///
    /// Implements Ghidra function `FUN_01a2d150` at `0x01A2D150`
    /// (`TImportPictureExt.FormCreate`). Existing `PicFileName` and
    /// `CIRFileName` values from `ImportPicExt` are copied to both the hidden
    /// full-path state and visible edits without file checks. Each edit then
    /// selects its complete UTF-16 text, including an empty value.
    pub fn on_create(&mut self, settings: &impl SettingStore) {
        self.restore_picture(settings.read_string("ImportPicExt", "PicFileName"));
        self.restore_netlist(settings.read_string("ImportPicExt", "CIRFileName"));
        self.picture_selection = select_all(&self.picture_text);
        self.netlist_selection = select_all(&self.netlist_text);
    }

    fn restore_picture(&mut self, value: Option<String>) {
        if let Some(value) = value {
            self.selection.picture_path = Some(PathBuf::from(&value));
            self.selection.picture_display_name.clone_from(&value);
            self.picture_text = value;
        }
    }

    fn restore_netlist(&mut self, value: Option<String>) {
        if let Some(value) = value {
            self.selection.netlist_path = Some(PathBuf::from(&value));
            self.selection.netlist_display_name.clone_from(&value);
            self.netlist_text = value;
        }
    }

    pub fn update(&mut self, message: Message) {
        match message {
            Message::NetlistChanged(value) => self.netlist_text = value,
            Message::PictureChanged(value) => self.picture_text = value,
        }
    }

    #[must_use]
    pub fn netlist_text(&self) -> &str {
        &self.netlist_text
    }

    #[must_use]
    pub fn picture_text(&self) -> &str {
        &self.picture_text
    }

    #[must_use]
    pub const fn netlist_selection(&self) -> TextSelection {
        self.netlist_selection
    }

    #[must_use]
    pub const fn picture_selection(&self) -> TextSelection {
        self.picture_selection
    }

    #[must_use]
    pub const fn selection(&self) -> &ExternalImportSelection {
        &self.selection
    }

    #[must_use]
    pub fn view(&self) -> Element<'_, Message> {
        column![
            text_input("Picture", &self.picture_text).on_input(Message::PictureChanged),
            text_input("Netlist", &self.netlist_text).on_input(Message::NetlistChanged),
        ]
        .spacing(8)
        .into()
    }
}

fn select_all(value: &str) -> TextSelection {
    TextSelection {
        start: 0,
        length: value.encode_utf16().count(),
    }
}

#[cfg(test)]
mod import_picture_ext_tests;
