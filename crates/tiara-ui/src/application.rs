use iced::widget::{button, container, horizontal_space, pane_grid, row, text};
use iced::{Alignment, Element, Length};

use tiara_core::global_parameters::Evaluator;

use crate::dock::{Dock, Group};
use crate::schematic_editor::chrome;

use crate::schematic_editor;
use crate::shared::theme::CustomThemeFile;
use crate::window_catalog::WindowKind;

#[path = "application_interactive.rs"]
mod interactive;

#[cfg(test)]
#[path = "application_interactive_tests.rs"]
mod interactive_tests;

#[derive(Debug, Clone)]
pub enum Message {
    /// A scheduling event for an active Interactive session.
    InteractiveTick,
    /// Show one window instead of the one on screen.
    ///
    /// The original gives each of these its own window; this shell shows one at
    /// a time, so a menu command that opens a window changes which is shown.
    ShowWindow(WindowKind),
    /// A key was pressed, which may be a menu command's shortcut.
    KeyPressed(iced::keyboard::Key, iced::keyboard::Modifiers),
    SchematicEditor(schematic_editor::Message),
    AboutTina(crate::about_box::Message),
    AcMultisineAnalysis(crate::ac_multisine_analysis::Message),
    AnalysisModeSelection(crate::analysis_mode_selection::Message),
    AnalysisOptions(crate::analysis_options::Message),
    AnalysisParameters(crate::analysis_parameters::Message),
    AnalysisResults(crate::analysis_results::Message),
    BatchSimulation(crate::batch_simulation::Message),
    BillOfMaterials(crate::bill_of_materials::Message),
    BlockWizard(crate::block_wizard::Message),
    ComponentBarEditor(crate::component_bar_editor::Message),
    ComponentExplorer(crate::component_explorer::Message),
    Converters(crate::converters::Message),
    DcTransferAnalysis(crate::dc_transfer_analysis::Message),
    DesignTool(crate::design_tool::Message),
    DigitalSignalGenerator(crate::digital_signal_generator::Message),
    DrawingPreferences(crate::drawing_preferences::Message),
    EquationEditor(crate::equation_editor::Message),
    ExamManager(crate::exam_manager::Message),
    FilterDesign(crate::filter_design::Message),
    FindComponent(crate::find_component::Message),
    FlowchartEditor(crate::flowchart_editor::Message),
    FootprintNameEditor(crate::footprint_name_editor::Message),
    GlobalParameterEditor(crate::global_parameter_editor::Message),
    FourierSeries(crate::fourier_series::Message),
    FrequencySpectrum(crate::frequency_spectrum::Message),
    FunctionGenerator(crate::function_generator::Message),
    InsertText(crate::insert_text::Message),
    InteractiveMode(crate::interactive_mode::Message),
    Interpreter(crate::interpreter::Message),
    LogicAnalyzer(crate::logic_analyzer::Message),
    LogicDesign(crate::logic_design::Message),
    LtspiceImport(crate::ltspice_import::Message),
    MacroProperties(crate::macro_properties::Message),
    MacroWizard(crate::macro_wizard::Message),
    MapFaultToHardware(crate::map_fault_to_hardware::Message),
    Multimeter(crate::multimeter::Message),
    NetlistEditor(crate::netlist_editor::Message),
    NetworkAnalyzer(crate::network_analyzer::Message),
    NumericalFormat(crate::numerical_format::Message),
    Oscilloscope(crate::oscilloscope::Message),
    PcbComponentWizard(crate::pcb_component_wizard::Message),
    PcbDesign(crate::pcb_design::Message),
    PcbViewer(crate::pcb_viewer::Message),
    ProtectCircuit(crate::protect_circuit::Message),
    PythonShell(crate::python_shell::Message),
    SchematicReconciliation(crate::schematic_reconciliation::Message),
    SchematicSymbolEditor(crate::schematic_symbol_editor::Message),
    SelectTinaFolder(crate::select_tina_folder::Message),
    SerialMonitor(crate::serial_monitor::Message),
    SignalAnalyzer(crate::signal_analyzer::Message),
    /// A region of the dock was clicked, so it takes the keyboard.
    DockFocused(pane_grid::Pane),
    /// A tab in one region was chosen.
    DockTabSelected(pane_grid::Pane, usize),
    /// A tab in one region was closed.
    DockTabClosed(pane_grid::Pane, usize),
    /// A region was dragged onto another.
    DockDragged(pane_grid::DragEvent),
    /// The divider between two regions was moved.
    DockResized(pane_grid::ResizeEvent),
    SpectrumAnalyzer(crate::spectrum_analyzer::Message),
    SpiceCommandEditor(crate::spice_command_editor::Message),
    SpiceExport(crate::spice_export::Message),
    SymbolTable(crate::symbol_table::Message),
    TestAndMeasurementOptions(crate::test_and_measurement_options::Message),
    TransientAnalysis(crate::transient_analysis::Message),
    XyRecorder(crate::xy_recorder::Message),
}

