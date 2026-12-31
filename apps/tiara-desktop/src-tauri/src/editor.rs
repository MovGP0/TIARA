#![expect(
    clippy::empty_enums,
    reason = "Serde generates empty field enums for fieldless command objects"
)]

use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};
use tiara_circuit::schematic_document::virtual_connections::{
    ConnectionEnd, LabelStatus, VirtualLink,
};
use tiara_circuit::schematic_document::{
    Arrange, Document, FootprintChange, FootprintRow, Id, Note, NoteKind, Part, Pin, Point,
    Rotation, Shape, ShapeKind, Sheet, Wire, WireKind,
};
use tiara_core::{dc_solver, macro_file, schematic_file, spice_netlist};
use tiara_simulation::analysis_request::AnalysisSettings;

static NEXT_DOCUMENT: AtomicU64 = AtomicU64::new(1);

#[cfg(any(feature = "desktop", test))]
pub mod design_tool;
mod groups;
#[cfg(feature = "desktop")]
pub mod interpreter_values;
#[cfg(test)]
#[path = "../../../../tests/fixtures/measurements/symbols.rs"]
mod measurement_symbols;
mod movement;
mod routing;
mod symbols;
#[cfg(feature = "desktop")]
pub use routing::RoutePreview;
pub use symbols::PartSymbol;
mod analysis;
mod batch_simulation;
mod noise_analysis;
pub use batch_simulation::{
    BatchAnalysis, BatchDialog, BatchIssue, BatchReport, BatchSettings, PreparedBatch,
};
pub use noise_analysis::NoiseDialog;
mod digital;
#[cfg(feature = "desktop")]
pub mod serial_monitor;
#[cfg(test)]
mod tsm_digital_tests;
pub use digital::{DigitalNode, DigitalPage, DigitalReport};
mod net_names;
pub use net_names::NetName;
mod back_annotation;
mod context;
#[cfg(feature = "desktop")]
pub mod exam_manager;
#[cfg(feature = "desktop")]
pub mod lesson;
#[cfg(feature = "desktop")]
pub mod mcu;
mod nodal_probe;
mod phasor_diagram;
pub use nodal_probe::{NodalProbeTarget, NodalVoltageReading};
mod formatted_text;
mod global_parameters;
pub use formatted_text::FormattedNote;
#[cfg(feature = "desktop")]
pub use formatted_text::links::{AnalysisLink, SchematicLink};
mod insert_text;
pub use back_annotation::{BackAnnotationReply, PreparedBackAnnotation};
#[cfg(feature = "desktop")]
pub use back_annotation::{
    EXTENSION as BACK_ANNOTATION_EXTENSION, FILTER_NAME as BACK_ANNOTATION_FILTER,
};
pub use global_parameters::{
    GlobalParameterAction, GlobalParameterInfo, GlobalParameterReply, ParameterDraftRow,
};
#[cfg(feature = "desktop")]
pub use insert_text::EquationFileDialog;
pub use insert_text::{TextInsertionAction, TextInsertionInfo};
mod finder;
mod last_component;
pub use finder::{FinderChoice, FinderInfo, FinderSelection, PreparedFinderExport};
pub use last_component::LastComponentChoice;
#[cfg(feature = "desktop")]
pub mod fpga;
mod instruments;
#[cfg(feature = "desktop")]
pub mod measurement_options;
#[cfg(feature = "desktop")]
pub use instruments::ipc as instrument_ipc;
#[cfg(feature = "desktop")]
pub mod analysis_workers;
mod workspace;
pub use instruments::{
    ImpedanceJob, ImpedanceReadings, ImpedanceReply, InstrumentChannel, InstrumentMode,
    InstrumentPort, InstrumentSession, InstrumentSetup, PreparedInstruments, Terminal,
};
#[cfg(feature = "desktop")]
pub use workspace::BoardSource;
pub use workspace::{
    CompletedInteractive, ConverterAction, ConverterContext, ConverterFilters, ConverterInfo,
    ConverterJob, ConverterReply, ConverterTask, DocumentTab, ExplorerAction, ExplorerInfo,
    ExplorerReply, ExplorerRow, InteractiveJob, InteractiveStatus, LibraryReload,
    LtspiceImportAction, LtspiceImportInfo, LtspiceImportReply, PreparedClose,
    PreparedConverterFiles, PreparedConverterSearch, PreparedLtspiceBrowse, PreparedLtspiceImport,
    PreparedSave, Workspace,
};
mod file_open;
pub use file_open::PreparedFileOpen;
#[cfg(feature = "desktop")]
pub use file_open::examples_folder;
mod fourier;
mod macro_export;
#[cfg(any(feature = "desktop", test))]
mod macro_placement;
#[cfg(feature = "desktop")]
pub mod macro_wizard;
mod materials;
#[cfg(feature = "desktop")]
mod tina_export;
pub use materials::{MaterialsReport, PreparedMaterialsExport};
mod optimization;
mod output_path;
#[cfg(feature = "desktop")]
pub use output_path::same_destination;
pub mod post_processor;
#[cfg(feature = "desktop")]
pub use result_archive::csd::export as export_csd;
mod printing;
mod spice_export;
pub use spice_export::{PreparedSpiceExport, SpiceExportInfo, SpiceExportOptions};
mod properties;
#[cfg(feature = "desktop")]
pub mod reconciliation;
mod result_audio;
pub use printing::{PrintLayout, PrintMeasurement, PrintPreviewInfo};
mod rules;
#[cfg(feature = "desktop")]
pub mod schematic_image;
#[cfg(any(feature = "desktop", test))]
mod schematic_paste;
mod schematic_pictures;
mod title_blocks;
#[cfg(feature = "desktop")]
pub use title_blocks::Draft as TitleDraft;
mod scopes;
pub use schematic_pictures::PictureProjection;
#[cfg(feature = "desktop")]
pub use schematic_pictures::PicturePropertyInfo;
#[cfg(any(feature = "desktop", all(test, windows)))]
pub use schematic_pictures::preview as schematic_picture_preview;
mod spice_command_editor;
#[cfg(feature = "desktop")]
pub use analysis::nodal_table::Category as NodalCategory;
pub use analysis::{CompletedSpiceExecution, PreparedSpiceExecution, SpiceExecutionReport};
pub use spice_command_editor::{SpiceCommandAction, SpiceCommandInfo};
mod symbolic_analysis;
mod targets;
pub use fourier::{
    CompletedSeries, CompletedSpectrum, PreparedSeries, PreparedSpectrum, SeriesCalculation,
    SeriesDialog, SeriesSettings, SeriesSource, SpectrumDialog, SpectrumSettings,
};
pub use macro_export::PreparedMacroExport;
pub use optimization::{
    AcOptimizationDraft, AcOptimizationInfo, AcOptimizationReport, CompletedAcOptimization,
    CompletedTemperatureOptimization, PreparedAcOptimization, PreparedTemperatureOptimization,
    TemperatureOptimizationDraft, TemperatureOptimizationInfo,
};
pub use optimization::{CompletedOptimization, OptimizationReport, PreparedOptimization};
#[cfg(feature = "desktop")]
pub use properties::PropertyEdit;
#[cfg(any(feature = "desktop", test))]
pub use properties::SpeakerIo;
pub use properties::{ComponentProperties, PulseDraft, PulseRow};
#[cfg(feature = "desktop")]
pub use properties::{PsgSourceFile, PwlSourceFile, WavSourceFile};
pub use rules::{RulesOptions, RulesReport, RulesRow};
pub use symbolic_analysis::{
    CompletedSymbolic, PreparedSymbolic, SymbolicEquation, SymbolicReport, SymbolicRoot,
    SymbolicTerm,
};
pub use targets::OptimizationTarget;
mod pages;
mod result_archive;
pub mod smith;
pub use analysis::{
    AnalysisRequest, AnalysisRun, AnalysisStatus, PreparedAnalysis, PreparedExportAnalyses,
};
pub use pages::{ResultPageAction, ResultPageInfo};
pub use result_archive::{
    ArchiveAxis, ArchiveDrawing, ArchiveFigureAction, ArchiveLabel, ArchiveLayout,
    ArchiveTextAction, ArchiveView, ArchivedResult, ComputedArchivePlot,
    EncodedComputedArchiveSave, PreparedComputedArchiveSave, PreparedResultArchive,
    PreparedResultArchiveSave, Tdr,
};

