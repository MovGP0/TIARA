use std::cell::RefCell;
use std::rc::Rc;

use iced::widget::{button, column, container, row, scrollable, text, text_input};
use iced::{Element, Length};
pub use tiara_core::step_list::MAXIMUM_VALUES;
use tiara_core::step_list::StepList;

pub const TITLE: &str = "Parameter step list";
pub const TEMPERATURE_TITLE: &str = "Temperature step list";
pub type SharedValues = Rc<RefCell<Vec<f64>>>;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum EditorMode {
    #[default]
    Parameter,
    Temperature,
}

#[derive(Debug, Clone)]
pub enum Message {
    ValueChanged(usize, String),
    AddNew,
    RemoveLast,
    Clear,
    Accept,
}

#[derive(Debug)]
pub struct Window {
    backing_values: SharedValues,
    grid: StepList,
    output_count: usize,
    mode: EditorMode,
    title: &'static str,
}

impl Window {
    /// Reimplements Ghidra function `FUN_014375b0` at `0x014375B0`.
    ///
    /// A nonempty caller list initializes the working grid. An empty list uses
    /// the supplied start, midpoint, and end values.
    #[must_use]
    pub fn new(backing_values: SharedValues, start: f64, end: f64) -> Self {
        let supplied = backing_values.borrow().clone();
        let grid = StepList::new(&supplied, start, end);
        Self {
            backing_values,
            output_count: grid.values().len(),
            grid,
            mode: EditorMode::Parameter,
            title: TITLE,
        }
    }

    pub const fn set_mode(&mut self, mode: EditorMode) {
        self.mode = mode;
    }

    /// Selects the form caption for parameter or temperature list mode.
    ///
    /// Ports Ghidra function `FUN_01437b50` at `0x01437B50`, recovered as
    /// `TParStepListEditor.FormActivate`. The temperature owner sets the mode
    /// byte before showing the shared editor; the parameter owner leaves it
    /// clear. Activation changes only the caption.
    pub const fn activate(&mut self) {
        self.title = match self.mode {
            EditorMode::Parameter => TITLE,
            EditorMode::Temperature => TEMPERATURE_TITLE,
        };
    }

    pub fn update(&mut self, message: Message) {
        match message {
            Message::ValueChanged(index, value) => {
                self.grid.edit(index, value);
            }
            Message::AddNew => self.add_generated_value(),
            Message::RemoveLast => {
                let _ = self.remove_last();
            }
            Message::Clear => self.clear(),
            Message::Accept => self.rebuild_backing_list(),
        }
    }

    /// Reimplements Ghidra function `FUN_014377e0` at `0x014377E0`.
    ///
    /// It attempts every active text commit, then rebuilds the caller list and
    /// records the staged count. A later close query applies the two-row rule.
    pub fn rebuild_backing_list(&mut self) {
        self.grid.commit();
        let mut backing = self.backing_values.borrow_mut();
        backing.clear();
        backing.extend_from_slice(self.grid.values());
        drop(backing);
        self.output_count = self.grid.values().len();
    }

    /// Reimplements Ghidra function `FUN_01437880` at `0x01437880`.
    pub fn add_generated_value(&mut self) {
        self.grid.add();
    }

    /// Reimplements Ghidra function `FUN_01437ab0` at `0x01437AB0`.
    #[must_use]
    pub fn remove_last(&mut self) -> bool {
        self.grid.remove_last()
    }

    /// Reimplements Ghidra function `FUN_01437b20` at `0x01437B20`.
    pub fn clear(&mut self) {
        self.grid.clear();
    }

    /// Reimplements Ghidra function `FUN_01437bf0` at `0x01437BF0`.
    #[must_use]
    pub const fn query_close(&self) -> bool {
        self.grid.can_close()
    }

    #[must_use]
    pub fn view(&self) -> Element<'_, Message> {
        let mut values = column![text(self.title).size(24)].spacing(6);
        for (index, value) in self.grid.edits().iter().enumerate() {
            values = values.push(
                row![
                    text(format!("Parameter #{}", index + 1)).width(Length::FillPortion(2)),
                    text_input("0", value)
                        .on_input(move |value| Message::ValueChanged(index, value))
                        .width(Length::FillPortion(3)),
                ]
                .spacing(8),
            );
        }
        container(column![
            scrollable(values).height(Length::Fill),
            row![
                button("Add new").on_press(Message::AddNew),
                button("Remove last").on_press(Message::RemoveLast),
                button("Clear").on_press(Message::Clear),
                button("OK").on_press(Message::Accept),
            ]
            .spacing(6),
        ])
        .padding(16)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }

    #[must_use]
    pub fn working_values(&self) -> &[f64] {
        self.grid.values()
    }

    #[must_use]
    pub const fn output_count(&self) -> usize {
        self.output_count
    }

    #[must_use]
    pub const fn title(&self) -> &str {
        self.title
    }
}

#[cfg(test)]
mod parameter_step_list_editor_tests;