/// No `Debug`: one of its windows holds a task the runtime has not run yet,
/// and a task cannot be printed.
#[derive(Default)]
pub struct TiaraApplication {
    /// Where the windows sit, and which of them has the keyboard.
    dock: Dock,
    /// Work a window asked for that the runtime has not run yet.
    ///
    /// A dialog that opens a file picker or reads a file hands back a task,
    /// and only the runtime can run one - so it waits here until `update`
    /// hands it over.
    pending: Option<iced::Task<Message>>,
    theme: CustomThemeFile,
    schematic_editor: schematic_editor::SchematicEditor,
    interactive_run: Option<interactive::InteractiveRun>,
    about_box: crate::about_box::Window,
    ac_multisine_analysis: crate::ac_multisine_analysis::Window,
    analysis_mode_selection: crate::analysis_mode_selection::Window,
    analysis_options: crate::analysis_options::Window,
    analysis_parameters: crate::analysis_parameters::Window,
    analysis_results: crate::analysis_results::Window,
    batch_simulation: crate::batch_simulation::Window,
    bill_of_materials: crate::bill_of_materials::Window,
    block_wizard: crate::block_wizard::Window,
    component_bar_editor: crate::component_bar_editor::Window,
    component_explorer: crate::component_explorer::Window,
    converters: crate::converters::Window,
    design_tool: crate::design_tool::Window,
    digital_signal_generator: crate::digital_signal_generator::Window,
    drawing_preferences: crate::drawing_preferences::Window,
    equation_editor: crate::equation_editor::Window,
    exam_manager: crate::exam_manager::Window,
    filter_design: crate::filter_design::Window,
    find_component: crate::find_component::Window,
    flowchart_editor: crate::flowchart_editor::Window,
    footprint_name_editor: crate::footprint_name_editor::Window,
    global_parameter_editor: crate::global_parameter_editor::Window,
    /// What the Global Parameter Editor acts on, which the original keeps in
    /// the document it was opened over.
    parameter_environment: crate::global_parameter_editor::EditorEnvironment,
    fourier_series: crate::fourier_series::Window,
    frequency_spectrum: crate::frequency_spectrum::Window,
    function_generator: crate::function_generator::Window,
    insert_text: crate::insert_text::Window,
    interactive_mode: crate::interactive_mode::Window,
    interpreter: crate::interpreter::Window,
    logic_analyzer: crate::logic_analyzer::Window,
    logic_design: crate::logic_design::Window,
    ltspice_import: crate::ltspice_import::Window<crate::ltspice_import::shell::Services>,
    macro_properties: crate::macro_properties::Window,
    macro_wizard: crate::macro_wizard::Window,
    map_fault_to_hardware: crate::map_fault_to_hardware::Window,
    multimeter: crate::multimeter::Window,
    netlist_editor: crate::netlist_editor::Window,
    network_analyzer: crate::network_analyzer::Window,
    numerical_format: crate::numerical_format::Window,
    oscilloscope: crate::oscilloscope::Window,
    pcb_component_wizard: crate::pcb_component_wizard::Window,
    pcb_design: crate::pcb_design::Window,
    pcb_viewer: crate::pcb_viewer::Window,
    protect_circuit: crate::protect_circuit::Window,
    python_shell: crate::python_shell::Window,
    schematic_reconciliation: crate::schematic_reconciliation::Window,
    schematic_symbol_editor: crate::schematic_symbol_editor::Window,
    select_tina_folder: crate::select_tina_folder::Window,
    serial_monitor: crate::serial_monitor::Window,
    signal_analyzer: crate::signal_analyzer::Window,
    spectrum_analyzer: crate::spectrum_analyzer::Window,
    spice_command_editor: crate::spice_command_editor::Window,
    spice_export: crate::spice_export::Window,
    symbol_table: crate::symbol_table::Window,
    test_and_measurement_options: crate::test_and_measurement_options::Window,
    transient_analysis: crate::transient_analysis::Window,
    transient_settings: crate::transient_analysis::Window,
    ac_transfer_analysis: crate::ac_transfer_analysis::Window,
    temperature_analysis: crate::temperature_analysis::Window,
    steady_state_analysis: crate::steady_state_analysis::SteadyStateAnalysisWindow,
    dc_transfer_analysis: crate::dc_transfer_analysis::Window,
    dc_transfer_settings: crate::dc_transfer_analysis::Window,
    xy_recorder: crate::xy_recorder::Window,
}

impl TiaraApplication {
    /// The application as the user runs it, with an editor that keeps what it
    /// is told between one run and the next.
    ///
    /// `Default` deliberately keeps nothing, so that a test never writes over
    /// the settings of the copy the user is looking at.
    #[must_use]
    pub fn remembering() -> Self {
        Self {
            schematic_editor: schematic_editor::SchematicEditor::remembering(
                schematic_editor::settings_path(),
            ),
            ..Self::default()
        }
    }

    pub(crate) fn title(&self) -> String {
        // The editor leads with the document it holds; the other windows are
        // named by the resource alone.
        if self.active_window() == WindowKind::SchematicEditor {
            return self.schematic_editor.window_title();
        }

        self.active_window().title().to_owned()
    }

    /// The key presses the editor answers to.
    ///
    /// The press is only carried here; which command it chooses is settled in
    /// `update`, where the editor's state is to hand. `on_key_press` takes a
    /// plain function and so cannot be told the state itself.
    pub(crate) fn subscription(&self) -> iced::Subscription<Message> {
        let keys = iced::keyboard::on_key_press(|key, modifiers| {
            Some(Message::KeyPressed(key, modifiers))
        });
        if self.interactive_run.is_some() {
            iced::Subscription::batch([
                keys,
                iced::time::every(std::time::Duration::from_millis(100))
                    .map(|_| Message::InteractiveTick),
            ])
        } else {
            keys
        }
    }

    pub(crate) fn iced_theme(&self) -> iced::Theme {
        self.theme.iced_theme()
    }

    /// Replaces the active theme with a complete Signex-shape theme document.
    ///
    /// # Errors
    ///
    /// Returns a JSON error when the document is malformed or does not contain
    /// the complete `name`, `tokens`, and `canvas` fields.
    pub fn apply_theme_json(&mut self, source: &str) -> Result<(), serde_json::Error> {
        self.theme = CustomThemeFile::from_json(source)?;
        Ok(())
    }

