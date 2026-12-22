use iced::widget::{button, column, container, row, scrollable, text};
use iced::{Element, Length, Task};

pub const TITLE: &str = "List Circuits";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseAction {
    Free,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Message {
    CircuitSelected(usize),
    CircuitDoubleClicked,
    OkPressed,
    CancelPressed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Window {
    circuits: Vec<String>,
    selected_index: Option<usize>,
    pending_open_circuit: Option<String>,
    close_requested: bool,
}

impl Default for Window {
    fn default() -> Self {
        Self::initialize_form()
    }
}

impl Window {
    /// Creates the form state with a new owned circuit string list.
    ///
    /// This is the original Rust implementation of Ghidra function
    /// `0x019D7860`, symbol `FUN_019d7860` (`TListCircuits.FormCreate`). A
    /// standard `Vec<String>` replaces the recovered owned Delphi string-list
    /// object. Selection and close state start empty for the new iced window.
    #[must_use]
    pub const fn initialize_form() -> Self {
        Self {
            circuits: Vec::new(),
            selected_index: None,
            pending_open_circuit: None,
            close_requested: false,
        }
    }

    #[must_use]
    pub fn new(circuits: impl IntoIterator<Item = String>) -> Self {
        Self {
            circuits: circuits.into_iter().collect(),
            ..Self::default()
        }
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::CircuitSelected(index) => {
                if index < self.circuits.len() {
                    self.selected_index = Some(index);
                }
            }
            Message::CircuitDoubleClicked => self.list_double_clicked(),
            Message::OkPressed => self.request_ok_close(),
            Message::CancelPressed => self.request_cancel_close(),
        }
        Task::none()
    }

    /// Requests closure of the modeless circuit-list window from Cancel.
    ///
    /// This is the original Rust implementation of Ghidra function
    /// `0x019D7830`, symbol `FUN_019d7830`
    /// (`TListCircuits.bCancelClick`). The request does not read or change the
    /// selected row and does not roll back a circuit action.
    pub const fn request_cancel_close(&mut self) {
        self.close_requested = true;
    }

    /// Requests closure of the modeless circuit-list window from OK.
    ///
    /// This is the original Rust implementation of Ghidra function
    /// `0x019D7840`, symbol `FUN_019d7840` (`TListCircuits.bOKClick`). The
    /// request does not read or commit the selected row.
    pub const fn request_ok_close(&mut self) {
        self.close_requested = true;
    }

    /// Queues the selected circuit path for application-level opening.
    ///
    /// This is the original Rust implementation of Ghidra function
    /// `0x019D7890`, symbol `FUN_019d7890`
    /// (`TListCircuits.ListBoxDblClick`). The window reads the selected row
    /// from its retained source list. The surrounding application owns the
    /// actual circuit-opening service and its fixed options.
    pub fn list_double_clicked(&mut self) {
        self.pending_open_circuit = self.selected_circuit().map(str::to_owned);
    }

    /// Clears the cached modeless window and requests release after closure.
    ///
    /// This is the original Rust implementation of Ghidra function
    /// `0x019D7850`, symbol `FUN_019d7850` (`TListCircuits.FormClose`). Rust's
    /// `Option` replaces the recovered global form pointer. Returning
    /// [`CloseAction::Free`] preserves the recovered VCL close action while the
    /// caller controls the actual iced window lifetime.
    pub fn on_close(cached_window: &mut Option<Self>) -> CloseAction {
        *cached_window = None;
        CloseAction::Free
    }

    #[must_use]
    pub fn circuits(&self) -> &[String] {
        &self.circuits
    }

    #[must_use]
    pub const fn selected_index(&self) -> Option<usize> {
        self.selected_index
    }

    #[must_use]
    pub fn selected_circuit(&self) -> Option<&str> {
        self.selected_index
            .and_then(|index| self.circuits.get(index))
            .map(String::as_str)
    }

    #[must_use]
    pub const fn take_open_circuit_request(&mut self) -> Option<String> {
        self.pending_open_circuit.take()
    }

    #[must_use]
    pub const fn close_requested(&self) -> bool {
        self.close_requested
    }

    #[must_use]
    pub fn view(&self) -> Element<'_, Message> {
        let list = self.circuits.iter().enumerate().fold(
            column![].spacing(4),
            |items, (index, circuit)| {
                let label = if self.selected_index == Some(index) {
                    format!("> {circuit}")
                } else {
                    circuit.clone()
                };
                items.push(
                    button(text(label))
                        .width(Length::Fill)
                        .on_press(Message::CircuitSelected(index)),
                )
            },
        );

        column![
            text(TITLE).size(24),
            container(scrollable(list).height(Length::Fill))
                .width(Length::Fill)
                .height(Length::Fill),
            row![
                button("OK").on_press(Message::OkPressed),
                button("Cancel").on_press(Message::CancelPressed),
                button("Help"),
            ]
            .spacing(12),
        ]
        .spacing(12)
        .into()
    }
}

#[cfg(test)]
mod list_circuits_tests;
