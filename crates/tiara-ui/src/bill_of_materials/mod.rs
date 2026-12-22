//! Bill of Materials generation and iced window state.
//!
//! `iced` supplies the window controls and message model. `tiara-core` supplies
//! the shared report fields, stable sorting, grouping, grid, and text output.
//! This window keeps the recovered non-atomic file writer. `FastReport` and
//! the application help system remain host adapters
//! because their state and presentation services are not report file formats.

use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};

use iced::widget::{Row, button, checkbox, column, container, pick_list, row, scrollable, text};
use iced::{Alignment, Element, Length};

// Compatibility exports for the recovered FUN_01983580 tab parser and
// FUN_019a63f0 report generator. The shared implementation lives in tiara-core.
pub use tiara_core::bill_of_materials::{
    ComponentRecord, OrderBy, ReportField, ReportGrid, ReportSettings, generate_report_rows,
    take_first_tab_field,
};
use tiara_core::bill_of_materials::{build_report_grid, write_report_text};

use crate::shared::window_shell;

pub const TITLE: &str = "Bill of Materials";
pub const SCREENSHOT: &str = "screenshots/Bill_of_Materials_Window.png";
pub const FORM_RESOURCE: &str = "LOM";
pub const ORIGINAL_FUNCTION: Option<&str> = Some("01983fe0");
pub const HELP_CONTEXT: u32 = 1013;