    /// Answers a message, and closes the window if the editor has been told
    /// to leave.
    ///
    /// Leaving is the shell's to do - only it can close the window - but the
    /// question about work that has not been saved is the editor's, so the
    /// editor is asked afterwards whether it settled that question.
    pub(crate) fn update(&mut self, message: Message) -> iced::Task<Message> {
        self.handle(message);
        if self.schematic_editor.is_closing() {
            return iced::exit();
        }
        self.pending.take().unwrap_or_else(iced::Task::none)
    }

    /// Everything that happens when the schematic editor is used.
    ///
    /// A menu command may run an analysis, open a window this shell has, or
    /// simply be the editor's own; and any of them may leave a run to draw.
    fn schematic_editor_message(&mut self, message: schematic_editor::Message) {
        self.prepare_interactive_message(&message);
        if self.ran_an_analysis(&message) {
            self.schematic_editor.shut_the_menu();
            self.show_any_new_run();
            return;
        }
        if let schematic_editor::Message::MenuCommand(name) = message
            && let Some(window) = schematic_editor::menu_targets::window_for(name)
        {
            // The SPICE editor opens on the netlist of the sheet being
            // edited, as the original does: a netlist is a view of a
            // circuit before it is a file of its own.
            if window == WindowKind::NetlistEditor {
                let netlist = self.schematic_editor.netlist_of_the_sheet();
                self.netlist_editor.show_netlist(&netlist);
            }
            self.handle(Message::ShowWindow(window));
        }
        self.schematic_editor.update(message);
        self.refresh_interactive(false);
        self.show_any_new_run();
    }

    /// Runs whichever analysis a menu command means, over the dialog that
    /// holds its settings.
    ///
    /// Answers whether it ran anything, so the caller knows to stop. Kept
    /// apart from `handle` because each analysis needs its own dialog and
    /// the list will grow.
    fn ran_an_analysis(&mut self, message: &schematic_editor::Message) -> bool {
        // These commands use settings held by their analysis windows.
        // Transient and DC transfer open their dialogs first and run only
        // when those dialogs are accepted.
        if *message == schematic_editor::Message::MenuCommand("SteadyStateSolver") {
            // Only the transient method is a directive; the two Jacobian
            // ones are the original's own and say so rather than running
            // something that answers a different question.
            match self.steady_state_analysis.asking() {
                Some(asking) => {
                    self.schematic_editor.run_asked(asking);
                }
                None => {
                    if let Some(why) = self.steady_state_analysis.why_not() {
                        self.schematic_editor.say(format!("Cannot run: {why}"));
                    }
                }
            }
            return true;
        }
        if *message == schematic_editor::Message::MenuCommand("TemperatureAnalysis1") {
            let asking = self.temperature_analysis.asking();
            self.schematic_editor.run_asked(asking);
            return true;
        }
        if *message == schematic_editor::Message::MenuCommand("ACTransferCharateristic") {
            let asking = self.ac_transfer_analysis.asking();
            self.schematic_editor.run_asked(asking);
            return true;
        }
        // `Interactive > Start` runs whichever of the five modes the menu
        // is set to. The five themselves only choose the mode - they share
        // one handler in the original that stores the item's Tag.
        if *message == schematic_editor::Message::MenuCommand("mnStartInteractive") {
            self.start_interactive();
            return true;
        }
        if *message == schematic_editor::Message::MenuCommand("mnStopInteractive") {
            self.stop_interactive();
            self.schematic_editor.say("Interactive stopped");
            return true;
        }
        // A menu command that names a window this shell has opens it.
        false
    }

    /// Shows a run's curves in the window that draws them.
    ///
    /// Called after every schematic-editor message rather than only after
    /// the analysis ones, because a run can be started from the menu, from
    /// a dialog or by repeating the last one, and this way none of those
    /// has to remember to say so. A run that measured nothing, and a
    /// message that started no run at all, both do nothing here.
    fn show_any_new_run(&mut self) {
        let curves = self.schematic_editor.take_new_curves();
        if self.analysis_results.show_run(&curves) {
            self.dock.show(WindowKind::AnalysisResults);
        }
    }

    fn handle(&mut self, message: Message) {
        match message {
            Message::InteractiveTick => self.refresh_interactive(true),
            message @ (Message::ShowWindow(_)
            | Message::KeyPressed(..)
            | Message::SchematicEditor(_)
            | Message::DockFocused(_)
            | Message::DockTabSelected(..)
            | Message::DockTabClosed(..)
            | Message::DockDragged(_)
            | Message::DockResized(_)) => self.handle_shell_message(message),
            message @ (Message::AboutTina(_)
            | Message::ComponentExplorer(_)
            | Message::DcTransferAnalysis(_)
            | Message::GlobalParameterEditor(_)
            | Message::LtspiceImport(_)
            | Message::MacroProperties(_)
            | Message::NetlistEditor(_)
            | Message::NumericalFormat(_)
            | Message::SelectTinaFolder(_)) => self.handle_special_window_message(message),
            message @ (Message::AcMultisineAnalysis(_)
            | Message::AnalysisModeSelection(_)
            | Message::AnalysisOptions(_)
            | Message::AnalysisParameters(_)
            | Message::AnalysisResults(_)
            | Message::BatchSimulation(_)
            | Message::BillOfMaterials(_)
            | Message::BlockWizard(_)
            | Message::ComponentBarEditor(_)
            | Message::Converters(_)
            | Message::DesignTool(_)
            | Message::DigitalSignalGenerator(_)) => self.handle_window_group_one(message),
            message @ (Message::DrawingPreferences(_)
            | Message::EquationEditor(_)
            | Message::ExamManager(_)
            | Message::FilterDesign(_)
            | Message::FindComponent(_)
            | Message::FlowchartEditor(_)
            | Message::FootprintNameEditor(_)
            | Message::FourierSeries(_)
            | Message::FrequencySpectrum(_)
            | Message::FunctionGenerator(_)
            | Message::InsertText(_)
            | Message::InteractiveMode(_)) => self.handle_window_group_two(message),
            message @ (Message::Interpreter(_)
            | Message::LogicAnalyzer(_)
            | Message::LogicDesign(_)
            | Message::MacroWizard(_)
            | Message::MapFaultToHardware(_)
            | Message::Multimeter(_)
            | Message::NetworkAnalyzer(_)
            | Message::Oscilloscope(_)
            | Message::PcbComponentWizard(_)
            | Message::PcbDesign(_)
            | Message::PcbViewer(_)
            | Message::ProtectCircuit(_)) => self.handle_window_group_three(message),
            message @ (Message::PythonShell(_)
            | Message::SchematicReconciliation(_)
            | Message::SchematicSymbolEditor(_)
            | Message::SerialMonitor(_)
            | Message::SignalAnalyzer(_)
            | Message::SpectrumAnalyzer(_)
            | Message::SpiceCommandEditor(_)
            | Message::SpiceExport(_)
            | Message::SymbolTable(_)
            | Message::TestAndMeasurementOptions(_)
            | Message::TransientAnalysis(_)
            | Message::XyRecorder(_)) => self.handle_window_group_four(message),
        }
    }

