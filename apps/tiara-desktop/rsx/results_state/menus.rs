use super::{Mode, Window, commands::Action};
use serde::Serialize;
use wasm_bindgen::prelude::*;

#[derive(Serialize)]
struct Item<'a> {
    label: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    command: Option<Action>,
    #[serde(skip_serializing_if = "Option::is_none")]
    shortcut: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reason: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    checked: Option<bool>,
    disabled: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    children: Vec<Self>,
}

const fn item<'a>(label: &'static str, command: Action, disabled: bool) -> Item<'a> {
    Item {
        label,
        command: Some(command),
        disabled,
        shortcut: None,
        checked: None,
        reason: None,
        children: Vec::new(),
    }
}

const fn submenu<'a>(label: &'static str, disabled: bool, children: Vec<Item<'a>>) -> Item<'a> {
    Item {
        label,
        command: None,
        disabled,
        shortcut: None,
        checked: None,
        reason: None,
        children,
    }
}

impl<'a> Item<'a> {
    const fn key(mut self, shortcut: &'static str) -> Self {
        self.shortcut = Some(shortcut);
        self
    }

    const fn check(mut self, checked: bool) -> Self {
        self.checked = Some(checked);
        self
    }

    const fn reason(mut self, reason: Option<&'a str>) -> Self {
        self.reason = reason;
        self
    }
}

#[derive(Serialize)]
struct Menu<'a> {
    id: &'static str,
    label: &'static str,
    accelerator: usize,
    items: Vec<Item<'a>>,
}

const fn menu<'a>(id: &'static str, label: &'static str, items: Vec<Item<'a>>) -> Menu<'a> {
    Menu {
        id,
        label,
        accelerator: 0,
        items,
    }
}

impl Window {
    fn file_menu(&self) -> Menu<'static> {
        use self::Action::{
            CloseCommand, CsdCommand, OpenCommand, PictureCommand, PrintCommand, SaveAsCommand,
            SaveCommand, TextExportCommand, WavCommand,
        };
        menu(
            "results-file",
            "File",
            vec![
                item("Open...", OpenCommand, self.busy).key("Ctrl+O"),
                item("Save", SaveCommand, !self.can_save || self.busy).key("Ctrl+S"),
                item("Save As...", SaveAsCommand, !self.can_save || self.busy).key("Ctrl+Shift+S"),
                submenu(
                    "Export",
                    !self.can_print || self.comparing || self.drawing.is_some(),
                    vec![
                        item("As Text...", TextExportCommand, false),
                        item(
                            "Common Simulation Data (.csd)...",
                            CsdCommand,
                            !self.plot || self.smith,
                        ),
                        item("Picture...", PictureCommand, self.mode != Mode::Curves),
                        item("WAV...", WavCommand, !self.plot || self.smith),
                    ],
                ),
                item("Print...", PrintCommand, !self.can_print).key("Ctrl+P"),
                item("Close", CloseCommand, self.busy),
            ],
        )
    }

    fn edit_menu(&self) -> Menu<'static> {
        use self::Action::{
            AllCommand, CopyAllCommand, CopyCommand, PasteCommand, PropertiesCommand,
            RemoveComparisonCommand,
        };
        menu(
            "results-edit",
            "Edit",
            vec![
                item("Copy", CopyCommand, !self.can_copy).key("Ctrl+C"),
                item("Copy all", CopyAllCommand, !self.can_copy_all),
                item("Paste", PasteCommand, !self.can_paste).key("Ctrl+V"),
                item(
                    "Remove pasted curves",
                    RemoveComparisonCommand,
                    !self.comparing || self.working,
                ),
                item("Select all", AllCommand, !self.plot),
                item("Curve properties...", PropertiesCommand, !self.selected),
            ],
        )
    }

    fn view_menu(&self) -> Menu<'static> {
        use self::Action::{
            AxesCommand, AxisCommand, BackgroundCommand, CollectCommand, FrequencySlopeCommand,
            GridCommand, NormalCommand, OutputsCommand, RedrawCommand, RoundXCommand,
            RoundYCommand, SeparateCommand, VectorStyleCommand, ViewCommand, WidthCommand,
            ZoomInCommand, ZoomOutCommand,
        };
        let [x, y] = self.adjust.unwrap_or_default();
        let no_axis = self.busy || !self.plot || self.smith;
        menu(
            "results-view",
            "View",
            vec![
                item("Zoom in", ZoomInCommand, !self.graph),
                item("Zoom out", ZoomOutCommand, !self.graph),
                item("Default curve width...", WidthCommand, !self.defaults),
                item("Vector label style...", VectorStyleCommand, !self.defaults),
                item("Redraw", RedrawCommand, false).key("F5"),
                item("100%", NormalCommand, !self.plot || self.digital),
                item("Axis properties...", AxisCommand, !self.plot || self.smith),
                item("Separate curves", SeparateCommand, !self.can_arrange),
                item("Separate outputs", OutputsCommand, !self.can_arrange),
                item("Collect curves", CollectCommand, !self.can_collect),
                item(
                    "Grid view",
                    ViewCommand,
                    !self.run || self.busy || !self.curves_available,
                )
                .check(self.mode == Mode::Table),
                item(
                    "Display axes",
                    AxesCommand,
                    self.busy || (!self.plot && !self.phasor),
                )
                .check(self.axes),
                item("Black results background", BackgroundCommand, false).check(self.black),
                item(
                    "Freq. and slope",
                    FrequencySlopeCommand,
                    !self.plot || self.smith || self.digital || self.nyquist,
                )
                .check(self.frequency_slope),
                item("Display grid", GridCommand, self.busy || !self.plot).check(self.grid),
                item("Round X axis scale", RoundXCommand, no_axis).check(x),
                item("Round Y axis scale", RoundYCommand, no_axis || self.digital).check(y),
            ],
        )
    }

    fn process_menu(&self) -> Menu<'_> {
        use self::Action::{AddCommand, EvaluateCommand, SeriesCommand, SpectrumCommand};
        let limit = self.limit.as_deref();
        menu(
            "results-process",
            "Process",
            vec![
                item("Add curves...", AddCommand, self.unavailable),
                item(
                    "Evaluate...",
                    EvaluateCommand,
                    self.unavailable || limit.is_some_and(|s| !s.is_empty()),
                )
                .reason(limit),
                submenu(
                    "Fourier...",
                    false,
                    vec![
                        item("Fourier Series...", SeriesCommand, !self.fourier)
                            .reason(Some("Select a time-domain curve for Fourier Series.")),
                        item("Fourier Spectrum...", SpectrumCommand, !self.fourier)
                            .reason(Some("Select a time-domain curve for Fourier Spectrum.")),
                    ],
                ),
            ],
        )
    }
}

#[wasm_bindgen]
pub fn results_menus(input: &str) -> Result<String, JsError> {
    let view: Window = serde_json::from_str(input)?;
    let help = menu(
        "results-help",
        "Help",
        vec![
            item("Contents", Action::HelpCommand, !view.help).key("F1"),
            item("About", Action::AboutCommand, false),
        ],
    );
    Ok(serde_json::to_string(&[
        view.file_menu(),
        view.edit_menu(),
        view.view_menu(),
        view.process_menu(),
        help,
    ])?)
}