const STATUS: &str = "Report settings";
const DEFAULT_PARAMETER_NAMES: [&str; 4] =
    ["Parameter 1", "Parameter 2", "Parameter 3", "Parameter 4"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormInitialization {
    pub grid_headers: [String; 9],
    pub parameter_checkbox_captions: [String; 4],
    pub order_by_fields: [OrderBy; 7],
    pub selected_order_by: OrderBy,
    pub help_context: u32,
    pub report_data_binding: &'static str,
}

/// Initializes the Bill of Materials form and its report adapter metadata.
///
/// Ports Ghidra function `FUN_01983fe0` at `0x01983FE0`.
/// The recovered form-create event sets the nine report headers, uses the four
/// application parameter names in the grid and check boxes, rebuilds the
/// ordering choices, selects Value, assigns help context 1013, and creates the
/// report-data binding. Iced owns layout widths, so the two VCL pixel-width
/// assignments have no separate application state.
#[must_use]
pub fn initialize_form(parameter_names: [&str; 4]) -> FormInitialization {
    let parameter_names = parameter_names.map(str::to_owned);
    FormInitialization {
        grid_headers: [
            "#".to_owned(),
            "Quantity".to_owned(),
            "Label".to_owned(),
            "Value".to_owned(),
            "Footprint".to_owned(),
            parameter_names[0].clone(),
            parameter_names[1].clone(),
            parameter_names[2].clone(),
            parameter_names[3].clone(),
        ],
        parameter_checkbox_captions: std::array::from_fn(|index| {
            format!("&{}: {}", index + 1, parameter_names[index])
        }),
        order_by_fields: OrderBy::ALL,
        selected_order_by: OrderBy::Value,
        help_context: HELP_CONTEXT,
        report_data_binding: "QRListForm.ReportDS",
    }
}

/// Releases the Bill of Materials row storage and report adapter in order.
///
/// Ports Ghidra function `FUN_019848b0` at `0x019848B0`.
/// Rust ownership supplies the recovered nil-safe destruction behavior. The
/// explicit drops keep the observed row-storage-before-report-adapter order.
pub fn destroy_form_resources<RowStorage, ReportAdapter>(
    row_storage: RowStorage,
    report_adapter: ReportAdapter,
) {
    drop(row_storage);
    drop(report_adapter);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModalResult {
    Cancel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReportState {
    Ready,
    NeedsPreparation,
    Busy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReportPresentation {
    Presented,
    Deferred,
}

pub trait ReportPresenter {
    type Error;

    /// Prepares the current report data.
    ///
    /// # Errors
    ///
    /// Returns a host report error when preparation fails.
    fn prepare(&mut self) -> Result<(), Self::Error>;

    /// Shows the prepared report.
    ///
    /// # Errors
    ///
    /// Returns a host report error when presentation fails.
    fn present(&mut self) -> Result<(), Self::Error>;

    /// Adds one presentation request to the host report queue.
    ///
    /// # Errors
    ///
    /// Returns a host report error when the request cannot be queued.
    fn defer(&mut self) -> Result<(), Self::Error>;
}

/// Ports Ghidra function `FUN_01976a20` at `0x01976A20`.
///
/// The adapter prepares a report only when its current state requires it. A
/// busy report receives a deferred job instead of a second direct show call.
///
/// # Errors
///
/// Returns the first preparation, presentation, or queue error from the host.
pub fn show_report<P>(state: ReportState, presenter: &mut P) -> Result<ReportPresentation, P::Error>
where
    P: ReportPresenter,
{
    match state {
        ReportState::Busy => {
            presenter.defer()?;
            Ok(ReportPresentation::Deferred)
        }
        ReportState::NeedsPreparation => {
            presenter.prepare()?;
            presenter.present()?;
            Ok(ReportPresentation::Presented)
        }
        ReportState::Ready => {
            presenter.present()?;
            Ok(ReportPresentation::Presented)
        }
    }
}

pub trait HelpAdapter {
    fn resolve_localized_file(&mut self, base_help_file: &Path) -> PathBuf;
    fn open_context(&mut self, help_file: &Path, context: u32);
}

/// Ports Ghidra function `FUN_01984930` at `0x01984930`.
///
/// The shared resolver selects an installed localized file or returns the base
/// `TINA.CHM` path. The shared help service then opens context 1013.
pub fn open_bill_of_materials_help(install_folder: &Path, help: &mut impl HelpAdapter) {
    let base_help_file = install_folder.join("TINA.CHM");
    let help_file = help.resolve_localized_file(&base_help_file);
    help.open_context(&help_file, HELP_CONTEXT);
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HelpRequest {
    pub base_help_file: PathBuf,
    pub context: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportRequest {
    pub state: ReportState,
    pub grid: ReportGrid,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    SingleComponentChanged(bool),
    EliminateExtraCommasChanged(bool),
    IncludeFieldChanged(ReportField, bool),
    OrderByChanged(OrderBy),
    CreatePressed,
    SavePressed,
    SavePathSelected(Option<PathBuf>),
    PrintPressed,
    ReportCompleted(Result<(), String>),
    ClosePressed,
    HelpPressed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Window {
    records: Vec<ComponentRecord>,
    settings: ReportSettings,
    generated_rows: Vec<String>,
    grid: ReportGrid,
    save_enabled: bool,
    print_enabled: bool,
    modal_result: Option<ModalResult>,
    install_folder: PathBuf,
    save_dialog_requested: bool,
    save_request: Option<PathBuf>,
    report_request: Option<ReportRequest>,
    help_request: Option<HelpRequest>,
    last_error: Option<String>,
    form_initialization: FormInitialization,
}

impl Default for Window {
    fn default() -> Self {
        Self::new(Vec::new(), PathBuf::new())
    }
}

impl Window {
    #[must_use]
    pub fn new(records: Vec<ComponentRecord>, install_folder: PathBuf) -> Self {
        let form_initialization = initialize_form(DEFAULT_PARAMETER_NAMES);
        let settings = ReportSettings {
            order_by: form_initialization.selected_order_by,
            ..ReportSettings::default()
        };
        let mut window = Self {
            records,
            settings,
            generated_rows: Vec::new(),
            grid: ReportGrid::default(),
            save_enabled: false,
            print_enabled: false,
            modal_result: None,
            install_folder,
            save_dialog_requested: false,
            save_request: None,
            report_request: None,
            help_request: None,
            last_error: None,
            form_initialization,
        };
        window.rebuild_report();
        window
    }

    pub fn update(&mut self, message: Message) {
        match message {
            Message::SingleComponentChanged(value) => {
                self.settings.single_component_per_line = value;
            }
            Message::EliminateExtraCommasChanged(value) => {
                self.settings.eliminate_extra_commas = value;
            }
            Message::IncludeFieldChanged(field, value) => {
                self.settings.included_fields[field.index()] = value;
            }
            Message::OrderByChanged(value) => self.settings.order_by = value,
            Message::CreatePressed => self.rebuild_report(),
            Message::SavePressed => {
                self.save_dialog_requested = !self.generated_rows.is_empty();
            }
            Message::SavePathSelected(path) => {
                self.save_dialog_requested = false;
                self.save_request = path.filter(|_| !self.generated_rows.is_empty());
            }
            Message::PrintPressed => self.request_report_preview(),
            Message::ReportCompleted(result) => match result {
                Ok(()) => self.print_enabled = true,
                Err(error) => self.last_error = Some(error),
            },
            Message::ClosePressed => self.close_modal(),
            Message::HelpPressed => {
                self.help_request = Some(HelpRequest {
                    base_help_file: self.install_folder.join("TINA.CHM"),
                    context: HELP_CONTEXT,
                });
            }
        }
    }

    /// Ports Ghidra function `FUN_01983650` at `0x01983650`.
    ///
    /// The method regenerates internal rows, replaces the visible grid, and
    /// enables Save and Print only when the result is not empty. It preserves
    /// the recovered Parameter 4 grid limitation: the selected header exists,
    /// but this handler does not copy that final field to visible data cells.
    pub fn rebuild_report(&mut self) {
        self.generated_rows = generate_report_rows(&self.records, &self.settings);
        self.grid = build_report_grid(&self.generated_rows, &self.settings);
        let has_rows = !self.generated_rows.is_empty();
        self.save_enabled = has_rows;
        self.print_enabled = has_rows;
        self.save_request = None;
        self.report_request = None;
        self.last_error = None;
    }

    /// Ports Ghidra function `FUN_01984650` at `0x01984650`.
    ///
    /// Empty report data does not create a file. Otherwise, this creates or
    /// truncates the target and writes accumulated header prefixes followed by
    /// numbered internal rows. The write is intentionally not atomic.
    ///
    /// # Errors
    ///
    /// Returns the first file creation, write, or flush error. Bytes written
    /// before an error remain in the target.
    pub fn save_report(&self, path: &Path) -> io::Result<()> {
        if self.generated_rows.is_empty() {
            return Ok(());
        }

        let file = File::create(path)?;
        let mut writer = BufWriter::new(file);
        write_report_text(&mut writer, &self.grid.headers, &self.generated_rows)?;
        writer.flush()
    }

    /// Ports Ghidra function `FUN_019848e0` at `0x019848E0`.
    ///
    /// A normal request disables Print until the host reports success. An
    /// error leaves the button disabled because the recovered final enable
    /// operation is not reached on that path.
    fn request_report_preview(&mut self) {
        if !self.print_enabled {
            return;
        }
        self.print_enabled = false;
        self.report_request = Some(ReportRequest {
            state: ReportState::NeedsPreparation,
            grid: self.grid.clone(),
        });
    }

    /// Ports Ghidra function `FUN_01983570` at `0x01983570`.
    ///
    /// The recovered LOM window is modal. Close therefore returns the cancel
    /// result without changing the circuit or rebuilding the report.
    const fn close_modal(&mut self) {
        self.modal_result = Some(ModalResult::Cancel);
    }

    #[must_use]
    pub const fn settings(&self) -> &ReportSettings {
        &self.settings
    }

    #[must_use]
    pub fn generated_rows(&self) -> &[String] {
        &self.generated_rows
    }

    #[must_use]
    pub const fn grid(&self) -> &ReportGrid {
        &self.grid
    }

    #[must_use]
    pub const fn save_enabled(&self) -> bool {
        self.save_enabled
    }

    #[must_use]
    pub const fn print_enabled(&self) -> bool {
        self.print_enabled
    }

    #[must_use]
    pub const fn modal_result(&self) -> Option<ModalResult> {
        self.modal_result
    }

    #[must_use]
    pub const fn save_dialog_requested(&self) -> bool {
        self.save_dialog_requested
    }

    pub const fn take_save_request(&mut self) -> Option<PathBuf> {
        self.save_request.take()
    }

    pub const fn take_report_request(&mut self) -> Option<ReportRequest> {
        self.report_request.take()
    }

    pub const fn take_help_request(&mut self) -> Option<HelpRequest> {
        self.help_request.take()
    }

    #[must_use]
    pub fn last_error(&self) -> Option<&str> {
        self.last_error.as_deref()
    }

    #[must_use]
    pub const fn form_initialization(&self) -> &FormInitialization {
        &self.form_initialization
    }

    /// Builds the controls associated with `SCREENSHOT` and `FORM_RESOURCE`.
    /// `ORIGINAL_FUNCTION` preserves the recovered form-create connection.
    #[must_use]
    pub fn view(&self) -> Element<'_, Message> {
        if self.modal_result.is_some() {
            return text("Bill of Materials closed").into();
        }

        let mut include_fields = column![text("Include in Report")].spacing(4);
        for field in ReportField::ALL {
            include_fields = include_fields.push(
                checkbox(field.heading(), self.settings.includes(field))
                    .on_toggle(move |value| Message::IncludeFieldChanged(field, value)),
            );
        }

        let settings = column![
            checkbox(
                "Single component per line",
                self.settings.single_component_per_line,
            )
            .on_toggle(Message::SingleComponentChanged),
            checkbox(
                "Eliminate extra commas",
                self.settings.eliminate_extra_commas,
            )
            .on_toggle(Message::EliminateExtraCommasChanged),
            include_fields,
            row![
                text("Group and Order By"),
                pick_list(
                    OrderBy::ALL,
                    Some(self.settings.order_by),
                    Message::OrderByChanged,
                ),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        ]
        .spacing(8)
        .width(Length::FillPortion(1));

        let mut report = column![report_row(&self.grid.headers)].spacing(4);
        for grid_row in &self.grid.rows {
            report = report.push(report_row(grid_row));
        }

        let save_button = if self.save_enabled {
            button("Save...").on_press(Message::SavePressed)
        } else {
            button("Save...")
        };
        let print_button = if self.print_enabled {
            button("Print...").on_press(Message::PrintPressed)
        } else {
            button("Print...")
        };
        let controls = row![
            button("Create").on_press(Message::CreatePressed),
            print_button,
            save_button,
            button("Close").on_press(Message::ClosePressed),
            button("Help").on_press(Message::HelpPressed),
        ]
        .spacing(8);

        let mut content = column![
            row![settings, scrollable(report).width(Length::FillPortion(3))]
                .spacing(16)
                .height(Length::Fill),
            controls,
        ]
        .spacing(12);
        if let Some(error) = &self.last_error {
            content = content.push(text(error));
        }

        let body: Element<'_, Message> = container(content)
            .padding(18)
            .width(Length::Fill)
            .height(Length::Fill)
            .into();
        window_shell::frame(
            TITLE,
            window_shell::empty_menu(),
            Row::new().into(),
            body,
            STATUS,
        )
    }
}

fn report_row(cells: &[String]) -> Row<'_, Message> {
    cells
        .iter()
        .fold(Row::new().spacing(8), |report_row, cell| {
            report_row.push(text(cell).width(Length::FillPortion(1)))
        })
}

#[cfg(test)]
mod bill_of_materials_tests;