    fn handle_shell_message(&mut self, message: Message) {
        match message {
            Message::ShowWindow(window) => self.show_window(window),
            Message::KeyPressed(key, modifiers) => self.handle_key_pressed(&key, modifiers),
            Message::SchematicEditor(message) => self.schematic_editor_message(message),
            Message::DockFocused(pane) => self.dock.focus(pane),
            Message::DockTabSelected(pane, at) => self.dock.select(pane, at),
            Message::DockTabClosed(pane, at) => self.dock.close(pane, at),
            Message::DockDragged(event) => self.handle_dock_dragged(event),
            Message::DockResized(event) => self.dock.resize(event),
            _ => {}
        }
    }

    fn show_window(&mut self, window: WindowKind) {
        if window == WindowKind::SelectTinaFolder && !self.dock.holds(window) {
            self.select_tina_folder.open_standard();
        }
        if window == WindowKind::TransientAnalysis && !self.dock.holds(window) {
            self.transient_analysis = self.transient_settings.clone();
        }
        if window == WindowKind::DcTransferAnalysis && !self.dock.holds(window) {
            self.dc_transfer_analysis = self.dc_transfer_settings.clone();
            self.dc_transfer_analysis
                .offer_sources(self.schematic_editor.sources());
        }
        self.dock.show(window);
    }

    fn handle_dock_dragged(&mut self, event: pane_grid::DragEvent) {
        if let pane_grid::DragEvent::Dropped { pane, target } = event {
            self.dock.drop(pane, target);
        }
    }

