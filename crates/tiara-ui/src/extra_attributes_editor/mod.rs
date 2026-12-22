use iced::widget::{button, column, container, row, scrollable, text, text_input};
use iced::{Element, Length, Task};
use tiara_core::parameter_editor::{
    ParameterEditorError, initialize_extra_attribute_values, replace_extra_attribute_values,
};

pub const TITLE: &str = "Parameters";
pub const FORM_RESOURCE: &str = "ExtraAttrsEditorDlg";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    ValueChanged { row: usize, value: String },
    Accept,
    Cancel,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtraAttributeRow {
    pub name: String,
    pub value: String,
}

#[derive(Debug)]
pub struct Window<'a> {
    caller_entries: &'a mut Vec<String>,
    headers: [String; 2],
    rows: Vec<ExtraAttributeRow>,
    modal_result: Option<u8>,
}

impl<'a> Window<'a> {
    /// Creates the editor with a direct mutable borrow of the caller list.
    ///
    /// Reimplements Ghidra function `FUN_0141d2f0` at `0x0141D2F0`. The
    /// supplied list is not cloned, cleared, copied, or owned by the window.
    /// Cancel therefore leaves it unchanged, while OK mutates this same list.
    ///
    /// # Errors
    ///
    /// Returns a negative-slot error when an existing entry cannot address a
    /// Rust grid row.
    pub fn new(
        caller_entries: &'a mut Vec<String>,
        configured_names: &[String; 4],
    ) -> Result<Self, ParameterEditorError> {
        let mut window = Self {
            caller_entries,
            headers: [String::new(), String::new()],
            rows: Vec::new(),
            modal_result: None,
        };
        window.initialize_grid(configured_names)?;
        Ok(window)
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::ValueChanged { row, value } => {
                if let Some(attribute) = self.rows.get_mut(row) {
                    attribute.value = value;
                }
            }
            Message::Accept => self.accept(),
            Message::Cancel => {}
        }

        Task::none()
    }

    /// Initializes headers, configured names, and caller-owned indexed values.
    ///
    /// Reimplements Ghidra function `FUN_0141d3b0` at `0x0141D3B0`. Four
    /// configured names fill slots zero through three. Empty configured names
    /// receive stable ordinal fallbacks. Existing entries are applied in list
    /// order, so later duplicate slots overwrite earlier cell values. Slot four
    /// is retained without an invented label.
    ///
    /// # Errors
    ///
    /// Returns a negative-slot error for an existing negative numeric key.
    pub fn initialize_grid(
        &mut self,
        configured_names: &[String; 4],
    ) -> Result<(), ParameterEditorError> {
        self.headers = ["Name".to_owned(), "Value".to_owned()];
        let values = initialize_extra_attribute_values(self.caller_entries)?;
        self.rows = values
            .into_iter()
            .enumerate()
            .map(|(slot, value)| ExtraAttributeRow {
                name: configured_names.get(slot).map_or_else(String::new, |name| {
                    if name.is_empty() {
                        format!("Extra attribute {}", slot + 1)
                    } else {
                        name.clone()
                    }
                }),
                value,
            })
            .collect();
        Ok(())
    }

    /// Replaces the borrowed caller list and accepts the modal window.
    ///
    /// Reimplements Ghidra function `FUN_0141d620` at `0x0141D620`. The caller
    /// list is cleared before slots zero through four are read. Nonempty trimmed
    /// values are appended as `slot|value` in ascending order. Unsupported
    /// higher slots are removed. There is no validation, snapshot, or rollback.
    pub fn accept(&mut self) {
        let values = self
            .rows
            .iter()
            .map(|row| row.value.clone())
            .collect::<Vec<_>>();
        replace_extra_attribute_values(self.caller_entries, &values);
        self.modal_result = Some(1);
    }

    #[must_use]
    pub fn caller_entries(&self) -> &[String] {
        self.caller_entries
    }

    #[must_use]
    pub const fn headers(&self) -> &[String; 2] {
        &self.headers
    }

    #[must_use]
    pub fn rows(&self) -> &[ExtraAttributeRow] {
        &self.rows
    }

    #[must_use]
    pub const fn modal_result(&self) -> Option<u8> {
        self.modal_result
    }

    #[must_use]
    pub fn view(&self) -> Element<'_, Message> {
        let header = row![text(&self.headers[0]), text(&self.headers[1])].spacing(8);
        let rows = self.rows.iter().enumerate().map(|(row_index, attribute)| {
            row![
                text(&attribute.name).width(Length::FillPortion(2)),
                text_input("Value", &attribute.value)
                    .on_input(move |value| Message::ValueChanged {
                        row: row_index,
                        value,
                    })
                    .width(Length::FillPortion(3)),
            ]
            .spacing(8)
            .into()
        });
        let content = column![
            text(TITLE).size(18),
            header,
            scrollable(column(rows).spacing(8)),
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
mod extra_attributes_editor_tests;
