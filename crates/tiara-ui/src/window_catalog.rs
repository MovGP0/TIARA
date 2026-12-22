use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowTrace {
    /// A photograph of the window taken from the running original.
    ///
    /// Empty for a window the original will not open. Two of its commands
    /// are greyed in the only build there is - their handlers are stubs, see
    /// TIARA-rfa0uy5 - and a window that cannot be opened cannot be
    /// photographed. Those are built from the form instead, which is
    /// evidence of the same kind and rather more exact.
    pub screenshot: &'static str,
    /// The form the window was built from, which every one of them has.
    pub form_resource: &'static str,
    /// The address of the handler the original runs to make it.
    pub original_function: Option<&'static str>,
}

impl WindowTrace {
    /// Whether there is a photograph of this one.
    #[must_use]
    pub const fn has_a_picture(&self) -> bool {
        !self.screenshot.is_empty()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(usize)]
pub enum WindowKind {
    #[default]
    SchematicEditor,
    AboutTina,
    AcMultisineAnalysis,
    AnalysisModeSelection,
    AnalysisOptions,
    AnalysisParameters,
    AnalysisResults,
    BatchSimulation,
    BillOfMaterials,
    BlockWizard,
    ComponentBarEditor,
    ComponentExplorer,
    Converters,
    DcTransferAnalysis,
    DesignTool,
    DigitalSignalGenerator,
    DrawingPreferences,
    EquationEditor,
    ExamManager,
    FilterDesign,
    FindComponent,
    FlowchartEditor,
    FootprintNameEditor,
    GlobalParameterEditor,
    FourierSeries,
    FrequencySpectrum,
    FunctionGenerator,
    InsertText,
    InteractiveMode,
    Interpreter,
    LogicAnalyzer,
    LogicDesign,
    LtspiceImport,
    MacroProperties,
    MacroWizard,
    MapFaultToHardware,
    Multimeter,
    NetlistEditor,
    NetworkAnalyzer,
    NumericalFormat,
    Oscilloscope,
    PcbComponentWizard,
    PcbDesign,
    PcbViewer,
    ProtectCircuit,
    PythonShell,
    SchematicReconciliation,
    SchematicSymbolEditor,
    SelectTinaFolder,
    SerialMonitor,
    SignalAnalyzer,
    SpectrumAnalyzer,
    SpiceCommandEditor,
    SpiceExport,
    SymbolTable,
    TestAndMeasurementOptions,
    TransientAnalysis,
    XyRecorder,
}

macro_rules! trace {
    ($module:ident) => {
        Some(trace_for(
            crate::$module::SCREENSHOT,
            crate::$module::FORM_RESOURCE,
            crate::$module::ORIGINAL_FUNCTION,
        ))
    };
}

const WINDOW_TITLES: [&str; 58] = [
    "Schematic Editor",
    crate::about_box::TITLE,
    crate::ac_multisine_analysis::TITLE,
    crate::analysis_mode_selection::TITLE,
    crate::analysis_options::TITLE,
    crate::analysis_parameters::TITLE,
    crate::analysis_results::TITLE,
    crate::batch_simulation::TITLE,
    crate::bill_of_materials::TITLE,
    crate::block_wizard::TITLE,
    crate::component_bar_editor::TITLE,
    crate::component_explorer::TITLE,
    crate::converters::TITLE,
    crate::dc_transfer_analysis::TITLE,
    crate::design_tool::TITLE,
    crate::digital_signal_generator::TITLE,
    crate::drawing_preferences::TITLE,
    crate::equation_editor::TITLE,
    crate::exam_manager::TITLE,
    crate::filter_design::TITLE,
    crate::find_component::TITLE,
    crate::flowchart_editor::TITLE,
    crate::footprint_name_editor::TITLE,
    crate::global_parameter_editor::TITLE,
    crate::fourier_series::TITLE,
    crate::frequency_spectrum::TITLE,
    crate::function_generator::TITLE,
    crate::insert_text::TITLE,
    crate::interactive_mode::TITLE,
    crate::interpreter::TITLE,
    crate::logic_analyzer::TITLE,
    crate::logic_design::TITLE,
    crate::ltspice_import::TITLE,
    crate::macro_properties::TITLE,
    crate::macro_wizard::TITLE,
    crate::map_fault_to_hardware::TITLE,
    crate::multimeter::TITLE,
    crate::netlist_editor::TITLE,
    crate::network_analyzer::TITLE,
    crate::numerical_format::TITLE,
    crate::oscilloscope::TITLE,
    crate::pcb_component_wizard::TITLE,
    crate::pcb_design::TITLE,
    crate::pcb_viewer::TITLE,
    crate::protect_circuit::TITLE,
    crate::python_shell::TITLE,
    crate::schematic_reconciliation::TITLE,
    crate::schematic_symbol_editor::TITLE,
    crate::select_tina_folder::TITLE,
    crate::serial_monitor::TITLE,
    crate::signal_analyzer::TITLE,
    crate::spectrum_analyzer::TITLE,
    crate::spice_command_editor::TITLE,
    crate::spice_export::TITLE,
    crate::symbol_table::TITLE,
    crate::test_and_measurement_options::TITLE,
    crate::transient_analysis::TITLE,
    crate::xy_recorder::TITLE,
];

const WINDOW_TRACES: [Option<WindowTrace>; 58] = [
    None,
    trace!(about_box),
    trace!(ac_multisine_analysis),
    trace!(analysis_mode_selection),
    trace!(analysis_options),
    trace!(analysis_parameters),
    trace!(analysis_results),
    trace!(batch_simulation),
    trace!(bill_of_materials),
    trace!(block_wizard),
    trace!(component_bar_editor),
    trace!(component_explorer),
    trace!(converters),
    trace!(dc_transfer_analysis),
    trace!(design_tool),
    trace!(digital_signal_generator),
    trace!(drawing_preferences),
    trace!(equation_editor),
    trace!(exam_manager),
    trace!(filter_design),
    trace!(find_component),
    trace!(flowchart_editor),
    trace!(footprint_name_editor),
    trace!(global_parameter_editor),
    trace!(fourier_series),
    trace!(frequency_spectrum),
    trace!(function_generator),
    trace!(insert_text),
    trace!(interactive_mode),
    trace!(interpreter),
    trace!(logic_analyzer),
    trace!(logic_design),
    trace!(ltspice_import),
    trace!(macro_properties),
    trace!(macro_wizard),
    trace!(map_fault_to_hardware),
    trace!(multimeter),
    trace!(netlist_editor),
    trace!(network_analyzer),
    trace!(numerical_format),
    trace!(oscilloscope),
    trace!(pcb_component_wizard),
    trace!(pcb_design),
    trace!(pcb_viewer),
    trace!(protect_circuit),
    trace!(python_shell),
    trace!(schematic_reconciliation),
    trace!(schematic_symbol_editor),
    trace!(select_tina_folder),
    trace!(serial_monitor),
    trace!(signal_analyzer),
    trace!(spectrum_analyzer),
    trace!(spice_command_editor),
    trace!(spice_export),
    trace!(symbol_table),
    trace!(test_and_measurement_options),
    trace!(transient_analysis),
    trace!(xy_recorder),
];

impl WindowKind {
    pub const ALL: [Self; 58] = [
        Self::SchematicEditor,
        Self::AboutTina,
        Self::AcMultisineAnalysis,
        Self::AnalysisModeSelection,
        Self::AnalysisOptions,
        Self::AnalysisParameters,
        Self::AnalysisResults,
        Self::BatchSimulation,
        Self::BillOfMaterials,
        Self::BlockWizard,
        Self::ComponentBarEditor,
        Self::ComponentExplorer,
        Self::Converters,
        Self::DcTransferAnalysis,
        Self::DesignTool,
        Self::DigitalSignalGenerator,
        Self::DrawingPreferences,
        Self::EquationEditor,
        Self::ExamManager,
        Self::FilterDesign,
        Self::FindComponent,
        Self::FlowchartEditor,
        Self::FootprintNameEditor,
        Self::GlobalParameterEditor,
        Self::FourierSeries,
        Self::FrequencySpectrum,
        Self::FunctionGenerator,
        Self::InsertText,
        Self::InteractiveMode,
        Self::Interpreter,
        Self::LogicAnalyzer,
        Self::LogicDesign,
        Self::LtspiceImport,
        Self::MacroProperties,
        Self::MacroWizard,
        Self::MapFaultToHardware,
        Self::Multimeter,
        Self::NetlistEditor,
        Self::NetworkAnalyzer,
        Self::NumericalFormat,
        Self::Oscilloscope,
        Self::PcbComponentWizard,
        Self::PcbDesign,
        Self::PcbViewer,
        Self::ProtectCircuit,
        Self::PythonShell,
        Self::SchematicReconciliation,
        Self::SchematicSymbolEditor,
        Self::SelectTinaFolder,
        Self::SerialMonitor,
        Self::SignalAnalyzer,
        Self::SpectrumAnalyzer,
        Self::SpiceCommandEditor,
        Self::SpiceExport,
        Self::SymbolTable,
        Self::TestAndMeasurementOptions,
        Self::TransientAnalysis,
        Self::XyRecorder,
    ];

    pub const fn title(self) -> &'static str {
        WINDOW_TITLES[self as usize]
    }

    pub const fn trace(self) -> Option<WindowTrace> {
        WINDOW_TRACES[self as usize]
    }
}

const fn trace_for(
    screenshot: &'static str,
    form_resource: &'static str,
    original_function: Option<&'static str>,
) -> WindowTrace {
    WindowTrace {
        screenshot,
        form_resource,
        original_function,
    }
}

impl fmt::Display for WindowKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.title())
    }
}

#[cfg(test)]
#[path = "window_catalog_tests.rs"]
mod window_catalog_tests;
