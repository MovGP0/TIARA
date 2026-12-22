use std::collections::HashMap;
use std::fmt;
use std::path::Path;

use iced::widget::{button, checkbox, column, container, row, text};
use iced::{Element, Length, Task};
use tiara_core::electrical_rules::{
    CheckReport, ElectricalRulesSettings, ErcSchematic, GraphId, MANUAL_RECHECK_MODE, PageId,
    ResultRow, ResultTarget, run_electrical_rules_check, should_present_automatic_result,
    should_run_automatic_check,
};

pub const TITLE: &str = "Electric Rules Check";
pub const HELP_CONTEXT: u32 = 1086;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowSize {
    pub width: i32,
    pub height: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MonitorBounds {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowPosition {
    pub left: i32,
    pub top: i32,
}

pub trait WindowPlacementAdapter {
    fn active_monitor_bounds(&mut self) -> MonitorBounds;
    fn window_size(&mut self) -> WindowSize;
    fn set_window_position(&mut self, position: WindowPosition);
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ErcUiError {
    Engine(String),
    Persistence(String),
}

impl fmt::Display for ErcUiError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Engine(message) | Self::Persistence(message) => formatter.write_str(message),
        }
    }
}

impl std::error::Error for ErcUiError {}

pub trait CheckEngine {
    /// Runs an ERC pass and returns rows with owned target locations.
    ///
    /// # Errors
    ///
    /// Returns [`ErcUiError`] when the analysis cannot complete.
    fn check(
        &mut self,
        graph: GraphId,
        settings: &ElectricalRulesSettings,
        mode: u8,
    ) -> Result<CheckReport, ErcUiError>;
}

#[derive(Debug, Default)]
pub struct SchematicCheckEngine {
    schematics: HashMap<GraphId, ErcSchematic>,
}

impl SchematicCheckEngine {
    #[must_use]
    pub fn new(schematics: impl IntoIterator<Item = (GraphId, ErcSchematic)>) -> Self {
        Self {
            schematics: schematics.into_iter().collect(),
        }
    }

    pub fn insert(&mut self, graph: GraphId, schematic: ErcSchematic) -> Option<ErcSchematic> {
        self.schematics.insert(graph, schematic)
    }

    #[must_use]
    pub fn schematic(&self, graph: GraphId) -> Option<&ErcSchematic> {
        self.schematics.get(&graph)
    }
}

impl CheckEngine for SchematicCheckEngine {
    fn check(
        &mut self,
        graph: GraphId,
        settings: &ElectricalRulesSettings,
        mode: u8,
    ) -> Result<CheckReport, ErcUiError> {
        let schematic = self.schematics.get_mut(&graph).ok_or_else(|| {
            ErcUiError::Engine(format!("No schematic is registered for graph {}", graph.0))
        })?;
        Ok(run_electrical_rules_check(schematic, settings, mode))
    }
}

/// Loads the shared ERC rule matrix and switches.
///
/// This adapter reimplements the settings-source boundary of Ghidra function
/// `FUN_01d43e00` at `0x01D43E00`. A platform adapter can map the recovered
/// named settings to [`ElectricalRulesSettings`] without coupling this module
/// to one settings-file implementation.
pub trait SettingsSource {
    /// Loads the current ERC settings.
    ///
    /// # Errors
    ///
    /// Returns [`ErcUiError`] when the settings source cannot read the values.
    fn load(&mut self) -> Result<ElectricalRulesSettings, ErcUiError>;
}

/// Loads the shared ERC settings through a platform adapter.
///
/// Reimplements Ghidra function `FUN_01d43e00` at `0x01D43E00`.
///
/// # Errors
///
/// Returns [`ErcUiError`] when the settings source cannot read the values.
pub fn load_settings(
    source: &mut impl SettingsSource,
) -> Result<ElectricalRulesSettings, ErcUiError> {
    source.load()
}

