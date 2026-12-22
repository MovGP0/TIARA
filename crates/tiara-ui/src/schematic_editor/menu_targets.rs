//! Which window a Schematic Editor menu command opens.
//!
//! The original opens a separate window for each of these; this shell shows one
//! window at a time, so choosing the command changes which one is shown. Only
//! commands whose window exists here are listed — the rest are recorded by the
//! status bar and do nothing yet, which is the honest state of them.
//!
//! Commands are matched on the name the resource gives them, not the caption:
//! the instrument menus carry the same caption twice, once for the submenu that
//! offers simulated and real-time and once for the command itself.

use crate::window_catalog::WindowKind;

const WINDOW_TARGETS: &[(&str, WindowKind)] = &[
    // File
    ("ListofMaterials1", WindowKind::BillOfMaterials),
    ("ConvertersMnu", WindowKind::Converters),
    ("ExportNetlist", WindowKind::SpiceExport),
    ("ImportUserLibs", WindowKind::SelectTinaFolder),
    // View
    //
    // `mnFaultManager` is not here on purpose: the Exam Manager is a panel
    // inside the editor rather than a window, so the editor shows and
    // hides it in place. Choosing it on the running original raises no
    // window at all.
    ("mnEditorOptions", WindowKind::DrawingPreferences),
    // Interactive
    //
    // The window is the options dialog, which `Interactive > Options...`
    // opens. `Start` runs the simulation rather than showing anything, so
    // it no longer claims this window.
    ("mnIntOptions", WindowKind::InteractiveMode),
    // Test and measurement: the instrument itself, and both of the
    // simulated and real-time entries its submenu offers.
    ("FunctionGenerator", WindowKind::FunctionGenerator),
    ("mnFGVirtual", WindowKind::FunctionGenerator),
    ("mnFGReal", WindowKind::FunctionGenerator),
    ("Voltmeter", WindowKind::Multimeter),
    ("mnDMMVirtual", WindowKind::Multimeter),
    ("mnDMMReal", WindowKind::Multimeter),
    ("XYRecorder", WindowKind::XyRecorder),
    ("mnXYRecVirtual", WindowKind::XyRecorder),
    ("mnXYRecReal", WindowKind::XyRecorder),
    ("Oscilloscope", WindowKind::Oscilloscope),
    ("mnSCPVirtual", WindowKind::Oscilloscope),
    ("mnSCPReal", WindowKind::Oscilloscope),
    ("SignalAnalyzer", WindowKind::SignalAnalyzer),
    ("mnSAVirtual", WindowKind::SignalAnalyzer),
    ("mnSAReal", WindowKind::SignalAnalyzer),
    ("SpectrumAnalyzer", WindowKind::SpectrumAnalyzer),
    ("mnSPAVirtual", WindowKind::SpectrumAnalyzer),
    ("mnSPAReal", WindowKind::SpectrumAnalyzer),
    ("NetworkAnalyzer", WindowKind::NetworkAnalyzer),
    ("Virtual1", WindowKind::NetworkAnalyzer),
    ("Real1", WindowKind::NetworkAnalyzer),
    ("LogicAnalyzer", WindowKind::LogicAnalyzer),
    ("mnLAVirtual", WindowKind::LogicAnalyzer),
    ("mnLAReal", WindowKind::LogicAnalyzer),
    ("DigitalSignalGenerator", WindowKind::DigitalSignalGenerator),
    ("mnDSGVirtual", WindowKind::DigitalSignalGenerator),
    ("mnDSGReal", WindowKind::DigitalSignalGenerator),
    ("MeasOptions", WindowKind::TestAndMeasurementOptions),
    // Edit
    ("mnReconciliate", WindowKind::SchematicReconciliation),
    // Insert
    //
    // The Block Wizard hangs off `Insert > Block...`. It used to hang off
    // `mnCreateMacroBox`, which the resource hides and leaves without a
    // handler, so it could never have been reached.
    ("mnBlock", WindowKind::BlockWizard),
    // Analysis
    ("DCTransferCharacteristic", WindowKind::DcTransferAnalysis),
    ("AnalOptions", WindowKind::AnalysisOptions),
    ("mnBatchSimulation", WindowKind::BatchSimulation),
    ("mnSpiceCommands", WindowKind::SpiceCommandEditor),
    // Tools
    ("mnAnalysisResults", WindowKind::AnalysisResults),
    ("mnPythonShell", WindowKind::PythonShell),
    // `mnSymbolicResults` is `Tools > Equation Editor`; working the DC
    // result out symbolically shows it in the same window.
    ("mnSymbolicResults", WindowKind::EquationEditor),
    ("SymbolicDCResult1", WindowKind::EquationEditor),
    ("mnInterpreter", WindowKind::Interpreter),
    ("LogicConverter1", WindowKind::LogicDesign),
    ("FilterDesign1", WindowKind::FilterDesign),
    ("mnFilterDesignNew", WindowKind::FilterDesign),
    ("mnFlowchartEditor", WindowKind::FlowchartEditor),
    ("mnUARTTerminalWindow", WindowKind::SerialMonitor),
    ("FindComponent", WindowKind::FindComponent),
    ("mnDesignTool", WindowKind::DesignTool),
    ("mnPCBWizard", WindowKind::PcbDesign),
    ("mnPCBOnlyCompWizard", WindowKind::PcbComponentWizard),
    ("mnCompReport", WindowKind::FootprintNameEditor),
    ("mnProtect", WindowKind::ProtectCircuit),
    ("mnUnProtect", WindowKind::ProtectCircuit),
    // Help
    ("About", WindowKind::AboutTina),
    ("Mode", WindowKind::AnalysisModeSelection),
    ("mnSetGlobalParameters", WindowKind::GlobalParameterEditor),
    ("mnLTSpiceImport", WindowKind::LtspiceImport),
    ("mnSPiceEditor", WindowKind::NetlistEditor),
    ("mnEditMacroProperties", WindowKind::MacroProperties),
    // `Edit > Symbol...` opens the symbol editor on what is selected.
    // It is the only command that names that window, and the window is
    // already here.
    ("mnEditSymbol", WindowKind::SchematicSymbolEditor),
    ("mnComponentExplorer", WindowKind::ComponentExplorer),
    ("mnComponentRackEditor", WindowKind::ComponentBarEditor),
    ("mnMacroManager", WindowKind::MacroWizard),
    ("Transient", WindowKind::TransientAnalysis),
    ("SetParameters", WindowKind::AnalysisParameters),
    ("FourierSeries", WindowKind::FourierSeries),
    ("FourierSpectrum", WindowKind::FrequencySpectrum),
    ("ACMultiSine", WindowKind::AcMultisineAnalysis),
    ("mnText", WindowKind::InsertText),
];

/// The window one menu command opens, if this shell has it.
#[must_use]
pub fn window_for(name: &str) -> Option<WindowKind> {
    WINDOW_TARGETS
        .iter()
        .find_map(|(command, window)| (*command == name).then_some(*window))
}

#[cfg(test)]
#[path = "menu_targets_tests.rs"]
mod menu_targets_tests;