#[derive(Debug, Clone, Serialize)]
pub struct ModelPreview {
    pub part: Part,
    pub symbol: PartSymbol,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NetLabel {
    owner: String,
    id: Option<u32>,
    end: ConnectionEnd,
    label: String,
    offset: Point,
}

/// Small command boundary. The webview cannot supply file paths or native bytes.
#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum Edit {
    Place {
        kind: String,
        at: Point,
    },
    Wire {
        from: Point,
        to: Point,
    },
    Bus {
        from: Point,
        to: Point,
    },
    Shape {
        kind: ShapeKind,
        from: Point,
        to: Point,
    },
    Polygon {
        points: Vec<Point>,
    },
    Note {
        kind: NoteKind,
        at: Point,
    },
    AnalysisMarker {
        kind: NoteKind,
        at: Point,
        reference: Point,
    },
    Select {
        id: Option<u32>,
    },
    SelectNet {
        id: u32,
    },
    SelectMany {
        ids: Vec<u32>,
        add: bool,
    },
    Value {
        id: u32,
        value: String,
    },
    ComponentPlacement(ComponentPlacement),
    ComponentReference(ComponentReference),
    VirtualLabel {
        owner: String,
        end: ConnectionEnd,
        label: String,
    },
    NetLabel(NetLabel),
    Footprints {
        owner: String,
        changes: Vec<FootprintChange>,
    },
    PinFunction {
        owner: String,
        id: u32,
        number: String,
        previous: u16,
        choice: u16,
    },
    MarkerLabel(MarkerLabel),
    Move {
        dx: i32,
        dy: i32,
    },
    Drag {
        id: u32,
        from: Point,
        to: Point,
        selected: Vec<u32>,
    },
    DragTitleBlock {
        id: u32,
        from: [f64; 2],
        dx: i32,
        dy: i32,
        selected: Vec<u32>,
    },
    DragPicture {
        id: u32,
        from: [f64; 2],
        dx: i32,
        dy: i32,
        selected: Vec<u32>,
    },
    Undo {},
    Redo {},
    Delete {},
    Rotate {},
    Mirror {},
    RotateLeft {},
    SelectAll {},
    Group {},
    Ungroup {},
    FocusGroup {
        id: Option<Id>,
    },
    CreateGroup {
        name: String,
        parent: Option<Id>,
    },
    RenameGroup {
        id: Id,
        name: String,
    },
    DeleteGroup {
        id: Id,
    },
    AssignGroup {
        ids: Vec<Id>,
        target: Option<Id>,
    },
    ReparentGroup {
        id: Id,
        parent: Option<Id>,
    },
    Copy {},
    Cut {},
    Paste {},
    Hide {},
    ToggleWireCrossing {
        at: Point,
    },
    Lock {
        locked: bool,
    },
    ClearLocks {},
    Renumber {},
    Arrange {
        command: String,
    },
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComponentPlacement {
    owner: String,
    id: u32,
    from: Point,
    from_rotation: Rotation,
    at: Point,
    rotation: Rotation,
}

impl ComponentPlacement {
    fn apply(self, sheet: &mut Sheet) -> Result<(), String> {
        let part = selected_unlocked_component(sheet.document(), self.id)?;
        if part.at != self.from || part.rotation != self.from_rotation {
            return Err(
                "The component placement changed. Check its current position and rotation.".into(),
            );
        }
        sheet.set_component_placement(part.id, self.at, self.rotation);
        Ok(())
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComponentReference {
    owner: String,
    id: u32,
    previous: String,
    label: String,
}

impl ComponentReference {
    fn apply(self, sheet: &mut Sheet) -> Result<(), String> {
        let part = selected_unlocked_component(sheet.document(), self.id)?;
        if part.label != self.previous {
            return Err("The component name changed. Check its current reference.".into());
        }
        properties::validate_component_field("label", &self.label)?;
        if !sheet.set_properties(part.id, self.label, part.value.clone()) {
            return Err("The component reference cannot be changed.".into());
        }
        Ok(())
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MarkerLabel {
    owner: String,
    previous: Box<Note>,
    label: String,
}

impl MarkerLabel {
    // FUN_017BD8C0 only calls the setter after OK. MarkerLabelDialog holds
    // the original caption locally, so cancellation never sends this edit.
    fn apply(self, sheet: &mut Sheet) -> Result<(), String> {
        let document = sheet.document();
        if selected_ids(document) != [self.previous.id.number()]
            || !document.notes().contains(&self.previous)
        {
            return Err("The marker or selection changed. Open Set Label again.".into());
        }
        sheet.set_marker_label(self.previous.id, self.label)
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
#[allow(
    clippy::struct_excessive_bools,
    reason = "IPC snapshot exposes independent document, history and clipboard facts"
)]
pub struct Snapshot {
    pub document_id: String,
    pub interactive_owner: String,
    #[cfg(feature = "desktop")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mcu_flowchart: Option<u32>,
    #[cfg(feature = "desktop")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exam_manager: Option<exam_manager::View>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    impedance_meters: Vec<instruments::MeterInfo>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    quick_meters: Vec<instruments::QuickInfo>,
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    instrument_terminals: std::collections::BTreeMap<u32, Vec<bool>>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    virtual_labels: Vec<LabelStatus>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    groups: Vec<tiara_circuit::schematic_document::GroupView>,
    #[serde(skip_serializing_if = "Option::is_none")]
    active_group: Option<Id>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    virtual_links: Vec<VirtualLink>,
    #[cfg(all(windows, feature = "desktop"))]
    #[serde(skip_serializing_if = "Option::is_none")]
    clipboard_source: Option<String>,
    #[cfg(feature = "desktop")]
    #[serde(skip_serializing_if = "Option::is_none")]
    picture_source: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nodal_probe_page: Option<String>,
    pub documents: Vec<DocumentTab>,
    pub name: String,
    pub parts: Vec<Part>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub footprints: Vec<FootprintRow>,
    pub wires: Vec<Wire>,
    pub net_names: Vec<NetName>,
    pub shapes: Vec<Shape>,
    pub notes: Vec<Note>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pictures: Vec<PictureProjection>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    title_blocks: Vec<title_blocks::Block>,
    #[cfg(any(feature = "desktop", test))]
    #[serde(skip_serializing_if = "Option::is_none")]
    pending_picture: Option<PictureProjection>,
    #[cfg(any(feature = "desktop", test))]
    #[serde(skip_serializing_if = "Option::is_none")]
    pending_selection: Option<workspace::SelectionPlacementPreview>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub formatted_notes: Vec<FormattedNote>,
    pub selected: Vec<u32>,
    pub modified: bool,
    pub can_undo: bool,
    pub can_redo: bool,
    pub can_paste: bool,
    pub can_insert_output_marker: bool,
    pub can_solve_draft_nodal: bool,
    pub notices: Vec<String>,
    pub access: Access,
    pub format: Format,
    pub symbols: Vec<PartSymbol>,
    pub macro_depth: usize,
    #[cfg(feature = "desktop")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spice_link: Option<macro_wizard::linked::Status>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub optimization_target: Option<OptimizationTarget>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub control_object: Option<OptimizationTarget>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rules: Option<RulesReport>,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Access {
    Edit,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Tsm,
    Tsc,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DigitalRepeat {
    Interactive,
    #[cfg(any(feature = "desktop", test))]
    Timing,
}

/// Owns the real core sheet and its native save checkpoint.
#[derive(Debug)]
pub struct Editor {
    document_generation: u64,
    #[cfg(feature = "desktop")]
    exam_manager: exam_manager::Panel,
    #[cfg(feature = "desktop")]
    lesson: Option<Box<lesson::Classroom>>,
    instruments: Option<Box<instruments::Rack>>,
    instrument_revision: u64,
    sheet: Sheet,
    #[cfg(any(feature = "desktop", test))]
    schematic_paste: schematic_paste::PicturePlacement,
    path: Option<PathBuf>,
    /// An original checkpoint is never the destination of its recovered copy.
    recovered_from: Option<PathBuf>,
    native_file: bool,
    tsc_compression: schematic_file::TscCompression,
    macro_metadata: macro_file::Macro,
    symbols: tiara_circuit::symbol_library::SymbolLibrary,
    projected_symbols: Vec<PartSymbol>,
    last_request: Option<AnalysisRequest>,
    digital_repeat: Option<DigitalRepeat>,
    analysis_settings: AnalysisSettings,
    default_integration: Option<tiara_circuit::schematic_file::TransientIntegration>,
    digital_settings: tiara_core::digital_timing_dialog::DigitalTimingSettings,
    analysis_parameters: crate::AnalysisParametersState,
    analysis_repeat_scope: Option<Vec<tiara_circuit::schematic_document::ScopeStep>>,
    last_ac_nodal_frequency: Option<String>,
    nodal_probe: Option<nodal_probe::NodalProbeSource>,
    batch_simulation: batch_simulation::BatchState,
    noise_session: Option<noise_analysis::NoiseSession>,
    result_pages: pages::ResultPages,
    series: fourier::SeriesState,
    spectrum: fourier::SpectrumState,
    properties: Option<properties::Session>,
    global_parameters: Option<global_parameters::Session>,
    #[cfg(any(feature = "desktop", test))]
    design_session: Option<Box<design_tool::Session>>,
    insert_text: Option<insert_text::Session>,
    spice_command_session: Option<spice_command_editor::Session>,
    materials: Option<materials::Session>,
    bom_headings: tiara_core::bill_of_materials::ParameterHeadings,
    finder: finder::FinderState,
    printing: Option<printing::PrintSession>,
    #[cfg(feature = "desktop")]
    title_session: Option<title_blocks::Session>,
    #[cfg(feature = "desktop")]
    wizard: Option<macro_wizard::Session>,
    spice_export: Option<spice_export::Session>,
    rules: rules::RulesState,
    targets: targets::Targets,
    symbolic: symbolic_analysis::SymbolicState,
    optimization: optimization::OptimizationState,
}

impl Default for Editor {
    fn default() -> Self {
        Self {
            document_generation: NEXT_DOCUMENT.fetch_add(1, Ordering::Relaxed),
            #[cfg(feature = "desktop")]
            exam_manager: exam_manager::Panel::default(),
            #[cfg(feature = "desktop")]
            lesson: None,
            instruments: None,
            instrument_revision: 0,
            sheet: Sheet::default(),
            #[cfg(any(feature = "desktop", test))]
            schematic_paste: schematic_paste::PicturePlacement::default(),
            path: None,
            recovered_from: None,
            native_file: false,
            tsc_compression: schematic_file::TscCompression::Preserve,
            macro_metadata: macro_file::Macro::default(),
            symbols: tiara_circuit::symbol_library::SymbolLibrary::with_migrated_catalogue(
                std::env::var_os("TIARA_TINA_HOME").map(PathBuf::from),
            ),
            projected_symbols: Vec::new(),
            last_request: None,
            digital_repeat: None,
            analysis_settings: AnalysisSettings::default(),
            default_integration: None,
            digital_settings: tiara_core::digital_timing_dialog::DigitalTimingSettings::default(),
            analysis_parameters: crate::AnalysisParametersState::default(),
            analysis_repeat_scope: None,
            last_ac_nodal_frequency: None,
            nodal_probe: None,
            batch_simulation: batch_simulation::BatchState::default(),
            noise_session: None,
            result_pages: pages::ResultPages::default(),
            series: fourier::SeriesState::default(),
            spectrum: fourier::SpectrumState::default(),
            properties: None,
            global_parameters: None,
            #[cfg(any(feature = "desktop", test))]
            design_session: None,
            insert_text: None,
            spice_command_session: None,
            materials: None,
            bom_headings: tiara_core::bill_of_materials::ParameterHeadings::default(),
            finder: finder::FinderState::default(),
            printing: None,
            #[cfg(feature = "desktop")]
            title_session: None,
            #[cfg(feature = "desktop")]
            wizard: None,
            spice_export: None,
            rules: rules::RulesState::default(),
            targets: targets::Targets::default(),
            symbolic: symbolic_analysis::SymbolicState::default(),
            optimization: optimization::OptimizationState::default(),
        }
    }
}

impl Editor {
    pub(crate) fn interactive_owner(&self) -> String {
        format!(
            "document-{}:{:?}",
            self.document_generation,
            self.sheet.scope_path()
        )
    }

    fn append_notices(&self, notices: &mut Vec<String>) {
        let document = self.sheet.document();
        let opaque_text_records = document.opaque_native_text_records();
        if opaque_text_records > 0 {
            notices.push(format!(
                "{opaque_text_records} native schematic text record(s) were preserved without display."
            ));
        }
        if document.has_spice_command_data() {
            notices.push(tiara_circuit::spice_commands::PROCESSING_UNSUPPORTED.to_owned());
        }
        if self.native_file {
            notices.push("Native circuit edits are checked before acceptance.".into());
        }
        if !self.native_file
            && document.parts().iter().any(|part| {
                !part.hidden
                    && document.native_component_class(part.id).is_some()
                    && part.native_pulse_sequence().is_none()
                    && document.digital_binding(part).is_none_or(|(_, binding)| {
                        binding.model
                            == tiara_circuit::schematic_document::DigitalModel::Unavailable
                    })
            })
        {
            notices.push("Native component simulation is not available in this draft.".into());
        }
        if document.parts().iter().any(|part| {
            (part.catalogue.is_some()
                || part
                    .registry
                    .as_ref()
                    .is_some_and(|entry| entry.linear_model().is_none()))
                && !part.hidden
                && !spice_netlist::is_potentiometer(part)
        }) {
            notices.push("Catalogue model simulation is not supported yet.".into());
        }
        notices.extend(
            self.projected_symbols
                .iter()
                .flat_map(|symbol| symbol.notices.iter().cloned()),
        );
        if !self.native_file
            && document.parts().iter().any(|part| {
                part.catalogue.is_none()
                    && part.registry.is_none()
                    && document.native_component_class(part.id).is_none()
                    && !draft_layout_supported(part)
                    && !self
                        .projected_symbols
                        .iter()
                        .any(|s| s.id == part.id.number() && s.available)
            })
        {
            notices.push("A saved component pin layout differs from the draft symbol. Its saved pins and a marked placeholder are shown.".into());
        }
        notices.sort();
        notices.dedup();
    }

    #[must_use]
    pub fn snapshot(&self) -> Snapshot {
        let document = self.sheet.document();
        let selected = selected_ids(document);
        let formatted = formatted_text::project(document);
        let mut notices = formatted.notices;
        self.append_notices(&mut notices);
        let (virtual_labels, virtual_links) = document.virtual_connections();
        Snapshot {
            document_id: format!("document-{}", self.document_generation),
            interactive_owner: self.interactive_owner(),
            #[cfg(feature = "desktop")]
            mcu_flowchart: self.selected_mcu(&selected),
            #[cfg(feature = "desktop")]
            exam_manager: self.exam_manager_view(),
            impedance_meters: instruments::meter_info(document, self.native_file),
            quick_meters: instruments::quick_info(document),
            instrument_terminals: instruments::connected_terminals(document),
            virtual_labels,
            groups: document.group_views(),
            active_group: document.active_group(),
            virtual_links,
            #[cfg(all(windows, feature = "desktop"))]
            clipboard_source: None,
            #[cfg(feature = "desktop")]
            picture_source: None,
            documents: Vec::new(),
            name: self
                .path
                .as_ref()
                .and_then(|path| path.file_name())
                .map_or_else(
                    || "Untitled circuit".into(),
                    |name| name.to_string_lossy().into_owned(),
                ),
            parts: document.parts().to_vec(),
            footprints: document.footprints().collect(),
            wires: document.wires().to_vec(),
            net_names: net_names::of_document(document),
            shapes: document.shapes().to_vec(),
            notes: document.notes().to_vec(),
            pictures: schematic_pictures::project(document),
            title_blocks: title_blocks::project(document),
            #[cfg(any(feature = "desktop", test))]
            pending_picture: None,
            #[cfg(any(feature = "desktop", test))]
            pending_selection: None,
            formatted_notes: formatted.notes,
            selected,
            modified: self.sheet.is_modified(),
            can_undo: self.sheet.can_undo(),
            can_redo: self.sheet.can_redo(),
            can_paste: self.sheet.clipboard_has_content(),
            can_insert_output_marker: self.sheet.next_output_marker_subtype().is_some(),
            can_solve_draft_nodal: !self.native_file
                && spice_netlist::supports_draft_nodal(document),
            notices,
            format: if self.native_file {
                Format::Tsc
            } else {
                Format::Tsm
            },
            symbols: self.projected_symbols.clone(),
            access: Access::Edit,
            macro_depth: self.sheet.macro_depth(),
            #[cfg(feature = "desktop")]
            spice_link: macro_wizard::linked::selected(document),
            optimization_target: self.optimization_target(),
            control_object: self.control_object(),
            rules: self.rules.report.clone(),
            nodal_probe_page: self.nodal_probe_page().map(str::to_owned),
        }
    }

    #[must_use]
    pub fn is_modified(&self) -> bool {
        self.sheet.is_modified()
    }

    /// Applies an edit through the existing core history and selection code.
    ///
    /// # Errors
    /// Returns a named refusal for unsupported parts or invalid selections.
    pub fn edit(&mut self, edit: Edit) -> Result<Snapshot, String> {
        self.edit_with_wire_routing(edit, false)
    }

    // Large library tests only inspect the completed circuit. Apply each real
    // wire edit but clone the undo history and build a UI snapshot just once.
    #[cfg(all(test, feature = "desktop"))]
    pub(crate) fn wire_test_terminals(&mut self, wires: &[(Point, Point)]) -> Result<(), String> {
        let mut candidate = self.sheet.clone();
        for &(from, to) in wires {
            Self::apply_edit(
                &mut candidate,
                &mut self.symbols,
                self.native_file,
                Edit::Wire { from, to },
                None,
                &workspace::packages::Libraries::default(),
            )?;
        }
        self.accept_sheet(candidate, false)?;
        Ok(())
    }

    /// Routes UI wire gestures with the persisted preference at command time.
    /// Raw edits remain available without automatic routing through `edit`.
    /// # Errors
    /// Refuses invalid edits or native serialization without accepting either leg.
    pub fn edit_with_wire_routing(
        &mut self,
        edit: Edit,
        automatic: bool,
    ) -> Result<Snapshot, String> {
        self.edit_in_library(edit, automatic, &workspace::packages::Libraries::default())
    }

    fn edit_in_library(
        &mut self,
        edit: Edit,
        automatic: bool,
        library: &workspace::packages::Libraries,
    ) -> Result<Snapshot, String> {
        let owner = match &edit {
            Edit::ComponentPlacement(placement) => Some(placement.owner.as_str()),
            Edit::ComponentReference(reference) => Some(reference.owner.as_str()),
            Edit::MarkerLabel(change) => Some(change.owner.as_str()),
            Edit::Footprints { owner, .. }
            | Edit::PinFunction { owner, .. }
            | Edit::VirtualLabel { owner, .. }
            | Edit::NetLabel(NetLabel { owner, .. }) => Some(owner.as_str()),
            _ => None,
        };
        if owner.is_some_and(|owner| owner != self.interactive_owner()) {
            return Err("The circuit changed while editing properties.".into());
        }
        if self.native_file && matches!(&edit, Edit::VirtualLabel { .. } | Edit::NetLabel(_)) {
            return Err("Virtual connections require a TIARA draft (.tsm).".into());
        }
        let selection_only = matches!(
            &edit,
            Edit::Select { .. }
                | Edit::FocusGroup { .. }
                | Edit::SelectNet { .. }
                | Edit::SelectMany { .. }
                | Edit::SelectAll {}
                | Edit::Copy {}
        );
        let renumber = matches!(&edit, Edit::Renumber {});
        let policy = groups::Policy::for_edit(&edit);
        let check_placement = edit.changes_placement();
        let route = automatic || groups::needs_routing(self.sheet.document(), &edit);
        let mut candidate = self.sheet.clone();
        Self::apply_edit(
            &mut candidate,
            &mut self.symbols,
            self.native_file,
            edit,
            route.then_some(&self.projected_symbols),
            library,
        )?;
        let renamed = renumber && !candidate.document().same_contents(self.sheet.document());
        policy.check(&mut candidate, self.sheet.document())?;
        let snapshot = self.install_sheet(candidate, selection_only, check_placement)?;
        if renamed {
            self.clear_analysis_repeat();
        }
        Ok(snapshot)
    }

    // Renumbering or replacing a block can invalidate source designators.
    fn clear_analysis_repeat(&mut self) {
        self.last_request = None;
        self.analysis_repeat_scope = None;
        self.digital_repeat = None;
        self.series.repeat = None;
        self.spectrum.repeat = false;
        self.symbolic.repeat = None;
    }

    fn accept_sheet(
        &mut self,
        mut candidate: Sheet,
        selection_only: bool,
    ) -> Result<Snapshot, String> {
        candidate.finish_group_edit(self.sheet.document(), false)?;
        let inserting = candidate.document().parts().len() > self.sheet.document().parts().len();
        self.install_sheet(candidate, selection_only, inserting)
    }

    fn install_sheet(
        &mut self,
        candidate: Sheet,
        selection_only: bool,
        check_placement: bool,
    ) -> Result<Snapshot, String> {
        if self.native_file {
            schematic_file::validate_write(&candidate).map_err(|error| error.to_string())?;
        }
        let inserted = check_placement
            && candidate.document().parts().len() > self.sheet.document().parts().len();
        let projection = inserted.then(|| {
            Self::project_symbols(candidate.document(), &mut self.symbols, self.native_file)
        });
        if check_placement {
            movement::validate(
                self.sheet.document(),
                candidate.document(),
                projection.as_deref().unwrap_or(&self.projected_symbols),
            )?;
        }
        self.sheet = candidate;
        if !selection_only {
            if let Some(symbols) = projection {
                self.projected_symbols = symbols;
            } else {
                self.refresh_symbol_projection();
            }
            self.refresh_automatic_rules();
        }
        Ok(self.snapshot())
    }

    fn project_symbols(
        document: &Document,
        library: &mut tiara_circuit::symbol_library::SymbolLibrary,
        native: bool,
    ) -> Vec<PartSymbol> {
        symbols::warm_catalogue(document, library);
        if native {
            symbols::project(document, library)
        } else {
            symbols::project_catalogue(document, library)
        }
    }

    fn refresh_symbol_projection(&mut self) {
        self.projected_symbols =
            Self::project_symbols(self.sheet.document(), &mut self.symbols, self.native_file);
    }

    /// Loads the selected model's exact installed drawing and pins.
    ///
    /// # Errors
    /// Names unresolved, missing or unsupported symbols without editing the sheet.
    pub fn preview_model(
        &mut self,
        entry: &tiara_circuit::device_catalogue::Entry,
    ) -> Result<ModelPreview, String> {
        if !entry.is_placeable() {
            return Err(format!("{} has no resolved placeable pinout.", entry.name));
        }
        let mut identity = entry.identity();
        let drawing = self
            .symbols
            .drawing_with_component_fallback(&mut identity.symbol)
            .filter(|drawing| {
                !drawing.pins.is_empty()
                    || tiara_circuit::library_symbol::is_mechanical(&identity.symbol)
            })
            .ok_or_else(|| format!("{}: installed symbol or pins unavailable.", entry.name))?;
        let mut sheet = Sheet::default();
        sheet.place_catalogue(identity, Point::new(0, 0), drawing.pins);
        let symbol = symbols::project_catalogue(sheet.document(), &self.symbols)
            .pop()
            .filter(|symbol| !symbol.primitives.is_empty())
            .ok_or_else(|| format!("{}: no supported symbol body is available.", entry.name))?;
        let part = sheet
            .document()
            .parts()
            .first()
            .cloned()
            .ok_or("Model preview is empty.")?;
        Ok(ModelPreview { part, symbol })
    }

    /// Keep a physical package on the same board footprint, even if its
    /// first unit was placed with an override or has since been deleted.
    #[cfg(feature = "desktop")]
    pub(crate) fn inherit_footprint(
        &self,
        entry: &mut tiara_circuit::device_catalogue::Entry,
        instance: u32,
        explicit: bool,
    ) -> Result<(), String> {
        use tiara_circuit::device_catalogue::Symbol;
        fn footprint(fields: &[(String, String)]) -> Result<&str, String> {
            let mut matching = fields
                .iter()
                .filter(|(k, _)| k.eq_ignore_ascii_case("Footprint"));
            let value = matching.next().map_or("", |(_, v)| v.as_str());
            if matching.next().is_some() {
                return Err("Multiple footprint fields on one symbol.".into());
            }
            Ok(value)
        }
        let Symbol::Library {
            fields, on_board, ..
        } = &mut entry.symbol
        else {
            return Err("Choose a library symbol to join a package.".into());
        };
        let mut existing = None;
        for part in self.sheet.document().parts() {
            let Some(Symbol::Library {
                drawing: Some(drawing),
                fields: other,
                on_board: pcb,
                ..
            }) = part.catalogue.as_ref().map(|catalogue| &catalogue.symbol)
            else {
                continue;
            };
            if drawing
                .package
                .as_ref()
                .is_none_or(|p| p.instance != instance)
            {
                continue;
            }
            let name = footprint(other)?;
            if *on_board != *pcb
                || existing.replace(name).is_some_and(|old| old != name)
                || (explicit && footprint(fields)? != name)
            {
                return Err(
                    "All units in a package must use the same PCB footprint and board setting."
                        .into(),
                );
            }
        }
        let name = existing.ok_or("The selected package is no longer on this sheet.")?;
        if !explicit && footprint(fields)? != name {
            fields.retain(|(k, _)| !k.eq_ignore_ascii_case("Footprint"));
            if !name.is_empty() {
                fields.push(("Footprint".into(), name.into()));
            }
        }
        Ok(())
    }

    /// Places a model selected by the Rust-owned catalogue, using its real pins.
    ///
    /// # Errors
    /// Refuses unsupported native storage and unavailable symbol geometry atomically.
    pub fn place_model(
        &mut self,
        entry: &tiara_circuit::device_catalogue::Entry,
        at: Point,
    ) -> Result<Snapshot, String> {
        if self.native_file {
            return Err("Catalogue model placement into native TSC is not supported yet.".into());
        }
        let preview = self.preview_model(entry)?;
        let mut candidate = self.sheet.clone();
        if let tiara_circuit::device_catalogue::Symbol::Library {
            drawing: Some(body),
            ..
        } = &entry.symbol
            && let Some(package) = &body.package
            && package.instance != 0
            && !candidate.document().parts().iter().any(|part| {
                tiara_circuit::library_symbol::embedded(part)
                    .and_then(|b| b.package.as_ref())
                    .is_some_and(|p| p.instance == package.instance)
            })
        {
            return Err("The selected package is no longer on this sheet.".into());
        }
        candidate.place_catalogue(entry.identity(), at, preview.part.pins);
        candidate.finish_group_edit(self.sheet.document(), false)?;
        if !tiara_circuit::library_symbol::valid_packages(candidate.document()) {
            return Err("Choose a matching package with this unit still available.".into());
        }
        self.install_sheet(candidate, false, true)
    }

    /// Prepares the exact drawing and terminals of a concrete registry entry.
    ///
    /// # Errors
    /// Names missing geometry or a family that needs a model selection.
    pub fn preview_component(
        &mut self,
        entry: &tiara_circuit::component_registry::Entry,
    ) -> Result<ModelPreview, String> {
        let mut sheet = Sheet::default();
        let native_kind = self
            .native_file
            .then(|| crate::library::native_registry_kind(entry))
            .flatten();
        let at = Point::default();
        let mut projected = if let Some(kind) = native_kind {
            schematic_file::place_stock(&mut sheet, &mut self.symbols, kind, at, "")
                .map_err(|why| why.to_string())?;
            symbols::project(sheet.document(), &self.symbols)
        } else {
            let mut identity = entry.identity().ok_or_else(|| {
                format!(
                    "{} requires a component variant or macro selection.",
                    entry.caption()
                )
            })?;
            let drawing = self
                .symbols
                .drawing_with_component_fallback(&mut identity.symbol)
                .ok_or_else(|| format!("{}: installed symbol unavailable.", identity.name))?;
            identity.designator.clone_from(&drawing.designator);
            sheet.place_registry(identity, at, drawing.pins);
            symbols::project_catalogue(sheet.document(), &self.symbols)
        };
        let symbol = projected
            .pop()
            .filter(|symbol| !symbol.primitives.is_empty())
            .ok_or_else(|| {
                format!(
                    "{}: no supported symbol body is available.",
                    entry.caption()
                )
            })?;
        let part = sheet
            .document()
            .parts()
            .first()
            .cloned()
            .ok_or("Component preview is empty.")?;
        Ok(ModelPreview { part, symbol })
    }

    /// Places one verified registry component as one undoable operation.
    ///
    /// # Errors
    /// Refuses unproven native serialization and missing symbols atomically.
    pub fn place_component(
        &mut self,
        entry: &tiara_circuit::component_registry::Entry,
        at: Point,
    ) -> Result<Snapshot, String> {
        let mut candidate = self.sheet.clone();
        if self.native_file {
            let kind = crate::library::native_registry_kind(entry)
                .ok_or("Registry component placement into native TSC is not supported yet.")?;
            schematic_file::place_stock(&mut candidate, &mut self.symbols, kind, at, "")
                .map_err(|why| why.to_string())?;
        } else {
            let preview = self.preview_component(entry)?;
            let identity = preview
                .part
                .registry
                .ok_or("Component identity is missing.")?;
            candidate.place_registry(identity, at, preview.part.pins);
        }
        self.accept_sheet(candidate, false)
    }

    fn place_fallback(
        sheet: &mut Sheet,
        symbols: &mut tiara_circuit::symbol_library::SymbolLibrary,
        native: bool,
        kind: &str,
        at: Point,
    ) -> Result<(), String> {
        if native && matches!(kind, "VG" | "IG" | "Speaker") {
            schematic_file::place_stock(sheet, symbols, kind, at, "")
                .map_err(|why| format!("Cannot place {kind}: {why}"))?;
            return Ok(());
        }
        let Some(symbol) = tiara_circuit::draft_symbols::placement(kind) else {
            return Err(format!("{kind} is not in the draft palette"));
        };
        let value = default_value(kind);
        if native {
            if !symbol.native_stock {
                return Err(format!("Native TSC placement is not supported for {kind}."));
            }
            schematic_file::place_stock(sheet, symbols, kind, at, value)
                .map_err(|error| format!("Cannot place {kind}: {error}"))?;
        } else {
            let designator = symbol
                .instrument
                .as_ref()
                .map(|device| device.designator.as_str());
            sheet.place_pinned_with_designator(kind, at, draft_pins(symbol), value, designator);
        }
        Ok(())
    }

    fn select_net(sheet: &mut Sheet, id: u32) -> Result<(), String> {
        let ids = net_names::wire_selection(sheet.document(), id)?;
        sheet.clear_selection();
        for id in ids {
            sheet.select(id, true);
        }
        Ok(())
    }

    fn apply_value(sheet: &mut Sheet, id: u32, value: String, native: bool) -> Result<(), String> {
        if value.len() > 256 || value.contains(['\r', '\n', '\0']) {
            return Err("Use one component value of at most 256 bytes".into());
        }
        let id = Self::find_id(sheet, id)?;
        let part = sheet
            .document()
            .parts()
            .iter()
            .find(|part| part.id == id)
            .ok_or("Select a component to change its value")?;
        let value = properties::edited_value(sheet.document(), part, native, value)?;
        sheet.set_value(id, value);
        Ok(())
    }

    fn apply_edit(
        sheet: &mut Sheet,
        symbols: &mut tiara_circuit::symbol_library::SymbolLibrary,
        native: bool,
        edit: Edit,
        route_symbols: Option<&[PartSymbol]>,
        library: &workspace::packages::Libraries,
    ) -> Result<(), String> {
        match edit {
            Edit::Place { kind, at } => Self::place_fallback(sheet, symbols, native, &kind, at)?,
            Edit::Wire { .. } | Edit::Bus { .. } | Edit::Move { .. } | Edit::Drag { .. } => {
                routing::apply(sheet, &edit, route_symbols)?;
            }
            Edit::Shape { kind, from, to } => {
                sheet.draw_shape(kind, from, to).ok_or(
                    "Choose distinct endpoints and give arcs and polygons both width and height.",
                )?;
            }
            Edit::Polygon { points } => {
                sheet.draw_polygon(points)?;
            }
            Edit::Note { kind, at } => insert_text::place_note(sheet, kind, at, native)?,
            Edit::AnalysisMarker {
                kind,
                at,
                reference,
            } => place_marker(sheet, kind, at, reference)?,
            Edit::Select { id } => Self::select_items(sheet, id, false)?,
            Edit::SelectNet { id } => Self::select_net(sheet, id)?,
            Edit::SelectMany { ids, add } => Self::select_items(sheet, ids, add)?,
            Edit::Value { id, value } => Self::apply_value(sheet, id, value, native)?,
            Edit::ComponentPlacement(placement) => routing::place(sheet, placement, route_symbols)?,
            Edit::ComponentReference(reference) => reference.apply(sheet)?,
            Edit::VirtualLabel { end, label, .. } => sheet.set_virtual_label(end, &label)?,
            Edit::NetLabel(change) => Self::edit_net_label(sheet, &change)?,
            Edit::MarkerLabel(change) => change.apply(sheet)?,
            Edit::Footprints { changes, .. } => sheet
                .set_footprints_checked(&changes, |checks| library.validate_replacements(checks))?,
            Edit::PinFunction {
                id,
                number,
                previous,
                choice,
                ..
            } => {
                let part = selected_unlocked_component(sheet.document(), id)?;
                sheet.set_pin_function(part.id, &number, previous, choice)?;
            }
            Edit::DragTitleBlock {
                id,
                from,
                dx,
                dy,
                selected,
            } => title_blocks::drag(sheet, id, from, dx, dy, &selected)?,
            Edit::DragPicture {
                id,
                from,
                dx,
                dy,
                selected,
            } => drag_picture(sheet, id, from, dx, dy, &selected)?,
            Edit::Undo {} => sheet.undo(),
            Edit::Redo {} => sheet.redo(),
            Edit::Delete {} => sheet.delete_selection(),
            Edit::Rotate {} => sheet.rotate_selection(true),
            Edit::Mirror {} => sheet.mirror_selection(),
            Edit::RotateLeft {} => sheet.rotate_selection(false),
            Edit::SelectAll {} => sheet.select_all(),
            Edit::Group {}
            | Edit::Ungroup {}
            | Edit::CreateGroup { .. }
            | Edit::FocusGroup { .. }
            | Edit::RenameGroup { .. }
            | Edit::DeleteGroup { .. }
            | Edit::AssignGroup { .. }
            | Edit::ReparentGroup { .. } => groups::apply(sheet, edit, native)?,
            Edit::Copy {} => sheet
                .capture_selection()
                .map_err(|error| error.to_string())?,
            Edit::Cut {} => sheet
                .capture_cut_selection()
                .map_err(|error| error.to_string())?,
            Edit::Paste {} => {
                let offset = movement::paste::offset(sheet, symbols, native, Point::new(2, 2))?;
                sheet.paste_selection_checked(offset)?;
            }
            Edit::Hide {} => sheet.hide_or_reconnect_selection(),
            Edit::ToggleWireCrossing { at } => {
                sheet
                    .toggle_wire_crossing(at)
                    .map_err(|error| format!("Cannot change the wire crossing: {error}"))?;
            }
            Edit::Lock { locked } => sheet.set_selection_locked(locked),
            Edit::ClearLocks {} => sheet.clear_locks(),
            Edit::Renumber {} => sheet.renumber()?,
            Edit::Arrange { command } => {
                let how = match command.as_str() {
                    "mnBringToFront" => Arrange::ToFront,
                    "mnSendToBack" => Arrange::ToBack,
                    "mnBringForward" => Arrange::Forward,
                    "mnSendBackward" => Arrange::Backward,
                    _ => return Err(format!("Unknown arrangement command: {command}")),
                };
                sheet.arrange(how);
            }
        }
        Ok(())
    }

    fn select_items(
        sheet: &mut Sheet,
        ids: impl IntoIterator<Item = u32>,
        add: bool,
    ) -> Result<(), String> {
        if !add {
            sheet.clear_selection();
        }
        for id in ids {
            let item = Self::find_id(sheet, id)?;
            sheet.select(item, true);
        }
        Ok(())
    }

    fn edit_net_label(sheet: &mut Sheet, change: &NetLabel) -> Result<(), String> {
        let Some(number) = change.id else {
            sheet.add_virtual_label(change.end, &change.label, change.offset)?;
            return Ok(());
        };
        let id = sheet
            .document()
            .virtual_connections()
            .0
            .into_iter()
            .find(|row| row.id.number() == number && row.end == change.end)
            .ok_or("The label or its connection changed.")?
            .id;
        if change.label.trim().is_empty() {
            sheet.remove_virtual_label(id)
        } else {
            sheet.edit_virtual_label(id, &change.label, change.offset)
        }
    }

    fn find_id(sheet: &Sheet, number: u32) -> Result<Id, String> {
        sheet
            .document()
            .parts()
            .iter()
            .map(|part| part.id)
            .chain(sheet.document().wires().iter().map(|wire| wire.id))
            .chain(sheet.document().shapes().iter().map(|shape| shape.id))
            .chain(sheet.document().notes().iter().map(|note| note.id))
            .chain(sheet.document().title_blocks().iter().map(|b| b.id))
            .chain(sheet.document().pictures().iter().map(|picture| picture.id))
            .find(|id| id.number() == number)
            .or_else(|| sheet.document().virtual_label_id(number))
            .ok_or_else(|| format!("Element {number} no longer exists"))
    }

    pub fn new_document(&mut self) -> Snapshot {
        let faults = self.sheet.document().faults_enabled();
        let defaults = self.series.defaults.clone();
        let integration = self.default_integration;
        let compression = self.tsc_compression;
        let headings = std::mem::take(&mut self.bom_headings);
        let mut rules = std::mem::take(&mut self.rules);
        rules.clear_report();
        *self = Self::default();
        self.sheet.set_faults_enabled(faults);
        self.default_integration = integration;
        self.tsc_compression = compression;
        self.bom_headings = headings;
        self.series.defaults = defaults;
        self.rules = rules;
        self.snapshot()
    }

    /// Replaces the current sheet only after a native read succeeds.
    ///
    /// # Errors
    /// Returns the core native-file error; the current sheet stays available.
    pub fn open(&mut self, path: &Path) -> Result<Snapshot, String> {
        let native_file = has_extension(path, "tsc");
        let (mut document, metadata) = if native_file {
            (
                schematic_file::read_with_symbols(path, &mut self.symbols)
                    .map_err(|error| error.to_string())?,
                macro_file::Macro::default(),
            )
        } else if has_extension(path, "tsm") {
            let mut metadata = macro_file::read(path).map_err(|error| error.to_string())?;
            (std::mem::take(&mut metadata.circuit), metadata)
        } else {
            return Err("Open a TIARA macro (.tsm) or a native TINA circuit (.tsc)".into());
        };
        let projected = if native_file {
            symbols::project(&document, &self.symbols)
        } else {
            symbols::warm_catalogue(&document, &mut self.symbols);
            symbols::project_catalogue(&document, &self.symbols)
        };
        document.set_faults_enabled(self.sheet.document().faults_enabled());
        self.sheet = Sheet::holding(document);
        #[cfg(any(feature = "desktop", test))]
        {
            self.schematic_paste = schematic_paste::PicturePlacement::default();
            #[cfg(feature = "desktop")]
            {
                self.title_session = None;
                self.wizard = None;
                self.exam_manager = exam_manager::Panel::default();
                self.lesson = None;
            }
        }
        self.document_generation = NEXT_DOCUMENT.fetch_add(1, Ordering::Relaxed);
        self.clear_instruments();
        self.properties = None;
        self.global_parameters = None;
        self.insert_text = None;
        self.spice_command_session = None;
        self.materials = None;
        self.finder = finder::FinderState::default();
        self.printing = None;
        self.rules.clear_report();
        self.targets = targets::Targets::default();
        self.symbolic = symbolic_analysis::SymbolicState::default();
        self.optimization = optimization::OptimizationState::default();
        self.last_request = None;
        self.spice_export = None;
        self.analysis_settings = AnalysisSettings::default();
        self.digital_settings = tiara_core::digital_timing_dialog::DigitalTimingSettings::default();
        self.analysis_parameters = crate::AnalysisParametersState::default();
        self.analysis_repeat_scope = None;
        self.last_ac_nodal_frequency = None;
        self.nodal_probe = None;
        self.batch_simulation = batch_simulation::BatchState::default();
        self.noise_session = None;
        self.digital_repeat = None;
        self.series.reset();
        self.series.repeat = None;
        self.spectrum = fourier::SpectrumState::default();
        self.result_pages = pages::ResultPages::default();
        self.projected_symbols = projected;
        self.path = Some(path.to_path_buf());
        self.recovered_from = None;
        self.native_file = native_file;
        self.macro_metadata = metadata;
        Ok(self.snapshot())
    }

    /// Opens a staged set of analysis parameters for this schematic.
    ///
    /// # Errors
    /// Reports an invalid saved native parameter block.
    pub fn open_analysis_parameters(&mut self) -> Result<crate::AnalysisParametersInfo, String> {
        self.analysis_parameters
            .open(self.sheet.scope_path(), |defaults| {
                schematic_file::analysis_parameters(self.sheet.document(), defaults)
            })
    }

    #[cfg(any(feature = "desktop", test))]
    pub(crate) fn parameter_dialog(
        &mut self,
    ) -> (
        &mut crate::AnalysisParametersState,
        Vec<tiara_circuit::schematic_document::ScopeStep>,
    ) {
        (&mut self.analysis_parameters, self.sheet.scope_path())
    }

    /// Accepts or cancels an Analysis Parameters dialog belonging to this editor.
    ///
    /// # Errors
    /// Rejects expired sessions and invalid submitted values.
    pub fn change_analysis_parameters(
        &mut self,
        session: &str,
        action: crate::AnalysisParameterAction,
    ) -> Result<(), String> {
        self.analysis_parameters.change(
            session,
            action,
            &self.sheet.scope_path(),
            |baseline, parameters| {
                let defaults = tiara_core::analysis_parameter_file::settings::default_record();
                if schematic_file::analysis_parameters(self.sheet.document(), &defaults)?
                    != *baseline
                {
                    return Err("Analysis Parameters changed while the dialog was open.".into());
                }
                schematic_file::set_analysis_parameters(&mut self.sheet, parameters, &defaults)
            },
        )
    }

    /// Saves editable drafts as TIARA macros with their explicit pin geometry.
    /// Native edits use the checked native writer and retain original records.
    ///
    /// # Errors
    /// Unsupported native edits and file-system errors leave the sheet dirty.
    pub fn save(&mut self, path: &Path) -> Result<Snapshot, String> {
        if self.native_file && !has_extension(path, "tsc") {
            return Err("Keep the native circuit as .tsc to retain its original records".into());
        }
        if !self.native_file && !has_extension(path, "tsm") {
            return Err("Save this draft as a TIARA macro (.tsm) to retain its explicit pins. Native TSC export needs library integration.".into());
        }
        self.protect_recovery_source(path)?;
        #[cfg(any(feature = "desktop", test))]
        if self.path.is_none() && self.recovered_from.is_some() {
            return self.save_new_recovery(path);
        }
        if self.native_file {
            schematic_file::write_with_compression(path, &mut self.sheet, self.tsc_compression)
                .map_err(|error| error.to_string())?;
        } else {
            let what = macro_file::Macro {
                circuit: self.sheet.project_document(),
                ..self.macro_metadata.clone()
            };
            macro_file::write(path, &what).map_err(|error| error.to_string())?;
            self.sheet.mark_saved();
        }
        self.path = Some(path.to_path_buf());
        Ok(self.snapshot())
    }

    /// Saves to the path accepted by the last successful open or save.
    ///
    /// # Errors
    /// Returns a write error without changing the path or saved checkpoint.
    pub fn save_existing(&mut self) -> Result<Option<Snapshot>, String> {
        self.path.clone().map(|path| self.save(&path)).transpose()
    }

    #[must_use]
    #[cfg(feature = "desktop")]
    pub(crate) fn equation_netlist(&self) -> spice_netlist::Netlist {
        spice_netlist::of(self.sheet.document(), "Equation Editor")
    }

    #[must_use]
    pub fn netlist(&self) -> String {
        let document = self.sheet.document();
        let netlist = if !self.native_file && spice_netlist::has_transient_model(document) {
            match spice_netlist::transient_model_deck(
                document,
                "TIARA circuit",
                self.analysis_settings.transient.use_switch_model,
            ) {
                Ok(deck) => deck,
                Err(reason) => return format!("* {reason}\n"),
            }
        } else {
            spice_netlist::of(document, "TIARA circuit")
        };
        if self.sheet.document().has_spice_command_data()
            || self.sheet.document().parts().iter().any(|part| {
                part.kind == "Macro"
                    || part.catalogue.is_some()
                    || part.registry.is_some()
                    || self
                        .sheet
                        .document()
                        .native_component_class(part.id)
                        .is_some()
            })
        {
            let mut text = netlist.to_text();
            for reason in &netlist.wanting {
                let _ = writeln!(text, "* {reason}");
            }
            text
        } else {
            netlist.to_text()
        }
    }

    /// Runs the existing built-in solver, with no additional solver in the UI.
    ///
    /// # Errors
    /// Reports missing pins, invalid netlists and unsupported devices by name.
    pub fn operating_point(&self) -> Result<String, String> {
        let document = self.sheet.document();
        let netlist = if self.native_file {
            spice_netlist::native_operating_point(document, "TIARA circuit")?
        } else {
            spice_netlist::of(document, "TIARA circuit")
        };
        if !netlist.wanting.is_empty() {
            return Err(netlist.wanting.join("\n"));
        }
        let table = dc_solver::operating_point(&netlist).map_err(|error| error.to_string())?;
        let mut text = String::from("DC operating point\n");
        for row in table.rows {
            for (column, value) in table.columns.iter().zip(row) {
                let _ = writeln!(text, "{column:<16} {value:.6}");
            }
        }
        Ok(text)
    }

    /// A circuit made from TIARA data, with a known 10 V / 5 V divider.
    pub fn example(&mut self) -> Snapshot {
        self.new_document();
        let source =
            self.sheet
                .place_pinned_with_value("V", Point::new(12, 23), definition("V").0, "10");
        self.sheet
            .place_pinned_with_value("R", Point::new(28, 12), definition("R").0, "1k");
        let resistor =
            self.sheet
                .place_pinned_with_value("R", Point::new(44, 23), definition("R").0, "1k");
        self.sheet.select(resistor, false);
        self.sheet.rotate_selection(true);
        self.sheet
            .place_pinned("GND", Point::new(44, 36), definition("GND").0);
        for (from, to) in [
            ((12, 20), (12, 12)),
            ((12, 12), (25, 12)),
            ((31, 12), (44, 12)),
            ((44, 12), (44, 20)),
            ((44, 26), (44, 36)),
            ((12, 26), (12, 36)),
            ((12, 36), (44, 36)),
        ] {
            self.sheet.draw_wire(
                Point::new(from.0, from.1),
                Point::new(to.0, to.1),
                WireKind::Wire,
            );
        }
        self.sheet.select(source, false);
        // Start a single undo history at the supplied example.
        self.sheet = Sheet::holding(self.sheet.project_document());
        self.refresh_automatic_rules();
        self.snapshot()
    }
}

fn has_extension(path: &Path, extension: &str) -> bool {
    path.extension()
        .is_some_and(|actual| actual.eq_ignore_ascii_case(extension))
}

fn selected_ids(document: &Document) -> Vec<u32> {
    document
        .parts()
        .iter()
        .map(|part| part.id)
        .chain(document.wires().iter().map(|wire| wire.id))
        .chain(document.shapes().iter().map(|shape| shape.id))
        .chain(document.notes().iter().map(|note| note.id))
        .chain(document.title_blocks().iter().map(|b| b.id))
        .chain(document.pictures().iter().map(|picture| picture.id))
        .chain(document.virtual_label_ids())
        .filter(|id| document.is_selected(*id))
        .map(Id::number)
        .collect()
}

fn selected_unlocked_component(document: &Document, id: u32) -> Result<&Part, String> {
    if selected_ids(document) != [id] {
        return Err("Select one component to edit its properties.".into());
    }
    document
        .parts()
        .iter()
        .find(|part| part.id.number() == id && !part.locked)
        .ok_or_else(|| "Select one unlocked component to edit its properties.".into())
}

fn drag_part_or_shape(
    sheet: &mut Sheet,
    id: u32,
    from: Point,
    to: Point,
    selected: &[u32],
    bodies: Option<&routing::Bodies>,
) -> Result<(), String> {
    let document = sheet.document();
    let (target, anchor) =
        if let Some(shape) = document.shapes().iter().find(|s| s.id.number() == id) {
            (shape.id, shape.from)
        } else if document.virtual_label_id(id).is_some() {
            let label = document
                .virtual_connections()
                .0
                .into_iter()
                .find(|v| v.id.number() == id)
                .ok_or("The label no longer exists")?;
            (label.id, label.at)
        } else {
            let part = document
                .parts()
                .iter()
                .find(|part| part.id.number() == id)
                .ok_or("The dragged item no longer exists")?;
            if part.locked {
                return Err("The component is locked and cannot be dragged".into());
            }
            (part.id, part.at)
        };
    if anchor != from {
        return Err("The item changed during the drag".into());
    }
    let dx =
        to.x.checked_sub(from.x)
            .ok_or("Drag exceeds the document coordinate range")?;
    let dy =
        to.y.checked_sub(from.y)
            .ok_or("Drag exceeds the document coordinate range")?;
    drag_selection(sheet, target, selected, dx, dy, bodies)
}

fn drag_picture(
    sheet: &mut Sheet,
    id: u32,
    from: [f64; 2],
    dx: i32,
    dy: i32,
    selected: &[u32],
) -> Result<(), String> {
    let picture = sheet
        .document()
        .pictures()
        .iter()
        .find(|picture| picture.id.number() == id)
        .ok_or("The dragged picture no longer exists.")?;
    if picture.grid_anchor().map(f64::to_bits) != from.map(f64::to_bits) {
        return Err("The picture changed during the drag.".into());
    }
    drag_selection(sheet, picture.id, selected, dx, dy, None)
}

fn drag_selection(
    sheet: &mut Sheet,
    id: Id,
    selected: &[u32],
    dx: i32,
    dy: i32,
    bodies: Option<&routing::Bodies>,
) -> Result<(), String> {
    if selected != selected_ids(sheet.document()) {
        return Err("The selection changed during the drag".into());
    }
    if !sheet.document().is_selected(id) {
        sheet.select(id, false);
    }
    move_selection(sheet, dx, dy, bodies)
}

fn move_selection(
    sheet: &mut Sheet,
    dx: i32,
    dy: i32,
    bodies: Option<&routing::Bodies>,
) -> Result<(), String> {
    validate_movement(sheet, dx, dy)?;
    if let Some(bounds) = bodies {
        return sheet.move_connected(dx, dy, bounds);
    }
    sheet.move_selection(dx, dy);
    Ok(())
}

fn place_marker(
    sheet: &mut Sheet,
    kind: NoteKind,
    at: Point,
    reference: Point,
) -> Result<(), String> {
    if kind == NoteKind::Text {
        return Err("Choose an input or output marker".into());
    }
    if at != reference && sheet.place_analysis_marker(kind, at, reference).is_none() {
        return Err("All 100 output marker slots are in use".into());
    }
    Ok(())
}

fn validate_movement(sheet: &Sheet, dx: i32, dy: i32) -> Result<(), String> {
    if !sheet.pictures_fit_movement(dx, dy) {
        return Err("Movement exceeds the native picture coordinate range.".into());
    }
    let document = sheet.document();
    if document.has_virtual_labels() {
        for label in document.virtual_connections().0 {
            if document.is_selected(label.id) || document.is_selected(label.end.id) {
                for at in [label.at, label.offset] {
                    if at.x.checked_add(dx).is_none() || at.y.checked_add(dy).is_none() {
                        return Err("Label movement exceeds the document coordinate range.".into());
                    }
                }
            }
        }
    }
    let places = document
        .parts()
        .iter()
        .filter(|part| document.is_selected(part.id) && !part.locked)
        .map(|part| part.at)
        .chain(
            document
                .wires()
                .iter()
                .filter(|wire| document.is_selected(wire.id))
                .flat_map(|wire| [wire.from, wire.to]),
        )
        .chain(
            document
                .shapes()
                .iter()
                .filter(|shape| document.is_selected(shape.id))
                .flat_map(|shape| [shape.from, shape.to]),
        )
        .chain(
            document
                .notes()
                .iter()
                .filter(|note| document.is_selected(note.id))
                .flat_map(|note| {
                    std::iter::once(note.at).chain(note.marker.map(|marker| marker.reference))
                }),
        );
    for at in places {
        if at.x.checked_add(dx).is_none() || at.y.checked_add(dy).is_none() {
            return Err("Movement exceeds the document coordinate range".into());
        }
    }
    Ok(())
}

fn draft_layout_supported(part: &Part) -> bool {
    tiara_circuit::draft_symbols::for_part(part).is_some()
}

fn definition(kind: &str) -> (Vec<Pin>, &'static str) {
    let pins = tiara_circuit::draft_symbols::definition(kind).map_or_else(Vec::new, draft_pins);
    (pins, default_value(kind))
}

fn draft_pins(definition: &tiara_circuit::draft_symbols::Definition) -> Vec<Pin> {
    definition
        .pins
        .iter()
        .map(|pin| {
            let terminal = Pin::new(&pin.name, Point::new(pin.x, pin.y));
            if definition.instrument.is_some() && pin.x > 0 {
                terminal.facing(tiara_circuit::ddb_device::Facing::Right)
            } else {
                terminal
            }
        })
        .collect()
}

fn default_value(kind: &str) -> &'static str {
    match kind {
        "R" | "ImpedanceMeter" | "LcrMeter" => "1k",
        "C" => "100n",
        "L" | "I" => "1m",
        "V" => "10",
        // Keep the implicit reference on old drafts and stock TSC ground.
        "GND" => "",
        _ => tiara_circuit::draft_symbols::power_default(kind).unwrap_or_default(),
    }
}

#[cfg(test)]
mod current_source_tests;
#[cfg(test)]
mod diode_tests;
#[cfg(test)]
mod draft_meter_tests;
#[cfg(test)]
mod editor_tests;
#[cfg(test)]
mod generator_placement_tests;
#[cfg(test)]
mod net_names_tests;
#[cfg(test)]
mod output_path_tests;
#[cfg(test)]
mod power_marker_tests;
#[cfg(test)]
mod project_curves;
#[cfg(test)]
mod renumber_tests;
#[cfg(test)]
mod speaker_tests;
#[cfg(test)]
mod virtual_connection_tests;