    fn handle_key_pressed(
        &mut self,
        key: &iced::keyboard::Key,
        modifiers: iced::keyboard::Modifiers,
    ) {
        if self.active_window() == WindowKind::DcTransferAnalysis && modifiers.is_empty() {
            match key {
                iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape) => {
                    self.handle_dc_transfer(crate::dc_transfer_analysis::Message::Cancelled);
                    return;
                }
                iced::keyboard::Key::Named(iced::keyboard::key::Named::Enter) => {
                    self.handle_dc_transfer(crate::dc_transfer_analysis::Message::Accepted);
                    return;
                }
                _ => {}
            }
        }
        if self.active_window() == WindowKind::TransientAnalysis && modifiers.is_empty() {
            match key {
                iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape) => {
                    self.handle_transient_analysis(crate::transient_analysis::Message::Cancelled);
                    return;
                }
                iced::keyboard::Key::Named(iced::keyboard::key::Named::Enter) => {
                    self.handle_transient_analysis(crate::transient_analysis::Message::Accepted);
                    return;
                }
                _ => {}
            }
        }
        if self.active_window() == WindowKind::SelectTinaFolder && modifiers.is_empty() {
            if matches!(
                key,
                iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape)
            ) {
                self.handle(Message::SelectTinaFolder(
                    crate::select_tina_folder::Message::CancelPressed,
                ));
                return;
            }
            if matches!(
                key,
                iced::keyboard::Key::Named(iced::keyboard::key::Named::Enter)
            ) {
                self.handle(Message::SelectTinaFolder(
                    crate::select_tina_folder::Message::ImportPressed,
                ));
                return;
            }
        }
        if self.schematic_editor.menu_is_open() || modifiers.alt() {
            if let Some(name) = self.schematic_editor.navigate_menu(key, modifiers) {
                self.handle(Message::SchematicEditor(
                    schematic_editor::Message::MenuCommand(name),
                ));
            }
            return;
        }
        if matches!(
            key,
            iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape)
        ) && modifiers.is_empty()
        {
            self.handle(Message::SchematicEditor(
                schematic_editor::Message::CancelTool,
            ));
            return;
        }
        if let Some(name) =
            schematic_editor::shortcuts::command_for(key, modifiers, self.schematic_editor.state())
        {
            self.handle(Message::SchematicEditor(
                schematic_editor::Message::MenuCommand(name),
            ));
        }
    }

    fn handle_special_window_message(&mut self, message: Message) {
        match message {
            Message::AboutTina(message) => self.handle_about_tina(message),
            Message::DcTransferAnalysis(message) => self.handle_dc_transfer(message),
            Message::ComponentExplorer(message) => self.handle_component_explorer(message),
            Message::GlobalParameterEditor(message) => self.handle_global_parameter_editor(message),
            Message::LtspiceImport(message) => self.handle_ltspice_import(message),
            Message::MacroProperties(message) => {
                self.pending = Some(
                    self.macro_properties
                        .update(message)
                        .map(Message::MacroProperties),
                );
            }
            Message::NetlistEditor(message) => {
                self.pending = Some(
                    self.netlist_editor
                        .update(message)
                        .map(Message::NetlistEditor),
                );
            }
            Message::NumericalFormat(message) => self.handle_numerical_format(message),
            Message::SelectTinaFolder(message) => self.handle_select_tina_folder(message),
            _ => {}
        }
    }

    fn handle_about_tina(&mut self, message: crate::about_box::Message) {
        let _ = self.about_box.update(message);
        if self.about_box.take_close_requested() {
            self.dock.close_window(WindowKind::AboutTina);
        }
    }

    fn handle_component_explorer(&mut self, message: crate::component_explorer::Message) {
        let reveal = matches!(
            message,
            crate::component_explorer::Message::TreeSelectionChanged(Some(_))
        );
        let _ = self
            .component_explorer
            .update(message, &mut self.schematic_editor);
        if reveal {
            let _ = self.component_explorer.update(
                crate::component_explorer::Message::CircuitTreeClicked,
                &mut self.schematic_editor,
            );
        }
    }

    fn handle_global_parameter_editor(&mut self, message: crate::global_parameter_editor::Message) {
        let _ = self.global_parameter_editor.update(
            message,
            &mut self.parameter_environment,
            &Evaluator,
        );
    }

    fn handle_ltspice_import(&mut self, message: crate::ltspice_import::Message) {
        self.pending = Some(
            self.ltspice_import
                .update(message)
                .map(Message::LtspiceImport),
        );
        let services = self.ltspice_import.services();
        let taken = services
            .lock()
            .ok()
            .and_then(|mut services| services.take_imported());
        if let Some((document, _)) = taken {
            self.schematic_editor.open_imported(document);
            self.dock.show(WindowKind::SchematicEditor);
        }
    }

    fn handle_numerical_format(&mut self, message: crate::numerical_format::Message) {
        self.numerical_format.update(message);
        if self.numerical_format.take_close_requested() {
            self.dock.close_window(WindowKind::NumericalFormat);
        }
    }

    fn handle_select_tina_folder(&mut self, message: crate::select_tina_folder::Message) {
        let _ = self.select_tina_folder.update(message);
        if self.select_tina_folder.take_close_requested() {
            self.dock.close_window(WindowKind::SelectTinaFolder);
        }
    }

    fn handle_window_group_one(&mut self, message: Message) {
        match message {
            Message::AcMultisineAnalysis(message) => self.ac_multisine_analysis.update(message),
            Message::AnalysisModeSelection(message) => self.analysis_mode_selection.update(message),
            Message::AnalysisOptions(message) => _ = self.analysis_options.update(message),
            Message::AnalysisParameters(message) => self.analysis_parameters.update(message),
            Message::AnalysisResults(message) => self.analysis_results.update(message),
            Message::BatchSimulation(message) => self.batch_simulation.update(message),
            Message::BillOfMaterials(message) => self.bill_of_materials.update(message),
            Message::BlockWizard(message) => self.block_wizard.update(message),
            Message::ComponentBarEditor(message) => self.component_bar_editor.update(message),
            Message::Converters(message) => self.converters.update(message),
            Message::DesignTool(message) => self.design_tool.update(message),
            Message::DigitalSignalGenerator(message) => {
                _ = self.digital_signal_generator.update(message);
            }
            _ => {}
        }
    }

    fn handle_window_group_two(&mut self, message: Message) {
        match message {
            Message::DrawingPreferences(message) => self.drawing_preferences.update(message),
            Message::EquationEditor(message) => self.equation_editor.update(message),
            Message::ExamManager(message) => self.exam_manager.update(message),
            Message::FilterDesign(message) => {
                self.filter_design.update(message);
            }
            Message::FindComponent(message) => self.find_component.update(message),
            Message::FlowchartEditor(message) => self.flowchart_editor.update(message),
            Message::FootprintNameEditor(message) => self.footprint_name_editor.update(message),
            Message::FourierSeries(message) => self.fourier_series.update(message),
            Message::FrequencySpectrum(message) => self.frequency_spectrum.update(message),
            Message::FunctionGenerator(message) => self.function_generator.update(message),
            Message::InsertText(message) => self.insert_text.update(message),
            Message::InteractiveMode(message) => self.interactive_mode.update(message),
            _ => {}
        }
    }

    fn handle_window_group_three(&mut self, message: Message) {
        match message {
            Message::Interpreter(message) => self.interpreter.update(message),
            Message::LogicAnalyzer(message) => self.logic_analyzer.update(message),
            Message::LogicDesign(message) => self.logic_design.update(message),
            Message::MacroWizard(message) => self.macro_wizard.update(message),
            Message::MapFaultToHardware(message) => self.map_fault_to_hardware.update(message),
            Message::Multimeter(message) => self.multimeter.update(message),
            Message::NetworkAnalyzer(message) => self.network_analyzer.update(message),
            Message::Oscilloscope(message) => self.oscilloscope.update(message),
            Message::PcbComponentWizard(message) => self.pcb_component_wizard.update(message),
            Message::PcbDesign(message) => self.pcb_design.update(message),
            Message::PcbViewer(message) => self.pcb_viewer.update(message),
            Message::ProtectCircuit(message) => self.protect_circuit.update(message),
            _ => {}
        }
    }

    fn handle_window_group_four(&mut self, message: Message) {
        match message {
            Message::PythonShell(message) => _ = self.python_shell.update(&message),
            Message::SchematicReconciliation(message) => {
                self.schematic_reconciliation.update(message);
            }
            Message::SchematicSymbolEditor(message) => {
                self.schematic_symbol_editor.update(message);
            }
            Message::SerialMonitor(message) => self.serial_monitor.update(message),
            Message::SignalAnalyzer(message) => self.signal_analyzer.update(message),
            Message::SpectrumAnalyzer(message) => self.spectrum_analyzer.update(message),
            Message::SpiceCommandEditor(message) => self.spice_command_editor.update(message),
            Message::SpiceExport(message) => _ = self.spice_export.update(message),
            Message::SymbolTable(message) => self.symbol_table.update(message),
            Message::TestAndMeasurementOptions(message) => {
                self.test_and_measurement_options.update(message);
            }
            Message::TransientAnalysis(message) => self.handle_transient_analysis(message),
            Message::XyRecorder(message) => self.xy_recorder.update(&message),
            _ => {}
        }
    }

    fn handle_transient_analysis(&mut self, message: crate::transient_analysis::Message) {
        use crate::transient_analysis::Message;

        match message {
            Message::Accepted => {
                self.stop_interactive();
                self.transient_analysis.update(Message::Accepted);
                match self.transient_analysis.asking() {
                    Ok(asking) => {
                        if self.schematic_editor.run_asked(asking) {
                            self.transient_settings = self.transient_analysis.clone();
                            self.dock.close_window(WindowKind::TransientAnalysis);
                            self.show_any_new_run();
                        } else {
                            let error = self
                                .schematic_editor
                                .said()
                                .unwrap_or("The analysis failed")
                                .to_owned();
                            self.transient_analysis.set_error(error);
                        }
                    }
                    Err(error) => {
                        self.schematic_editor.say(&error);
                        self.transient_analysis.set_error(error);
                    }
                }
            }
            Message::Cancelled => {
                self.transient_analysis = self.transient_settings.clone();
                self.dock.close_window(WindowKind::TransientAnalysis);
            }
            Message::HelpRequested => self
                .schematic_editor
                .update(schematic_editor::Message::MenuCommand("Contents")),
            other => self.transient_analysis.update(other),
        }
    }

    fn handle_dc_transfer(&mut self, message: crate::dc_transfer_analysis::Message) {
        use crate::dc_transfer_analysis::Message;

        match message {
            Message::Accepted => {
                self.stop_interactive();
                self.dc_transfer_analysis.update(Message::Accepted);
                self.dc_transfer_analysis
                    .refresh_sources(self.schematic_editor.sources());
                match self.dc_transfer_analysis.asking() {
                    Ok(asking) => {
                        if self.schematic_editor.run_dc_transfer(asking) {
                            self.dc_transfer_settings = self.dc_transfer_analysis.clone();
                            self.dock.close_window(WindowKind::DcTransferAnalysis);
                            self.show_any_new_run();
                        } else {
                            let error = self
                                .schematic_editor
                                .said()
                                .unwrap_or("The analysis failed")
                                .to_owned();
                            self.dc_transfer_analysis.set_error(error);
                        }
                    }
                    Err(error) => {
                        self.schematic_editor.say(&error);
                        self.dc_transfer_analysis.set_error(error);
                    }
                }
            }
            Message::Cancelled => {
                self.dc_transfer_analysis = self.dc_transfer_settings.clone();
                self.dock.close_window(WindowKind::DcTransferAnalysis);
            }
            Message::HelpRequested => self
                .schematic_editor
                .update(schematic_editor::Message::MenuCommand("Contents")),
            other => self.dc_transfer_analysis.update(other),
        }
    }

    /// The window the menus and the title bar act on.
    #[must_use]
    pub(crate) fn active_window(&self) -> WindowKind {
        self.dock.focused_kind()
    }

    pub(crate) fn view(&self) -> Element<'_, Message> {
        debug_assert!(WindowKind::ALL.contains(&self.active_window()));

        if let Some(trace) = self.active_window().trace() {
            // Every window is built from a form; only a window the original
            // will open has a photograph as well.
            debug_assert!(!trace.form_resource.is_empty());
            debug_assert!(
                trace
                    .original_function
                    .is_none_or(|address| !address.is_empty())
            );
        }

        let focused = self.dock.focused();
        let grid = pane_grid(self.dock.panes(), |pane, group, _is_maximized| {
            let showing = group.showing().unwrap_or(WindowKind::SchematicEditor);
            pane_grid::Content::new(self.content_for(showing))
                .title_bar(pane_grid::TitleBar::new(self.tabs_of(pane, group)).padding(0))
        })
        .spacing(4)
        .on_click(Message::DockFocused)
        .on_drag(Message::DockDragged)
        .on_resize(6, Message::DockResized);
        let _ = focused;

        container(grid)
            .padding(4)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    /// The tabs along the top of one region.
    ///
    /// The editor's tab has no close button: it is the one window the
    /// application is for, and closing it would leave nothing behind.
    fn tabs_of(&self, pane: pane_grid::Pane, group: &Group) -> Element<'_, Message> {
        let tokens = self.theme.tokens;
        let has_the_keyboard = pane == self.dock.focused();

        let mut strip = row![].spacing(2).align_y(Alignment::Center);
        for (at, kind) in group.tabs().iter().enumerate() {
            let showing = at == group.active();
            let lit = showing && has_the_keyboard;
            strip = strip.push(
                button(text(kind.title().to_owned()).size(12))
                    .padding([3, 10])
                    .on_press(Message::DockTabSelected(pane, at))
                    .style(move |theme, status| {
                        chrome::category_button_style(tokens, lit, theme, status)
                    }),
            );
            if *kind != WindowKind::SchematicEditor {
                strip = strip.push(
                    button(text("\u{00D7}").size(12))
                        .padding([3, 6])
                        .on_press(Message::DockTabClosed(pane, at))
                        .style(move |theme, status| {
                            chrome::toolbar_button_style(tokens, theme, status)
                        }),
                );
            }
        }

        container(strip.push(horizontal_space()))
            .padding([2, 4])
            .width(Length::Fill)
            .style(move |iced_theme| chrome::toolbar_style(tokens, iced_theme))
            .into()
    }

    /// The circuits and their parts, as the Component Explorer shows them.
    ///
    /// One line per open circuit and one under it per part. The explorer
    /// holds no circuit of its own - the editor does - so the tree is built
    /// here and handed over.
    fn circuit_tree(&self) -> Vec<crate::component_explorer::Row> {
        use crate::component_explorer::{Row, TreeNodeId};
        use crate::schematic_editor::navigation::object_of;

        let mut rows = Vec::new();
        let mut next = 0_u64;
        for (page, circuit) in self.schematic_editor.circuits().iter().enumerate() {
            let parent = TreeNodeId(next);
            next += 1;
            rows.push(Row::circuit(parent, circuit.name().to_owned()));

            for part in circuit.sheet().document().parts() {
                let id = TreeNodeId(next);
                next += 1;
                rows.push(Row::part(
                    id,
                    parent,
                    object_of(page, part.id, part.at),
                    format!("{} ({})", part.label, part.kind),
                ));
            }
        }
        rows
    }

    fn content_for(&self, kind: WindowKind) -> Element<'_, Message> {
        match kind {
            WindowKind::SchematicEditor
            | WindowKind::AboutTina
            | WindowKind::AcMultisineAnalysis
            | WindowKind::AnalysisModeSelection
            | WindowKind::AnalysisOptions
            | WindowKind::AnalysisParameters
            | WindowKind::AnalysisResults
            | WindowKind::BatchSimulation
            | WindowKind::BillOfMaterials
            | WindowKind::BlockWizard
            | WindowKind::ComponentBarEditor
            | WindowKind::ComponentExplorer => self.content_group_one(kind),
            WindowKind::Converters
            | WindowKind::DcTransferAnalysis
            | WindowKind::DesignTool
            | WindowKind::DigitalSignalGenerator
            | WindowKind::DrawingPreferences
            | WindowKind::EquationEditor
            | WindowKind::ExamManager
            | WindowKind::FilterDesign
            | WindowKind::FindComponent
            | WindowKind::FlowchartEditor
            | WindowKind::FootprintNameEditor
            | WindowKind::GlobalParameterEditor
            | WindowKind::FourierSeries => self.content_group_two(kind),
            WindowKind::FrequencySpectrum
            | WindowKind::FunctionGenerator
            | WindowKind::InsertText
            | WindowKind::InteractiveMode
            | WindowKind::Interpreter
            | WindowKind::LogicAnalyzer
            | WindowKind::LogicDesign
            | WindowKind::LtspiceImport
            | WindowKind::MacroProperties
            | WindowKind::MacroWizard
            | WindowKind::MapFaultToHardware
            | WindowKind::Multimeter => self.content_group_three(kind),
            WindowKind::NetlistEditor
            | WindowKind::NetworkAnalyzer
            | WindowKind::NumericalFormat
            | WindowKind::Oscilloscope
            | WindowKind::PcbComponentWizard
            | WindowKind::PcbDesign
            | WindowKind::PcbViewer
            | WindowKind::ProtectCircuit
            | WindowKind::PythonShell
            | WindowKind::SchematicReconciliation
            | WindowKind::SchematicSymbolEditor
            | WindowKind::SelectTinaFolder => self.content_group_four(kind),
            WindowKind::SerialMonitor
            | WindowKind::SignalAnalyzer
            | WindowKind::SpectrumAnalyzer
            | WindowKind::SpiceCommandEditor
            | WindowKind::SpiceExport
            | WindowKind::SymbolTable
            | WindowKind::TestAndMeasurementOptions
            | WindowKind::TransientAnalysis
            | WindowKind::XyRecorder => self.content_group_five(kind),
        }
    }

    fn content_group_one(&self, kind: WindowKind) -> Element<'_, Message> {
        match kind {
            WindowKind::SchematicEditor => self
                .schematic_editor
                .view(&self.theme)
                .map(Message::SchematicEditor),
            WindowKind::AboutTina => self.about_box.view().map(Message::AboutTina),
            WindowKind::AcMultisineAnalysis => self
                .ac_multisine_analysis
                .view()
                .map(Message::AcMultisineAnalysis),
            WindowKind::AnalysisModeSelection => self
                .analysis_mode_selection
                .view()
                .map(Message::AnalysisModeSelection),
            WindowKind::AnalysisOptions => {
                self.analysis_options.view().map(Message::AnalysisOptions)
            }
            WindowKind::AnalysisParameters => self
                .analysis_parameters
                .view()
                .map(Message::AnalysisParameters),
            WindowKind::AnalysisResults => {
                self.analysis_results.view().map(Message::AnalysisResults)
            }
            WindowKind::BatchSimulation => {
                self.batch_simulation.view().map(Message::BatchSimulation)
            }
            WindowKind::BillOfMaterials => {
                self.bill_of_materials.view().map(Message::BillOfMaterials)
            }
            WindowKind::BlockWizard => self.block_wizard.view().map(Message::BlockWizard),
            WindowKind::ComponentBarEditor => self
                .component_bar_editor
                .view()
                .map(Message::ComponentBarEditor),
            WindowKind::ComponentExplorer => self
                .component_explorer
                .view(&self.circuit_tree())
                .map(Message::ComponentExplorer),
            _ => unreachable!("window is not in content group one"),
        }
    }

    fn content_group_two(&self, kind: WindowKind) -> Element<'_, Message> {
        match kind {
            WindowKind::Converters => self.converters.view().map(Message::Converters),
            WindowKind::DcTransferAnalysis => self
                .dc_transfer_analysis
                .view()
                .map(Message::DcTransferAnalysis),
            WindowKind::DesignTool => self.design_tool.view().map(Message::DesignTool),
            WindowKind::DigitalSignalGenerator => self
                .digital_signal_generator
                .view()
                .map(Message::DigitalSignalGenerator),
            WindowKind::DrawingPreferences => self
                .drawing_preferences
                .view()
                .map(Message::DrawingPreferences),
            WindowKind::EquationEditor => self.equation_editor.view().map(Message::EquationEditor),
            WindowKind::ExamManager => self.exam_manager.view().map(Message::ExamManager),
            WindowKind::FilterDesign => self.filter_design.view().map(Message::FilterDesign),
            WindowKind::FindComponent => self.find_component.view().map(Message::FindComponent),
            WindowKind::FlowchartEditor => {
                self.flowchart_editor.view().map(Message::FlowchartEditor)
            }
            WindowKind::FootprintNameEditor => self
                .footprint_name_editor
                .view()
                .map(Message::FootprintNameEditor),
            WindowKind::GlobalParameterEditor => self
                .global_parameter_editor
                .view()
                .map(Message::GlobalParameterEditor),
            WindowKind::FourierSeries => self.fourier_series.view().map(Message::FourierSeries),
            _ => unreachable!("window is not in content group two"),
        }
    }

    fn content_group_three(&self, kind: WindowKind) -> Element<'_, Message> {
        match kind {
            WindowKind::FrequencySpectrum => self
                .frequency_spectrum
                .view()
                .map(Message::FrequencySpectrum),
            WindowKind::FunctionGenerator => self
                .function_generator
                .view()
                .map(Message::FunctionGenerator),
            WindowKind::InsertText => self.insert_text.view().map(Message::InsertText),
            WindowKind::InteractiveMode => {
                self.interactive_mode.view().map(Message::InteractiveMode)
            }
            WindowKind::Interpreter => self.interpreter.view().map(Message::Interpreter),
            WindowKind::LogicAnalyzer => self.logic_analyzer.view().map(Message::LogicAnalyzer),
            WindowKind::LogicDesign => self.logic_design.view().map(Message::LogicDesign),
            WindowKind::LtspiceImport => self.ltspice_import.view().map(Message::LtspiceImport),
            WindowKind::MacroProperties => {
                self.macro_properties.view().map(Message::MacroProperties)
            }
            WindowKind::MacroWizard => self.macro_wizard.view().map(Message::MacroWizard),
            WindowKind::MapFaultToHardware => self
                .map_fault_to_hardware
                .view()
                .map(Message::MapFaultToHardware),
            WindowKind::Multimeter => self.multimeter.view().map(Message::Multimeter),
            _ => unreachable!("window is not in content group three"),
        }
    }

    fn content_group_four(&self, kind: WindowKind) -> Element<'_, Message> {
        match kind {
            WindowKind::NetlistEditor => self.netlist_editor.view().map(Message::NetlistEditor),
            WindowKind::NetworkAnalyzer => {
                self.network_analyzer.view().map(Message::NetworkAnalyzer)
            }
            WindowKind::NumericalFormat => {
                self.numerical_format.view().map(Message::NumericalFormat)
            }
            WindowKind::Oscilloscope => self.oscilloscope.view().map(Message::Oscilloscope),
            WindowKind::PcbComponentWizard => self
                .pcb_component_wizard
                .view()
                .map(Message::PcbComponentWizard),
            WindowKind::PcbDesign => self.pcb_design.view().map(Message::PcbDesign),
            WindowKind::PcbViewer => self.pcb_viewer.view().map(Message::PcbViewer),
            WindowKind::ProtectCircuit => self.protect_circuit.view().map(Message::ProtectCircuit),
            WindowKind::PythonShell => self.python_shell.view().map(Message::PythonShell),
            WindowKind::SchematicReconciliation => self
                .schematic_reconciliation
                .view()
                .map(Message::SchematicReconciliation),
            WindowKind::SchematicSymbolEditor => self
                .schematic_symbol_editor
                .view()
                .map(Message::SchematicSymbolEditor),
            WindowKind::SelectTinaFolder => self
                .select_tina_folder
                .view()
                .map(Message::SelectTinaFolder),
            _ => unreachable!("window is not in content group four"),
        }
    }

    fn content_group_five(&self, kind: WindowKind) -> Element<'_, Message> {
        match kind {
            WindowKind::SerialMonitor => self.serial_monitor.view().map(Message::SerialMonitor),
            WindowKind::SignalAnalyzer => self.signal_analyzer.view().map(Message::SignalAnalyzer),
            WindowKind::SpectrumAnalyzer => {
                self.spectrum_analyzer.view().map(Message::SpectrumAnalyzer)
            }
            WindowKind::SpiceCommandEditor => self
                .spice_command_editor
                .view()
                .map(Message::SpiceCommandEditor),
            WindowKind::SpiceExport => self.spice_export.view().map(Message::SpiceExport),
            WindowKind::SymbolTable => self.symbol_table.view().map(Message::SymbolTable),
            WindowKind::TestAndMeasurementOptions => self
                .test_and_measurement_options
                .view()
                .map(Message::TestAndMeasurementOptions),
            WindowKind::TransientAnalysis => self
                .transient_analysis
                .view()
                .map(Message::TransientAnalysis),
            WindowKind::XyRecorder => self.xy_recorder.view().map(Message::XyRecorder),
            _ => unreachable!("window is not in content group five"),
        }
    }
}

#[cfg(test)]
#[path = "application_tests.rs"]
mod application_tests;
