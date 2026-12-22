use std::path::Path;

use iced::widget::{
    button, checkbox, column, container, pick_list, row, scrollable, text, text_input,
};
use iced::{Alignment, Element, Length};
use tiara_core::converter_catalogue::Selection;
pub use tiara_core::converter_catalogue::{ConverterError, ConverterRow, Message, Topology};

use crate::shared::window_shell;

pub const TITLE: &str = "Converters";
pub const SCREENSHOT: &str = "screenshots/Converters_Window.png";
pub const FORM_RESOURCE: &str = "ConvertersDlg";
pub const ORIGINAL_FUNCTION: Option<&str> = Some("01c4a6d0");

// Filtering from FUN_01c4a8f0 (0x01C4A8F0) is shared through
// tiara_core::converter_catalogue::Selection instead of depending on iced.

#[derive(Debug, Default)]
pub struct Window {
    selection: Selection,
}

impl Window {
    pub fn update(&mut self, message: Message) {
        self.selection.update(message);
    }

    /// Shared implementation of `FUN_01c4a760` at `0x01C4A760`.
    #[must_use]
    pub fn manufacturer_query(&self) -> String {
        self.selection.manufacturer_query()
    }

    /// Shared implementation of `FUN_01c4aec0` at `0x01C4AEC0`.
    pub fn begin_open_selected(&mut self) {
        self.selection.begin_open_selected();
    }

    /// Shared implementation of `FUN_01c4b320` at `0x01C4B320`.
    pub fn search_button_click(&mut self) {
        self.selection.search_button_click();
    }

    /// Shared implementation of `FUN_01c4b330` at `0x01C4B330`.
    #[must_use]
    pub fn find_insertion_index(rows: &[ConverterRow], manufacturer: &str, name: &str) -> usize {
        Selection::find_insertion_index(rows, manufacturer, name)
    }

    /// Shared implementation of `FUN_01c4b490` at `0x01C4B490`.
    pub fn insert_row(rows: &mut Vec<ConverterRow>, index: usize, row: ConverterRow) {
        Selection::insert_row(rows, index, row);
    }

    /// Shared implementation of `FUN_01c4b500` at `0x01C4B500`.
    ///
    /// # Errors
    /// Returns the shared catalogue file or validation error.
    pub fn search_catalog(&mut self, directory: &Path) -> Result<usize, ConverterError> {
        self.selection.search_catalog(directory)
    }

    /// Builds the controls associated with `SCREENSHOT` and `FORM_RESOURCE`.
    /// `ORIGINAL_FUNCTION` preserves the recovered function connection when available.
    #[must_use]
    pub fn view(&self) -> Element<'_, Message> {
        let data = self.selection.data();
        let menu = window_shell::empty_menu();
        let toolbar = converter_toolbar();
        let controls = self.filter_controls();
        let results = self.result_grid();
        let body: Element<'_, Message> = container(
            column![controls, results]
                .spacing(12)
                .width(Length::Fill)
                .height(Length::Fill),
        )
        .padding(18)
        .width(Length::Fill)
        .height(Length::Fill)
        .into();
        window_shell::frame(TITLE, menu, toolbar, body, data.status)
    }

    fn filter_controls(&self) -> Element<'_, Message> {
        let data = self.selection.data();
        let mut controls = column![
            labeled_pick_list(
                "Manufacturer",
                data.manufacturers,
                data.manufacturers.get(data.selected_manufacturer).cloned(),
                Message::ManufacturerSelected,
            ),
            labeled_pick_list(
                "Topology",
                &Topology::ALL,
                Some(data.topology),
                Message::TopologySelected,
            ),
        ]
        .spacing(8);
        let labels = [
            "Min Input Voltage",
            "Max Input Voltage",
            "Output Voltage",
            "Max Output Current",
            "Min Frequency",
            "Max Frequency",
        ];
        for (index, label) in labels.into_iter().enumerate() {
            controls = controls.push(labeled_text_input(label, &data.values[index], index));
        }
        controls = controls.push(
            row![
                checkbox("Automotive", data.automotive).on_toggle(Message::AutomotiveToggled),
                checkbox("PMBus", data.pmbus).on_toggle(Message::PmbusToggled),
            ]
            .spacing(12),
        );
        if let Some(name) = &data.pending_missing_example {
            controls = controls.push(
                column![
                    text(format!(
                        "Example {name:?} is missing. Download the converter add-on?"
                    )),
                    row![
                        button("Yes").on_press(Message::MissingExampleDecision(true)),
                        button("No").on_press(Message::MissingExampleDecision(false)),
                    ]
                    .spacing(8),
                ]
                .spacing(4),
            );
        }
        controls.into()
    }

    fn result_grid(&self) -> Element<'_, Message> {
        let data = self.selection.data();
        let mut grid = column![
            row![
                text("Manufacturer").width(Length::FillPortion(2)),
                text("Name").width(Length::FillPortion(2)),
                text("Topology").width(Length::FillPortion(1)),
                text("Vin").width(Length::FillPortion(2)),
                text("Vout").width(Length::FillPortion(2)),
                text("Iout").width(Length::FillPortion(1)),
                text("Frequency").width(Length::FillPortion(2)),
            ]
            .spacing(6)
        ]
        .spacing(4);
        for (index, converter) in data.rows.iter().enumerate() {
            let summary = format!(
                "{} | {} | {} | {} | {} | {} | {}",
                converter.manufacturer,
                converter.name,
                converter.topology,
                converter.input_voltage,
                converter.output_voltage,
                converter.output_current,
                converter.frequency,
            );
            grid = grid.push(button(text(summary)).on_press(Message::RowSelected(index)));
        }
        scrollable(grid).height(Length::Fill).into()
    }
}

