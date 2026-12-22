use iced::widget::{button, column, container, row, scrollable, text, text_input};
use iced::{Element, Length, Task};
use tiara_core::parameter_editor::{ParameterEditorError, ParameterRow, serialize_schematic_rows};

use crate::macro_parameter_editor_lifecycle::{LifecycleAdapter, initialize_vertical_resize};

pub const TITLE: &str = "Schematic macro parameters";
pub const FORM_RESOURCE: &str = "frmSchMacroParamEditor";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    NameChanged { row: usize, value: String },
    ValueChanged { row: usize, value: String },
    Add,
    Delete,
    Accept,
    Cancel,
}

#[derive(Debug)]
pub struct Window {
    rows: Vec<ParameterRow>,
    serialized_result: String,
    modal_result: Option<u8>,
    last_error: Option<ParameterEditorError>,
}

impl Window {
    #[must_use]
    pub fn new(mut rows: Vec<ParameterRow>, serialized_result: String) -> Self {
        if rows.is_empty() {
            rows.push(ParameterRow::default());
        }
        Self {
            rows,
            serialized_result,
            modal_result: None,
            last_error: None,
        }
    }

    /// Ports Ghidra function `FUN_0141be20` at `0x0141BE20`.
    ///
    /// The form fixes its current width and uses its current height as the
    /// minimum. It therefore remains vertically resizable but cannot shrink.
    pub fn initialize_lifecycle(&self, adapter: &mut impl LifecycleAdapter) {
        initialize_vertical_resize(adapter);
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::NameChanged { row, value } => {
                if let Some(parameter) = self.rows.get_mut(row) {
                    parameter.name = value;
                }
            }
            Message::ValueChanged { row, value } => {
                if let Some(parameter) = self.rows.get_mut(row) {
                    parameter.value = value;
                }
            }
            Message::Add => self.add_empty_row(),
            Message::Delete => self.delete_last_row(),
            Message::Accept => self.accept(),
            Message::Cancel => {}
        }

        Task::none()
    }

    /// Validates names and stages serialized rows for modal acceptance.
    ///
    /// Reimplements Ghidra function `FUN_0141bfc0` at `0x0141BFC0`.
    /// Validation runs before the prior serialized result is cleared. A
    /// reserved, duplicate, or malformed name therefore keeps the old result
    /// and does not accept the window. Success replaces it with complete
    /// comma-separated `name=value` entries and accepts the modal window.
    pub fn accept(&mut self) {
        match serialize_schematic_rows(&self.rows) {
            Ok(serialized) => {
                self.serialized_result = serialized;
                self.modal_result = Some(1);
                self.last_error = None;
            }
            Err(error) => {
                self.modal_result = None;
                self.last_error = Some(error);
            }
        }
    }

    /// Appends one empty name/value row.
    ///
    /// Reimplements Ghidra function `FUN_0141c250` at `0x0141C250`. It does
    /// not validate, select, serialize, accept, or show a message.
    pub fn add_empty_row(&mut self) {
        self.rows.push(ParameterRow::default());
    }

    /// Removes only the final row while retaining one row.
    ///
    /// Reimplements Ghidra function `FUN_0141c2c0` at `0x0141C2C0`. It does
    /// not inspect the selected cell, ask for confirmation, serialize, or show
    /// a message.
    pub fn delete_last_row(&mut self) {
        if self.rows.len() > 1 {
            self.rows.pop();
        }
    }

    #[must_use]
    pub fn rows(&self) -> &[ParameterRow] {
        &self.rows
    }

    #[must_use]
    pub const fn serialized_result(&self) -> &str {
        self.serialized_result.as_str()
    }

    #[must_use]
    pub const fn modal_result(&self) -> Option<u8> {
        self.modal_result
    }

    #[must_use]
    pub const fn last_error(&self) -> Option<&ParameterEditorError> {
        self.last_error.as_ref()
    }

    #[must_use]
    pub fn view(&self) -> Element<'_, Message> {
        let rows = self.rows.iter().enumerate().map(|(row_index, parameter)| {
            row![
                text_input("Name", &parameter.name).on_input(move |value| {
                    Message::NameChanged {
                        row: row_index,
                        value,
                    }
                }),
                text_input("Value", &parameter.value).on_input(move |value| {
                    Message::ValueChanged {
                        row: row_index,
                        value,
                    }
                }),
            ]
            .spacing(8)
            .into()
        });
        let error = self
            .last_error
            .as_ref()
            .map_or_else(String::new, ToString::to_string);
        let content = column![
            text(TITLE).size(18),
            scrollable(column(rows).spacing(8)),
            row![
                button("Add").on_press(Message::Add),
                button("Delete").on_press(Message::Delete),
            ]
            .spacing(8),
            text(error),
            row![
                button("OK").on_press(Message::Accept),
                button("Cancel").on_press(Message::Cancel),
            ]
            .spacing(8),
        ]
        .spacing(10);

        container(content)
            .padding(16)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }
}

#[cfg(test)]
mod schematic_macro_parameter_editor_tests;