/// Writes the shared ERC rule matrix and switches.
///
/// This adapter reimplements Ghidra function `FUN_01d44460` at `0x01D44460`.
/// The aggregate settings value contains the nine rule rows and the six
/// recovered Boolean switches.
pub trait SettingsStore {
    /// Persists the shared ERC matrix and switches.
    ///
    /// # Errors
    ///
    /// Returns [`ErcUiError`] when the settings sink cannot write the values.
    fn persist(&mut self, settings: &ElectricalRulesSettings) -> Result<(), ErcUiError>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorContext {
    NormalSchematic,
    SpecialText,
}

pub trait EditorNavigation {
    fn active_page(&self) -> Option<PageId>;
    fn switch_to_page(&mut self, page: PageId);
    fn context(&self) -> Option<EditorContext>;
    fn clear_selection(&mut self);
    fn select_and_reveal(&mut self, target: &ResultTarget);
    fn reveal_text_target(&mut self, target: &ResultTarget);
    fn focus_schematic(&mut self);
}

pub trait HelpAdapter {
    fn open_context(&mut self, base_help_file: &Path, context: u32);
}

pub trait GraphOperationAdapter {
    fn graph_id(&self) -> GraphId;
    fn execute(&mut self, operation_code: u8, argument: u16) -> i32;
    fn selected_result(&mut self, alternate: bool) -> bool;
}

pub trait ErrorReporter {
    fn internal_error(&mut self, identity: &str);
    fn operation_error(&mut self, status: i32, event_kind: u8);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Visibility {
    Hidden,
    Visible,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResultLayout {
    Expanded,
    InstructionVisible,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusTarget {
    None,
    Results,
    Schematic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Recheck,
    SelectResult(usize),
    FocusSchematic,
    Close,
    Help,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Message {
    Recheck,
    ResultSelected(usize),
    ResultDoubleClicked,
    Close,
    Help,
    AutomaticChanged(bool),
    ShowWarningsChanged(bool),
    RecurseChanged(bool),
}

#[derive(Debug)]
pub struct Window {
    settings: ElectricalRulesSettings,
    rows: Vec<ResultRow>,
    visibility: Visibility,
    layout: ResultLayout,
    focus: FocusTarget,
    pending_action: Option<Action>,
    initial_position_pending: bool,
}

impl Window {
    /// Creates an ERC window from the shared settings state.
    ///
    /// Reimplements the application-state part of Ghidra function
    /// `FUN_014b78f0` at `0x014B78F0`. The Rust view derives the checkbox state,
    /// warning-control enablement, and help context from owned model state, so
    /// it does not need VCL control writes or a form-owned INI object.
    #[must_use]
    pub const fn new(settings: ElectricalRulesSettings) -> Self {
        Self {
            settings,
            rows: Vec::new(),
            visibility: Visibility::Visible,
            layout: ResultLayout::Expanded,
            focus: FocusTarget::None,
            pending_action: None,
            initial_position_pending: true,
        }
    }

    /// Positions the form once near the lower-right corner of its active monitor.
    ///
    /// Reimplements Ghidra function `FUN_014b7ca0` at `0x014B7CA0`.
    /// The recovered form keeps a 40-pixel right inset and a 120-pixel bottom
    /// inset. Later show events clear the pending flag without moving the form.
    pub fn show(&mut self, host: &mut impl WindowPlacementAdapter) {
        if self.initial_position_pending {
            let monitor = host.active_monitor_bounds();
            let size = host.window_size();
            host.set_window_position(WindowPosition {
                left: monitor
                    .left
                    .saturating_add(monitor.width)
                    .saturating_sub(size.width)
                    .saturating_sub(40),
                top: monitor
                    .top
                    .saturating_add(monitor.height)
                    .saturating_sub(size.height)
                    .saturating_sub(120),
            });
        }
        self.initial_position_pending = false;
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Recheck => self.pending_action = Some(Action::Recheck),
            Message::ResultSelected(index) => {
                self.pending_action = Some(Action::SelectResult(index));
            }
            Message::ResultDoubleClicked => {
                self.pending_action = Some(Action::FocusSchematic);
            }
            Message::Close => self.pending_action = Some(Action::Close),
            Message::Help => self.pending_action = Some(Action::Help),
            Message::AutomaticChanged(enabled) => self.automatic_clicked(enabled),
            Message::ShowWarningsChanged(checked) => self.show_warnings_clicked(checked),
            Message::RecurseChanged(enabled) => self.recurse_clicked(enabled),
        }
        Task::none()
    }

    #[must_use]
    pub const fn take_action(&mut self) -> Option<Action> {
        self.pending_action.take()
    }

    /// Clears all result rows and returns the list to its expanded layout.
    ///
    /// Reimplements Ghidra function `FUN_014b7550` at `0x014B7550`. Rust
    /// [`Vec::clear`] drops each row and its owned target collection, so no
    /// separate attached-object destructor is required.
    pub fn clear_results(&mut self) {
        self.rows.clear();
        self.layout = ResultLayout::Expanded;
    }

    /// Switches to and reveals one target from an ERC result.
    ///
    /// Reimplements Ghidra function `FUN_014b7650` at `0x014B7650`. The editor
    /// adapter owns page switching, related-object selection, viewport panning,
    /// and special text-editor reveal behavior.
    pub fn reveal_target(
        navigation: &mut impl EditorNavigation,
        target: &ResultTarget,
        first_target: bool,
    ) {
        if navigation.active_page() != Some(target.page) {
            navigation.switch_to_page(target.page);
        }
        match navigation.context() {
            Some(EditorContext::NormalSchematic) => {
                if first_target {
                    navigation.clear_selection();
                }
                navigation.select_and_reveal(target);
            }
            Some(EditorContext::SpecialText) => navigation.reveal_text_target(target),
            None => {}
        }
    }

    /// Replaces the current rows with a new manual ERC report.
    ///
    /// Reimplements Ghidra function `FUN_014b7750` at `0x014B7750`. Cleanup
    /// occurs before the engine call. An engine error therefore leaves the old
    /// rows discarded, as in the recovered synchronous path.
    ///
    /// # Errors
    ///
    /// Returns [`ErcUiError`] when the engine cannot complete the check.
    pub fn run_check(
        &mut self,
        graph: GraphId,
        mode: u8,
        engine: &mut impl CheckEngine,
    ) -> Result<(), ErcUiError> {
        self.clear_results();
        let report = engine.check(graph, &self.settings, mode)?;
        let show_instruction = report.has_issue_counts();
        self.rows = report.rows;
        self.focus = FocusTarget::Results;
        self.layout = if show_instruction {
            ResultLayout::InstructionVisible
        } else {
            ResultLayout::Expanded
        };
        Ok(())
    }

    /// Runs the recovered Re-check command with mode `0x0f`.
    ///
    /// Reimplements Ghidra function `FUN_014b7800` at `0x014B7800`.
    ///
    /// # Errors
    ///
    /// Returns [`ErcUiError`] when the engine cannot complete the check.
    pub fn recheck(
        &mut self,
        graph: GraphId,
        engine: &mut impl CheckEngine,
    ) -> Result<(), ErcUiError> {
        self.run_check(graph, MANUAL_RECHECK_MODE, engine)
    }

    /// Reveals all targets attached to one selected result row.
    ///
    /// Reimplements Ghidra function `FUN_014b7840` at `0x014B7840`. Metadata
    /// is stored separately from targets, and only the first target clears the
    /// current schematic selection.
    pub fn select_result(&self, index: usize, navigation: &mut impl EditorNavigation) {
        let Some(row) = self.rows.get(index) else {
            return;
        };
        for (target_index, target) in row.targets.iter().enumerate() {
            Self::reveal_target(navigation, target, target_index == 0);
        }
    }

    /// Hides the modeless window and then persists shared ERC settings.
    ///
    /// Reimplements Ghidra function `FUN_014b78c0` at `0x014B78C0`. Results
    /// and editor highlights remain intact.
    ///
    /// # Errors
    ///
    /// Returns [`ErcUiError`] when the settings sink cannot persist the state.
    pub fn close_and_persist(&mut self, store: &mut impl SettingsStore) -> Result<(), ErcUiError> {
        self.visibility = Visibility::Hidden;
        store.persist(&self.settings)
    }

    /// Clears schematic highlights when the window receives a close event.
    ///
    /// Reimplements Ghidra function `FUN_014b7c20` at `0x014B7C20`. Direct
    /// hiding through [`Self::close_and_persist`] remains separate and does not
    /// clear the current selection.
    pub fn release_highlights_on_close(navigation: &mut impl EditorNavigation) {
        navigation.clear_selection();
    }

    /// Opens TINA help at the ERC context.
    ///
    /// Reimplements Ghidra function `FUN_014b7ac0` at `0x014B7AC0`. The help
    /// adapter resolves any current-language variant and owns process-level
    /// help dispatch.
    pub fn open_help(install_folder: &Path, help: &mut impl HelpAdapter) {
        help.open_context(&install_folder.join("TINA.CHM"), HELP_CONTEXT);
    }

    /// Applies Automatic ERC immediately and updates warning-control enablement.
    ///
    /// Reimplements Ghidra function `FUN_014b7ba0` at `0x014B7BA0`.
    pub const fn automatic_clicked(&mut self, enabled: bool) {
        self.settings.presentation.automatic_enabled = enabled;
    }

    /// Stores the inverse of the recovered `SkipAutoERCWarnings` flag.
    ///
    /// Reimplements Ghidra function `FUN_014b7bf0` at `0x014B7BF0`. The Rust
    /// settings model uses the positive UI name `show_on_warnings`.
    pub const fn show_warnings_clicked(&mut self, checked: bool) {
        self.settings.presentation.show_on_warnings = checked;
    }

    /// Returns input focus to the schematic editor.
    ///
    /// Reimplements Ghidra function `FUN_014b7c40` at `0x014B7C40`.
    pub fn focus_after_double_click(&mut self, navigation: &mut impl EditorNavigation) {
        navigation.focus_schematic();
        self.focus = FocusTarget::Schematic;
    }

    /// Applies Multi-level ERC to later manual and automatic checks.
    ///
    /// Reimplements Ghidra function `FUN_014b7c70` at `0x014B7C70`.
    pub const fn recurse_clicked(&mut self, enabled: bool) {
        self.settings.presentation.recurse = enabled;
    }

    /// Replaces the visible rows with one automatic-check result.
    ///
    /// The list replacement reimplements Ghidra function `FUN_014b7810` at
    /// `0x014B7810`. Rust ownership also drops the replaced row targets.
    fn present_automatic_report(
        &mut self,
        settings: &ElectricalRulesSettings,
        report: CheckReport,
    ) {
        self.settings.clone_from(settings);
        self.clear_results();
        let show_instruction = report.has_issue_counts();
        self.rows = report.rows;
        self.visibility = Visibility::Visible;
        self.focus = FocusTarget::Results;
        self.layout = if show_instruction {
            ResultLayout::InstructionVisible
        } else {
            ResultLayout::Expanded
        };
    }

    #[must_use]
    pub const fn settings(&self) -> &ElectricalRulesSettings {
        &self.settings
    }

    #[must_use]
    pub fn rows(&self) -> &[ResultRow] {
        &self.rows
    }

    #[must_use]
    pub const fn visibility(&self) -> Visibility {
        self.visibility
    }

    #[must_use]
    pub const fn layout(&self) -> ResultLayout {
        self.layout
    }

    #[must_use]
    pub const fn focus(&self) -> FocusTarget {
        self.focus
    }

    #[must_use]
    pub fn view(&self) -> Element<'_, Message> {
        let messages = self
            .rows
            .iter()
            .map(|result| result.message.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        let warning_control = checkbox(
            "Show on Warnings",
            self.settings.presentation.show_on_warnings,
        )
        .on_toggle_maybe(
            self.settings
                .presentation
                .automatic_enabled
                .then_some(Message::ShowWarningsChanged),
        );
        let content = column![
            text(TITLE).size(18),
            text(messages),
            text(match self.layout {
                ResultLayout::Expanded => "",
                ResultLayout::InstructionVisible => {
                    "Click an error or warning to highlight its schematic targets."
                }
            }),
            checkbox(
                "Automatic ERC",
                self.settings.presentation.automatic_enabled
            )
            .on_toggle(Message::AutomaticChanged),
            warning_control,
            checkbox("Multi-level ERC", self.settings.presentation.recurse)
                .on_toggle(Message::RecurseChanged),
            row![
                button("Re-check").on_press(Message::Recheck),
                button("Help").on_press(Message::Help),
                button("Close").on_press(Message::Close),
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

/// Destroys the application-owned ERC window.
///
/// Reimplements Ghidra function `FUN_014b7a90` at `0x014B7A90`. Taking the
/// option drops all result rows and releases the application reference. Rust
/// adapters own their settings resources outside the window and drop them at
/// their normal ownership boundary.
pub fn destroy_window(window: &mut Option<Window>) {
    *window = None;
}

/// Opens the application-owned ERC window and runs a manual check.
///
/// Reimplements Ghidra function `FUN_01c93da0` at `0x01C93DA0`. The function
/// creates the window only when needed, shows the retained instance, and runs
/// the recovered mode-`0x0f` check.
///
/// # Errors
///
/// Returns [`ErcUiError`] when the engine cannot complete the check.
pub fn open_and_recheck(
    window: &mut Option<Window>,
    settings: &ElectricalRulesSettings,
    graph: GraphId,
    engine: &mut impl CheckEngine,
) -> Result<(), ErcUiError> {
    let result_window = window.get_or_insert_with(|| Window::new(settings.clone()));
    result_window.visibility = Visibility::Visible;
    result_window.recheck(graph, engine)
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AutomaticCoordinatorState {
    pub globally_suppressed: bool,
    pub last_presented_result: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AutomaticCheckRequest {
    pub operation_code: u8,
    pub alternate_result: bool,
    pub caller_suppressed: bool,
    pub event_kind: u8,
    pub argument: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GraphOperationOutcome {
    NullGraph,
    Completed {
        operation_status: i32,
        selected_result: bool,
    },
}

/// Coordinates a graph operation with gated automatic ERC presentation.
///
/// Reimplements Ghidra function `FUN_014b7d50` at `0x014B7D50`. The function
/// reports a null graph, applies the recovered automatic-check and display
/// gates, creates or reuses the modeless results window, and then continues the
/// underlying graph operation. Negative operation status is reported after the
/// operation, and the requested graph result is returned.
///
/// # Errors
///
/// Returns [`ErcUiError`] when an eligible automatic check cannot complete.
pub fn coordinate_graph_operation(
    window: &mut Option<Window>,
    graph: Option<&mut impl GraphOperationAdapter>,
    request: AutomaticCheckRequest,
    state: &mut AutomaticCoordinatorState,
    settings: &ElectricalRulesSettings,
    engine: &mut impl CheckEngine,
    errors: &mut impl ErrorReporter,
) -> Result<GraphOperationOutcome, ErcUiError> {
    let Some(graph) = graph else {
        errors.internal_error("GraphGen.Init_Graph");
        return Ok(GraphOperationOutcome::NullGraph);
    };

    if should_run_automatic_check(
        request.operation_code,
        request.event_kind,
        state.globally_suppressed,
        settings.presentation.automatic_enabled,
        request.caller_suppressed,
    ) {
        let report = engine.check(graph.graph_id(), settings, request.operation_code)?;
        if should_present_automatic_result(
            report.packed_result,
            state.last_presented_result,
            settings.presentation.show_on_warnings,
        ) {
            state.last_presented_result = report.packed_result;
            let result_window = window.get_or_insert_with(|| Window::new(settings.clone()));
            result_window.present_automatic_report(settings, report);
        }
    }

    let operation_status = graph.execute(request.operation_code, request.argument);
    if request.operation_code != MANUAL_RECHECK_MODE && operation_status < 0 {
        errors.operation_error(operation_status, request.event_kind);
    }
    let selected_result = graph.selected_result(request.alternate_result);
    Ok(GraphOperationOutcome::Completed {
        operation_status,
        selected_result,
    })
}

#[cfg(test)]
mod electric_rules_check_tests;