fn converter_toolbar<'a>() -> Element<'a, Message> {
    container(
        row![
            button("Search").on_press(Message::Search),
            button("Open").on_press(Message::Open),
        ]
        .spacing(4),
    )
    .padding([3, 6])
    .width(Length::Fill)
    .into()
}

fn labeled_pick_list<'a, T>(
    label: &'a str,
    options: &'a [T],
    selected: Option<T>,
    on_selected: impl Fn(T) -> Message + 'a,
) -> Element<'a, Message>
where
    T: ToString + PartialEq + Clone + 'a,
{
    row![
        text(label).width(Length::FillPortion(2)),
        pick_list(options, selected, on_selected).width(Length::FillPortion(3)),
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .into()
}

fn labeled_text_input<'a>(label: &'a str, value: &'a str, index: usize) -> Element<'a, Message> {
    row![
        text(label).width(Length::FillPortion(2)),
        text_input("", value)
            .on_input(move |value| Message::TextChanged(index, value))
            .width(Length::FillPortion(3)),
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .into()
}

#[cfg(test)]
mod converters_tests;

pub trait ConvertersTeardownHost {
    /// Frees the catalogue the dialog loaded.
    fn free_catalog(&mut self);
}

/// Implements Ghidra function `FUN_01c4a740` at `0x01C4A740`.
///
/// Handles `ConvertersDlg.OnDestroy`.
///
/// Frees the catalogue the dialog owns. The recovered call is the nil-safe
/// free, so closing a dialog that never managed to load its catalogue is not an
/// error.
pub fn destroy_converters_dialog(host: &mut impl ConvertersTeardownHost) {
    host.free_catalog();
}

/// The row both of the dialog's lists start on.
pub const INITIAL_ROW: usize = 0;

/// What building the converters dialog needs from the form.
pub trait ConvertersCreateHost {
    /// Clears the check the dialog starts unticked.
    fn clear_check(&mut self);

    /// Puts the input list on one row.
    fn select_input_row(&mut self, row: usize);

    /// Puts the output list on one row.
    fn select_output_row(&mut self, row: usize);

    /// Builds the list the dialog collects its results in.
    fn create_result_list(&mut self);

    /// Fills the dialog from the current selection.
    fn refresh(&mut self);
}

/// Implements Ghidra function `FUN_01c4a6d0` at `0x01C4A6D0`.
///
/// Handles `ConvertersDlg.OnCreate`.
///
/// Puts the converters dialog into its starting state.
///
/// Both lists are put on their first row before anything is filled in, so the
/// refresh that follows always has a selection to work from — the dialog
/// never opens showing nothing chosen.
pub fn create_converters(host: &mut impl ConvertersCreateHost) {
    host.clear_check();
    host.select_input_row(INITIAL_ROW);
    host.select_output_row(INITIAL_ROW);
    host.create_result_list();
    host.refresh();
}
