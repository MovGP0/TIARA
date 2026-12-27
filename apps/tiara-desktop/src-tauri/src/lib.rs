//! UI adapter only. Documents, edits, native files and solving stay in tiara-core.

mod about;
#[cfg(test)]
mod symbol_fixture;
mod symbol_font;
pub use symbol_font::{SymbolFontResource, load_symbol_font};
#[cfg(feature = "desktop")]
mod native_printer_setup;
mod netlist_editor;
#[cfg(any(feature = "desktop", test))]
mod printer_setup;
pub use about::{ApplicationInfo, application_info};
pub use netlist_editor::{NetlistEditorAction, NetlistEditorInfo, NetlistEditorState};
mod analysis_mode;
mod analysis_options;
pub use analysis_mode::{AnalysisModeAction, AnalysisModeInfo, AnalysisModeState};
mod analysis_parameters;
pub use analysis_options::{
    AnalysisOptionsAction, AnalysisOptionsInfo, AnalysisOptionsReply, AnalysisOptionsState,
};
#[cfg(any(feature = "desktop", test))]
mod instrument_preferences;
mod interactive_options;
mod steady_state;
#[cfg(any(feature = "desktop", test))]
mod tina_import;
pub use analysis_parameters::{
    AnalysisParameterAction, AnalysisParametersInfo, AnalysisParametersState,
};
pub use interactive_options::{
    InteractiveOptionsAction, InteractiveOptionsInfo, InteractiveOptionsReply,
    InteractiveOptionsState,
};
pub use steady_state::{
    SteadyStateAction, SteadyStateDraft, SteadyStateInfo, SteadyStateReply, SteadyStateState,
};
mod editor_preferences;
pub use editor_preferences::{
    AnalysisSwitch, EditorPreferences, PageChange, PageInfo, SchematicEditorOptions,
};
mod drawing_preferences;
pub use drawing_preferences::{
    DrawingPreferencesAction, DrawingPreferencesInfo, DrawingPreferencesReply,
    DrawingPreferencesState,
};

mod editor;
pub use editor::FormattedNote;
pub use editor::LastComponentChoice;
pub use editor::NoiseDialog;
pub use editor::PictureProjection;
pub use editor::{
    AcOptimizationDraft, AcOptimizationInfo, AcOptimizationReport, CompletedAcOptimization,
    CompletedTemperatureOptimization, PreparedAcOptimization, PreparedTemperatureOptimization,
    TemperatureOptimizationDraft, TemperatureOptimizationInfo,
};
pub use editor::{
    Access, AnalysisRequest, AnalysisRun, AnalysisStatus, CompletedOptimization, CompletedSeries,
    CompletedSymbolic, ComponentProperties, DigitalNode, DigitalPage, DigitalReport, DocumentTab,
    Edit, Editor, FinderChoice, FinderInfo, FinderSelection, Format, LibraryReload,
    MaterialsReport, ModelPreview, NetName, OptimizationReport, OptimizationTarget, PartSymbol,
    PreparedAnalysis, PreparedClose, PreparedExportAnalyses, PreparedFileOpen,
    PreparedFinderExport, PreparedMacroExport, PreparedMaterialsExport, PreparedOptimization,
    PreparedSave, PreparedSeries, PreparedSpiceExport, PreparedSymbolic, PrintLayout,
    PrintMeasurement, PrintPreviewInfo, PulseDraft, PulseRow, ResultPageAction, ResultPageInfo,
    RulesOptions, RulesReport, RulesRow, SeriesCalculation, SeriesDialog, SeriesSettings,
    SeriesSource, Snapshot, SpiceExportInfo, SpiceExportOptions, SymbolicEquation, SymbolicReport,
    SymbolicRoot, SymbolicTerm, Workspace,
};
pub use editor::{
    ArchiveAxis, ArchiveDrawing, ArchiveFigureAction, ArchiveLabel, ArchiveLayout,
    ArchiveTextAction, ArchiveView, ArchivedResult, ComputedArchivePlot,
    EncodedComputedArchiveSave, PreparedComputedArchiveSave, PreparedResultArchive,
    PreparedResultArchiveSave, Tdr,
};
pub use editor::{BackAnnotationReply, PreparedBackAnnotation};
pub use editor::{
    BatchAnalysis, BatchDialog, BatchIssue, BatchReport, BatchSettings, PreparedBatch,
};
pub use editor::{CompletedInteractive, InteractiveJob, InteractiveStatus};
pub use editor::{CompletedSpectrum, PreparedSpectrum, SpectrumDialog, SpectrumSettings};
pub use editor::{CompletedSpiceExecution, PreparedSpiceExecution, SpiceExecutionReport};
pub use editor::{
    ConverterAction, ConverterContext, ConverterFilters, ConverterInfo, ConverterJob,
    ConverterReply, ConverterTask, PreparedConverterFiles, PreparedConverterSearch,
};
pub use editor::{ExplorerAction, ExplorerInfo, ExplorerReply, ExplorerRow};
pub use editor::{
    GlobalParameterAction, GlobalParameterInfo, GlobalParameterReply, ParameterDraftRow,
};
pub use editor::{
    ImpedanceJob, ImpedanceReadings, ImpedanceReply, InstrumentChannel, InstrumentMode,
    InstrumentPort, InstrumentSession, InstrumentSetup, PreparedInstruments, Terminal,
};
pub use editor::{
    LtspiceImportAction, LtspiceImportInfo, LtspiceImportReply, PreparedLtspiceBrowse,
    PreparedLtspiceImport,
};
pub use editor::{NodalProbeTarget, NodalVoltageReading};
pub use editor::{SpiceCommandAction, SpiceCommandInfo};
pub use editor::{TextInsertionAction, TextInsertionInfo};
#[cfg(feature = "desktop")]
mod help;
mod result_axis;
#[cfg(any(feature = "desktop", test))]
mod result_image;
mod result_presentation;
#[cfg(any(feature = "desktop", test))]
mod websites;
pub use result_axis::{AxisFont, AxisPresentation};
mod result_text;
pub use result_presentation::{
    CurvePresentation, DefaultChange, DrawingKind, DrawingPen, ResultDefaults, ResultPreferences,
};
pub use result_text::ResultTextDraft;
mod library;
pub use library::{CataloguePage, CatalogueQuery, ComponentLibrary, LibrarySnapshot};

#[cfg(feature = "desktop")]
mod desktop;

#[cfg(feature = "desktop")]
pub use desktop::run;
