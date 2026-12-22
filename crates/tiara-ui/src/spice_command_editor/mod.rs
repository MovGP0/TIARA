//! SPICE command grid and schematic text editor.
//!
//! `iced` supplies the state and widgets. [`ParserAdapter`] isolates the
//! temporary syntax parser so a simulator parser can replace it later.

use iced::widget::{button, column, container, pick_list, row, scrollable, text, text_input};
use iced::{Alignment, Element, Length};
use tiara_core::spice_commands::{self, SYNTAX_HINTS};
pub use tiara_core::spice_commands::{CommandRow, ParserAdapter};

#[cfg(test)]
mod spice_command_editor_tests;

pub const TITLE: &str = "Spice command editor";
pub const SCREENSHOT: &str = "screenshots/Spice_Command_Editor.png";
pub const ORIGINAL_FUNCTION: Option<&str> = Some("01472b90");
pub const FORM_RESOURCE: &str = "SpiceCommandEditor";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Bounds {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HintPopup {
    pub text: String,
    pub anchor: Bounds,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialogResult {
    Execute,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Lifecycle {
    Active,
    Destroyed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SchematicTextObject {
    pub subtype: u8,
    pub lines: Vec<String>,
    pub font_name: String,
    pub position: Point,
    pub bounds: Bounds,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SchematicState {
    pub text_objects: Vec<SchematicTextObject>,
    pub changed: bool,
    pub refreshed_bounds: Vec<Bounds>,
    pub insertion_position: Point,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaceOutcome {
    NoCommands,
    Inserted(usize),
    Updated(usize),
}

#[derive(Debug, Clone)]
pub enum Message {
    CommandChanged(usize, String),
    ValueChanged(usize, String),
    CommandSelected(String),
    RowRemembered(usize),
    CellSelected {
        column: usize,
        row: usize,
        bounds: Bounds,
    },
    GridKeyPressed {
        column: usize,
        row: usize,
        bounds: Bounds,
    },
    TopLeftChanged,
    HintElapsed,
    Destroyed,
    Add,
    Delete,
    SyntaxCheck,
    Execute,
    Accept,
    Place,
    CloseRequested,
}

#[derive(Debug)]
pub struct Window {
    rows: Vec<CommandRow>,
    selected_command: Option<String>,
    remembered_row: usize,
    selector_bounds: Option<Bounds>,
    selector_choices: Vec<String>,
    parser: ParserAdapter,
    destination: Vec<String>,
    existing_object_index: Option<usize>,
    schematic: SchematicState,
    font_name: String,
    validation_failed: bool,
    hint_popup: Option<HintPopup>,
    syntax_hints: Vec<(&'static str, &'static str)>,
    lifecycle: Lifecycle,
    last_close_allowed: Option<bool>,
    status: Option<String>,
}

impl Default for Window {
    fn default() -> Self {
        Self::from_destination(Vec::new())
    }
}

impl Window {
    /// Ports Ghidra function `FUN_01472b90` at `0x01472B90`.
    ///
    /// Builds the two-column command grid from the supplied name-value list,
    /// hides the overlaid selector, and creates the owned syntax-help state.
    /// Rust ownership replaces the recovered Delphi object allocation calls.
    #[must_use]
    pub fn from_destination(destination: Vec<String>) -> Self {
        let rows = spice_commands::rows_from_commands(&destination);
        Self {
            rows,
            selected_command: None,
            remembered_row: 0,
            selector_bounds: None,
            selector_choices: Vec::new(),
            parser: ParserAdapter::default(),
            destination,
            existing_object_index: None,
            schematic: SchematicState::default(),
            font_name: "Default".to_owned(),
            validation_failed: false,
            hint_popup: None,
            syntax_hints: SYNTAX_HINTS.to_vec(),
            lifecycle: Lifecycle::Active,
            last_close_allowed: None,
            status: None,
        }
    }

    #[must_use]
    pub fn with_parser(parser: ParserAdapter) -> Self {
        Self {
            parser,
            ..Self::default()
        }
    }

    pub fn update(&mut self, message: Message) {
        match message {
            Message::CommandChanged(..)
            | Message::ValueChanged(..)
            | Message::CommandSelected(..) => self.update_editor(message),
            Message::RowRemembered(..)
            | Message::CellSelected { .. }
            | Message::GridKeyPressed { .. }
            | Message::TopLeftChanged
            | Message::HintElapsed => self.update_selection(&message),
            Message::Destroyed | Message::CloseRequested => self.update_lifecycle(&message),
            Message::Add
            | Message::Delete
            | Message::SyntaxCheck
            | Message::Execute
            | Message::Accept
            | Message::Place => self.update_command(&message),
        }
    }

    fn update_editor(&mut self, message: Message) {
        match message {
            Message::CommandChanged(index, value) => {
                if let Some(row) = self.rows.get_mut(index) {
                    row.command = value;
                }
            }
            Message::ValueChanged(index, value) => {
                if let Some(row) = self.rows.get_mut(index) {
                    row.value = value;
                }
            }
            Message::CommandSelected(command) => {
                self.command_selection_changed(command);
            }
            _ => {}
        }
    }

    fn update_selection(&mut self, message: &Message) {
        match message {
            Message::RowRemembered(index) => {
                self.select_cell(0, *index, Bounds::default());
            }
            Message::CellSelected {
                column,
                row,
                bounds,
            } => {
                self.select_cell(*column, *row, *bounds);
            }
            Message::GridKeyPressed {
                column,
                row,
                bounds,
            } => {
                self.show_syntax_hint(*column, *row, *bounds);
            }
            Message::TopLeftChanged => self.top_left_changed(),
            Message::HintElapsed => self.hint_timer_elapsed(),
            _ => {}
        }
    }

    fn update_lifecycle(&mut self, message: &Message) {
        match message {
            Message::Destroyed => self.destroy(),
            Message::CloseRequested => {
                self.last_close_allowed = Some(self.close_query_for(DialogResult::Execute));
            }
            _ => {}
        }
    }

    fn update_command(&mut self, message: &Message) {
        match message {
            Message::Add => self.add_row(),
            Message::Delete => {
                self.remove_final_row();
            }
            Message::SyntaxCheck => {
                self.syntax_check();
            }
            Message::Execute => {
                self.execute();
            }
            Message::Accept => self.accept(),
            Message::Place => {
                self.place_or_update_schematic();
            }
            _ => {}
        }
    }

    /// Ports Ghidra function `FUN_01472aa0` at `0x01472AA0`.
    ///
    /// Commits a valid selector choice to the remembered command row. A
    /// change without an active data row has no grid effect.
    pub fn command_selection_changed(&mut self, command: String) -> bool {
        self.selected_command = Some(command);
        if self.selector_bounds.is_none() {
            return false;
        }
        let Some(row) = self.rows.get_mut(self.remembered_row) else {
            return false;
        };
        if let Some(command) = &self.selected_command {
            command.clone_into(&mut row.command);
        }
        true
    }

    /// Ports Ghidra function `FUN_014733e0` at `0x014733E0`.
    ///
    /// Commits the previous selector value, closes syntax help, and overlays
    /// the selector only on a valid command-column data cell. The selector
    /// contains unused analysis commands plus the cell's current command.
    pub fn select_cell(&mut self, column: usize, row: usize, bounds: Bounds) {
        self.commit_selector_selection();
        self.close_hint();
        self.remembered_row = row;
        if column != 0 || row >= self.rows.len() {
            self.hide_selector();
            self.selected_command = None;
            return;
        }

        self.selector_choices = self.available_commands(row);
        self.selected_command = self
            .selector_choices
            .iter()
            .find(|command| command.eq_ignore_ascii_case(&self.rows[row].command))
            .cloned();
        self.selector_bounds = Some(inset_grid_cell(bounds));
    }

    /// Ports Ghidra function `FUN_01473200` at `0x01473200`.
    ///
    /// Shows the matching syntax template while the value column is active.
    /// Unsupported commands and other columns leave the hint closed.
    pub fn show_syntax_hint(&mut self, column: usize, row: usize, bounds: Bounds) -> bool {
        self.close_hint();
        if column != 1 {
            return false;
        }
        let Some(command) = self.rows.get(row).map(|item| item.command.as_str()) else {
            return false;
        };
        let Some((_, syntax)) = self
            .syntax_hints
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(command))
        else {
            return false;
        };
        self.hint_popup = Some(HintPopup {
            text: (*syntax).to_owned(),
            anchor: bounds,
        });
        true
    }

    /// Ports Ghidra function `FUN_01473690` at `0x01473690`.
    ///
    /// Hides the overlaid selector when the grid scroll origin changes.
    pub const fn top_left_changed(&mut self) {
        self.hide_selector();
    }

    /// Ports Ghidra function `FUN_014731d0` at `0x014731D0`.
    ///
    /// Closes the transient syntax popup and disables its one-shot timer.
    pub fn hint_timer_elapsed(&mut self) {
        self.close_hint();
    }

    /// Ports Ghidra function `FUN_01473190` at `0x01473190`.
    ///
    /// Releases the popup and owned command-help lists. Rust drops their
    /// allocations; the flag makes repeated lifecycle messages harmless.
    pub fn destroy(&mut self) {
        if self.lifecycle == Lifecycle::Destroyed {
            return;
        }
        self.close_hint();
        self.selector_choices.clear();
        self.syntax_hints.clear();
        self.lifecycle = Lifecycle::Destroyed;
    }

    /// Ports Ghidra function `FUN_01472480` at `0x01472480`.
    ///
    /// Preserves a pending command choice in the remembered row, appends one
    /// blank row in all cases, and disables the selector.
    pub fn add_row(&mut self) {
        self.commit_selector_selection();
        self.rows.push(CommandRow::default());
        self.hide_selector();
    }

    /// Ports Ghidra function `FUN_01472580` at `0x01472580`.
    ///
    /// Removes the final row only. The last available data row is cleared but
    /// retained to preserve the recovered two-row grid minimum with its header.
    pub fn remove_final_row(&mut self) -> bool {
        if self.rows.len() > 1 {
            self.rows.pop();
        } else if let Some(row) = self.rows.last_mut() {
            *row = CommandRow::default();
        } else {
            return false;
        }
        self.hide_selector();
        true
    }

    /// Ports Ghidra function `FUN_014725f0` at `0x014725F0`.
    ///
    /// Validates complete rows, stores the inverse result in the close guard,
    /// and runs the accept path only after successful validation.
    pub fn execute(&mut self) -> bool {
        match self.validate_commands() {
            Ok(()) => {
                self.validation_failed = false;
                self.accept();
                true
            }
            Err(error) => {
                self.validation_failed = true;
                self.status = Some(error);
                false
            }
        }
    }

    /// Ports Ghidra function `FUN_01472630` at `0x01472630`.
    ///
    /// Rebuilds the destination list from complete rows in list mode. Existing
    /// object mode delegates to the schematic update path without validation.
    pub fn accept(&mut self) {
        if self.existing_object_index.is_some() {
            self.place_or_update_schematic();
        } else {
            self.destination = self.complete_commands();
        }
    }

    /// Ports Ghidra function `FUN_014727e0` at `0x014727E0`.
    ///
    /// Inserts subtype-4 schematic text for complete rows, or updates the
    /// indexed existing object and records its refreshed bounds. The command
    /// list is rebuilt first, including when no text is inserted or updated.
    pub fn place_or_update_schematic(&mut self) -> PlaceOutcome {
        let commands = self.complete_commands();
        self.destination.clone_from(&commands);
        if commands.is_empty() {
            return PlaceOutcome::NoCommands;
        }
        if let Some(index) = self.existing_object_index {
            let Some(object) = self.schematic.text_objects.get_mut(index) else {
                return PlaceOutcome::NoCommands;
            };
            object.lines = commands;
            self.schematic.changed = true;
            self.schematic.refreshed_bounds.push(object.bounds);
            PlaceOutcome::Updated(index)
        } else {
            let index = self.schematic.text_objects.len();
            self.schematic.text_objects.push(SchematicTextObject {
                subtype: 4,
                lines: commands,
                font_name: self.font_name.clone(),
                position: self.schematic.insertion_position,
                bounds: Bounds::default(),
            });
            PlaceOutcome::Inserted(index)
        }
    }

    /// Ports Ghidra function `FUN_01472a90` at `0x01472A90`.
    ///
    /// Runs shared validation and reports its status without applying commands
    /// to the destination list or schematic.
    pub fn syntax_check(&mut self) -> bool {
        match self.validate_commands() {
            Ok(()) => {
                self.status = Some("SPICE command syntax is valid".to_owned());
                true
            }
            Err(error) => {
                self.status = Some(error);
                false
            }
        }
    }

    /// Ports Ghidra function `FUN_014736b0` at `0x014736B0`.
    ///
    /// Builds only complete command rows and submits a nonempty temporary list
    /// to the configured parser adapter. An empty list skips parsing.
    ///
    /// # Errors
    ///
    /// Returns the parser diagnostic for invalid command text.
    pub fn validate_commands(&self) -> Result<(), String> {
        self.parser.validate_rows(&self.rows)
    }

    #[must_use]
    pub fn complete_commands(&self) -> Vec<String> {
        spice_commands::complete_commands(&self.rows)
    }

    #[must_use]
    pub fn close_query(&self) -> bool {
        self.close_query_for(DialogResult::Execute)
    }

    /// Ports Ghidra function `FUN_01472b70` at `0x01472B70`.
    ///
    /// Blocks only the Execute modal result after validation failed. Other
    /// close paths, including Cancel, are not subject to the execution guard.
    #[must_use]
    pub fn close_query_for(&self, result: DialogResult) -> bool {
        result != DialogResult::Execute || !self.validation_failed
    }

    #[must_use]
    pub fn view(&self) -> Element<'_, Message> {
        let selector: Element<'_, Message> = if self.selector_bounds.is_some() {
            pick_list(
                self.selector_choices.as_slice(),
                self.selected_command.as_ref(),
                Message::CommandSelected,
            )
            .into()
        } else {
            text("Select a command cell").into()
        };
        let mut grid = column![row![
            text("Command").width(Length::FillPortion(2)),
            text("Value").width(Length::FillPortion(3)),
        ]]
        .spacing(6);
        for (index, command_row) in self.rows.iter().enumerate() {
            grid = grid.push(
                row![
                    text_input("Command", &command_row.command)
                        .on_input(move |value| Message::CommandChanged(index, value))
                        .width(Length::FillPortion(2)),
                    text_input("Value", &command_row.value)
                        .on_input(move |value| Message::ValueChanged(index, value))
                        .width(Length::FillPortion(3)),
                    button("Select").on_press(Message::RowRemembered(index)),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            );
        }

        let mut body = column![
            row![selector, button("Add").on_press(Message::Add)]
                .spacing(8)
                .align_y(Alignment::Center),
            scrollable(grid).height(Length::Fill),
            row![
                button("Delete").on_press(Message::Delete),
                button("Syntax check").on_press(Message::SyntaxCheck),
                button("Execute").on_press(Message::Execute),
                button("Add to schematic").on_press(Message::Place),
                button("OK").on_press(Message::Accept),
            ]
            .spacing(8),
        ]
        .padding(16)
        .spacing(12);
        if self.selector_bounds.is_none() {
            body = body.push(text("Select a command row to enable the selector"));
        }
        if let Some(status) = &self.status {
            body = body.push(text(status));
        }
        container(body)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }
}

impl Window {
    fn available_commands(&self, selected_row: usize) -> Vec<String> {
        spice_commands::available_analysis_commands(&self.rows, selected_row)
    }

    fn commit_selector_selection(&mut self) {
        let Some(command) = &self.selected_command else {
            return;
        };
        let Some(row) = self.rows.get_mut(self.remembered_row) else {
            return;
        };
        command.clone_into(&mut row.command);
    }

    const fn hide_selector(&mut self) {
        self.selector_bounds = None;
    }

    fn close_hint(&mut self) {
        self.hint_popup = None;
    }
}

const fn inset_grid_cell(bounds: Bounds) -> Bounds {
    Bounds {
        left: bounds.left + 1,
        top: bounds.top + 1,
        right: bounds.right - 1,
        bottom: bounds.bottom - 1,
    }
}
