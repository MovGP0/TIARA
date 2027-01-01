import DockCommand from "./docking/commands.json";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { InstrumentPort } from "./instruments/types";
import type { LessonAction, LessonState } from "./lessons/types";
import type { LogicAnalysis, LogicInput } from "./logic-design/types";
import type { DtbFilter, FilterPreview, FilterSpec } from "./filter-design/settings";
import type { DesignPreview, DesignSession } from "./design-tool/types";
import type { FileAction, PythonMode, PythonSession, RunReport, ScriptFile, ScriptFont } from "./python-shell/types";
import type { Action as SerialAction, MonitorInfo, Reply as SerialReply } from "./serial-monitor/types";
import type { PreferencesPort } from "./instruments/preferenceTypes";
import type { InteractiveMode, InteractiveOwner, InteractivePort, InteractiveStatus } from "./interactive/types";
import type { ExamAction, PictureProperties, PicturePropertyInfo, PulseDraft, PulseLevel, PulseRow, StorageStartup } from "./types";

export function examManager(owner: string, token: string | null, action: ExamAction): Promise<Snapshot>
{
  if (action.type === "mapHardware")
  {
    return requireNative("map_exam_fault", { action: { owner, token, mask: action.mask, reservation: action.reservation } });
  }
  return requireNative("exam_manager", { owner, token, action });
}

export interface FaultMapping
{
  mask: number;
  device: string | null;
  reservation: string | null;
  unavailable: string | null;
}

export function readFaultMapping(owner: string, token: string): Promise<FaultMapping>
{
  return requireNative("read_fault_mapping", { action: { owner, token } });
}

export function lesson(owner: string, token: string | null, action: LessonAction): Promise<LessonState | null>
{
  return requireNative("lesson", { owner, token, action });
}

export const instrumentPort: InstrumentPort = action => requireNative("instrument_action", { action });
export const instrumentPreferences: PreferencesPort = action => requireNative("instrument_preferences", { action });
export const multimeterCharacteristics = (request: import("./instruments/characteristics").SweepRequest) =>
  requireNative<import("./instruments/characteristics").Curve[]>("multimeter_characteristics", { request });

export const interactivePort: InteractivePort =
{
  read: () => requireNative<InteractiveStatus>("interactive_status"),
  start: (owner: InteractiveOwner) => requireNative<InteractiveStatus>("interactive_start", { ...owner }),
  stop: (owner: InteractiveOwner) => requireNative<InteractiveStatus>("interactive_stop", { ...owner }),
  mode: (mode: InteractiveMode, owner: InteractiveOwner) => requireNative<InteractiveStatus>("interactive_mode", { mode, ...owner }),
  tick: (session: string) => requireNative<InteractiveStatus>("interactive_tick", { session }),
};
import type { MaterialsReport, MaterialsSettings } from "./bill-of-materials/types";
import type { FinderChoice, FinderInfo, FinderSelection, MatchPosition } from "./find-component/types";
import type { PageChange, PageInfo } from "./page-setup/types";
import type { PrintLayout, PrintMeasurement, PrintPreviewInfo } from "./print-preview/types";
import type { SpiceExportInfo, SpiceExportOptions } from "./spice-export/types";
import type { SpiceCommandAction, SpiceCommandInfo, SpiceCommandRow, SpiceExecutionReport } from "./spice-command-editor/types";
import type { DrawingPreferencesAction, DrawingPreferencesInfo, DrawingPreferencesReply } from "./drawing-preferences/types";
import type { SchematicEditorOptions } from "./editor-options/EditorOptionsDialog";
import type { Scheme } from "./editor-options/colorSchemes";
import type { AnalysisParameterAction, AnalysisParametersInfo } from "./analysis-parameters/types";
import type { ExplorerAction, ExplorerReply } from "./component-explorer/types";
import type { ConverterAction, ConverterReply } from "./converters/types";
import type { GlobalParameterAction, GlobalParameterInfo, GlobalParameterReply } from "./global-parameters/types";
import type { TextInsertionAction, TextInsertionInfo } from "./insert-text/types";
import type { EquationText, TextFormat } from "./formatted-text/types";
import { ensureEquationFonts } from "./formatted-text/font-runtime";
import { prepareTextPreview } from "./insert-text/preview";
import type { AnalysisOptionsAction, AnalysisOptionsReply } from "./analysis-options/types";
import type { HardwareAction, HardwareInfo, MeasurementAction, MeasurementReply } from "./measurement-options/types";
import type { FpgaProjectAction, FpgaProjectFiles, FpgaProjectInfo } from "./fpga-project/types";
import type { BatchDialogInfo, BatchIssue, BatchReport, BatchSettings } from "./batch-simulation/types";
import type { NoiseDialogInfo, NoiseSettings } from "./noise-analysis/types";
import type { NetlistEditorAction, NetlistEditorInfo, NetlistPrinterSetupRequest } from "./netlist-editor/types";

export async function openSpiceCommands(owner: string, at: Point): Promise<SpiceCommandInfo>
{
  return requireNative("open_spice_commands", { owner, at });
}

export async function changeSpiceCommands(session: string, action: SpiceCommandAction): Promise<Snapshot | null>
{
  return requireNative("change_spice_commands", { session, action });
}

export async function executeSpiceCommands(session: string, rows: SpiceCommandRow[]): Promise<SpiceExecutionReport>
{
  return requireNative("execute_spice_commands", { session, rows });
}

export async function netlistPrinterSetup(request: NetlistPrinterSetupRequest): Promise<void>
{
  return requireNative("netlist_printer_setup", { request });
}
export async function netlistPrint(request: import("./netlist-editor/types").NetlistPrintRequest): Promise<void>
{
  await requireNative<"cancelled" | "submitted">("netlist_print", { request });
}

export async function dockNetlistEditor(session: string | null, owner: string, docked: boolean): Promise<boolean>
{
  return requireNative("dock_netlist_editor", { session, owner, docked });
}
export async function netlistEditorDialog(action: NetlistEditorAction): Promise<NetlistEditorInfo | null>
{
  return requireNative("netlist_editor_dialog", { action });
}
export async function onNetlistExitRequested(callback: (info: NetlistEditorInfo) => void): Promise<() => void>
{
  return native ? listen<NetlistEditorInfo>("tiara:netlist-close-before-exit", (event) => callback(event.payload)) : () => {};
}

export async function analysisOptionsDialog(action: AnalysisOptionsAction): Promise<AnalysisOptionsReply>
{
  return requireNative("analysis_options_dialog", { action });
}
export async function measurementOptions(action: MeasurementAction): Promise<MeasurementReply>
{
  return requireNative("measurement_options", { action });
}
export async function measurementHardware(action: HardwareAction): Promise<HardwareInfo>
{
  return requireNative("measurement_hardware", { action });
}
export function fpgaProject(action: Extract<FpgaProjectAction, { type: "open" }>): Promise<FpgaProjectInfo>;
export function fpgaProject(action: Exclude<FpgaProjectAction, { type: "open" }>): Promise<FpgaProjectFiles | null>;
export function fpgaProject(action: FpgaProjectAction): Promise<FpgaProjectInfo | FpgaProjectFiles | null>
{
  return requireNative("fpga_project", { action });
}
export async function helpAnalysisOptions(session: string): Promise<void>
{
  return requireNative("help_analysis_options", { session });
}
export async function selectAnalysisFolder(session: string, folder: import("./analysis-options/types").Folder): Promise<AnalysisOptionsReply>
{
  return requireNative("select_atmel_studio_folder", { session, folder });
}

export async function openInsertText(owner: string, at: Point): Promise<TextInsertionInfo>
{
  return requireNative("open_insert_text", { owner, at });
}
export async function openEditText(owner: string, id: number): Promise<TextInsertionInfo>
{
  return requireNative("open_edit_text", { owner, id });
}
/** Returns the menu command for an internal action, or null after opening a web link. */
export async function openSchematicLink(owner: string, id: number, destination: string): Promise<string | null>
{
  return requireNative("open_schematic_link", { owner, id, destination });
}
export async function openTextEquation(session: string): Promise<string | null>
{
  return requireNative("open_text_equation", { session });
}
export async function selectTextSaveAs(session: string, body: string): Promise<string | null>
{
  return requireNative("select_text_save_as", { session, body });
}
export async function writeTextEquation(session: string, handle: string): Promise<void>
{
  return requireNative("write_text_equation", { session, handle });
}
export async function changeInsertText(session: string, action: TextInsertionAction): Promise<Snapshot | null>
{
  if (action.type === "acceptEquation" || (action.type === "acceptStyled" && action.format === "Tina"))
  {
    await previewInsertText(session, action.body, "Tina");
  }
  return requireNative("change_insert_text", { session, action });
}
export async function previewInsertText(session: string, body: string, format: TextFormat): Promise<EquationText>
{
  return prepareTextPreview(() => requireNative("preview_insert_text", { session, body, format }), ensureEquationFonts);
}
export async function helpInsertText(session: string): Promise<void>
{
  return requireNative("help_insert_text", { session });
}
export async function copyInsertText(session: string, text: string): Promise<void>
{
  return requireNative("copy_insert_text", { session, text });
}
export async function pasteInsertText(session: string): Promise<string | null>
{
  return requireNative("paste_insert_text", { session });
}

export async function openGlobalParameters(attached?: number): Promise<GlobalParameterInfo>
{
  return requireNative("open_global_parameters", attached === undefined ? undefined : { attached });
}
export async function changeGlobalParameters(session: string, action: GlobalParameterAction): Promise<GlobalParameterReply>
{
  return requireNative("change_global_parameters", { session, action });
}

export async function converterDialog(action: ConverterAction): Promise<ConverterReply> { return requireNative("converter_dialog", { action }); }
export async function backAnnotate(): Promise<{ document: Snapshot; message: string | null; changed: boolean }> { return requireNative("back_annotate"); }
import type { LtspiceImportAction, LtspiceImportReply } from "./ltspice-import/types";

export async function ltspiceImport(action: LtspiceImportAction): Promise<LtspiceImportReply> { return requireNative("ltspice_import", { action }); }
export async function tinaLibraryImport(action: import("./tina-import/types").TinaImportAction): Promise<import("./tina-import/types").TinaImportReply>
{
  return requireNative("tina_library_import", { action });
}

export async function componentBar(action: import("./component-bar/types").Action): Promise<import("./component-bar/types").Reply>
{
  return requireNative("component_bar", { action });
}
export async function componentExplorer(action: ExplorerAction): Promise<ExplorerReply> { return requireNative("component_explorer", { action }); }

export async function openAnalysisParameters(): Promise<AnalysisParametersInfo> { return requireNative("open_analysis_parameters"); }
export async function parameterPreset(request: {
  session: string; command: "open" | "save" | "saveAs"; values: string[]; description: string; restoreDefaults: boolean;
}): Promise<AnalysisParametersInfo | null>
{
  return requireNative("analysis_parameter_preset", { request });
}
export async function changeAnalysisParameters(session: string, action: AnalysisParameterAction): Promise<Snapshot>
{
  return requireNative("change_analysis_parameters", { session, action });
}

export async function openDrawingPreferences(): Promise<DrawingPreferencesInfo> { return requireNative("open_drawing_preferences"); }
export async function changeDrawingPreferences(session: string, action: DrawingPreferencesAction): Promise<DrawingPreferencesReply>
{
  return requireNative("change_drawing_preferences", { session, action });
}

export async function openSpiceExport(): Promise<SpiceExportInfo>
{
  return requireNative("open_spice_export");
}
export async function closeSpiceExport(session: string): Promise<void>
{
  return requireNative("close_spice_export", { session });
}
export async function exportSpice(session: string, options: SpiceExportOptions, onProgress: (caption: string | null) => void): Promise<string | null>
{
  let active = true;
  const stop = await listen<{ session: string; caption: string | null }>("tiara:spice-export-progress", (event) =>
  {
    if (active && event.payload.session === session) { onProgress(event.payload.caption); }
  });
  try { return await requireNative("export_spice", { session, options }); }
  finally { active = false; stop(); }
}

export async function readSchematicLock(): Promise<boolean> { return requireNative("schematic_locked"); }
export async function toggleSchematicLock(): Promise<boolean> { return requireNative("toggle_schematic_lock"); }

export async function readAutoWire(): Promise<boolean>
{
  return requireNative(DockCommand.AutoWire);
}
export async function toggleAutoWire(): Promise<boolean>
{
  return requireNative("toggle_auto_wire");
}

export async function readPageLayout(): Promise<boolean> { return requireNative("page_layout"); }
export type PcbLibraryCommand =
  "TINAPCB1" | "AltiumPCBProject1" | "ORCADPCB1" | "PCADPCB1" |
  "PROTELPCB1" | "REDACPCB1" | "TANGOPCB1" | "EDSPCB1";
export async function readPcbLibrary(): Promise<string> { return requireNative("pcb_library"); }
export async function selectPcbLibrary(command: PcbLibraryCommand): Promise<string> { return requireNative("select_pcb_library", { command }); }
export async function readWireIds(): Promise<boolean> { return requireNative("wire_ids"); }
export async function steadyStateDialog(action: import("./steady-state-analysis/types").SteadyStateAction): Promise<import("./steady-state-analysis/types").SteadyStateReply>
{
  return requireNative("steady_state_dialog", { action });
}
export async function interactiveOptionsDialog(action: import("./interactive-options/types").InteractiveOptionsAction): Promise<import("./interactive-options/types").InteractiveOptionsReply>
{
  return requireNative("interactive_options_dialog", { action });
}
export async function helpInteractiveOptions(session: string): Promise<void>
{
  return requireNative("help_interactive_options", { session });
}
export async function analysisModeDialog(action: import("./analysis-mode/types").AnalysisModeAction): Promise<import("./analysis-mode/types").AnalysisModeInfo | null>
{
  return requireNative("analysis_mode_dialog", { action });
}
export async function helpAnalysisMode(session: string, revision: number): Promise<void>
{
  return requireNative("help_analysis_mode", { session, revision });
}
export async function lastComponent(owner: string): Promise<import("./lastComponent").LastComponentChoice>
{
  return requireNative("last_component", { owner });
}
export type AnalysisSwitch = "faults" | "stress" | "powerDissipation" | "mcuDebugger" | "hdlDebugger" | "fastAnalytic";
export async function analysisSwitch(switchName: AnalysisSwitch, toggle = false): Promise<boolean>
{
  return requireNative("analysis_switch", { switch: switchName, toggle });
}
export async function toggleWireIds(): Promise<boolean> { return requireNative("toggle_wire_ids"); }
export async function readLanguage(): Promise<string> { return requireNative("editor_language"); }
export async function readSchematicEditorOptions(): Promise<SchematicEditorOptions> { return requireNative("schematic_editor_options"); }
export type EditorFolder = "settings" | "privateCatalog" | "sharedCatalog" | "temporary";
export function readEditorFolders(): Promise<Record<EditorFolder, string>> { return requireNative("editor_folders"); }
export function editorFolderAction(folder: EditorFolder, action: "copy" | "open"): Promise<void>
{
  return requireNative("editor_folder_action", { request: { folder, action } });
}
export async function setSchematicEditorOptions(options: SchematicEditorOptions): Promise<void> { return requireNative("set_schematic_editor_options", { options }); }
export async function saveEditorColorSchemes(definitions: Scheme[]): Promise<void> { return requireNative("save_editor_color_schemes", { definitions }); }
export async function helpEditorOptions(): Promise<void> { return requireNative("help_editor_options"); }
export type LanguageCommand =
  "mnNative" | "mnLanguage.zh-Hans" | "mnLanguage.zh-Hant" |
  "mnLanguage.fr" | "mnLanguage.de" | "mnLanguage.hu" | "mnLanguage.ja" |
  "mnLanguage.pt" | "mnLanguage.ru" | "mnLanguage.es";
export async function selectLanguage(command: LanguageCommand): Promise<string> { return requireNative("select_editor_language", { command }); }
export async function selectNormalView(): Promise<boolean> { return requireNative("select_normal_view"); }
export async function select2DView(): Promise<void>
{
  return requireNative("select_schematic_view", { command: "mn2DView" });
}
export async function selectPageLayoutView(): Promise<boolean> { return requireNative("select_page_layout_view"); }

export async function openPrintPreview(): Promise<PrintPreviewInfo>
{
  return requireNative("open_print_preview");
}
export async function layoutPrintPreview(session: string, measured: PrintMeasurement[]): Promise<PrintLayout>
{
  return requireNative("layout_print_preview", { session, measured });
}
export async function validatePrintPreview(session: string, revision: string): Promise<void>
{
  return requireNative("validate_print_preview", { session, revision });
}
export async function closePrintPreview(session: string): Promise<void>
{
  return requireNative("close_print_preview", { session });
}

export async function readPageSetup(): Promise<PageInfo>
{
  return requireNative("page_setup");
}
export async function changePageSetup(change: PageChange): Promise<PageInfo>
{
  return requireNative("change_page_setup", { change });
}

import type { CataloguePage, CatalogueQuery, ComponentProperties, Edit, GeneratorPreview, GeneratorSignal, LibrarySnapshot, ModelPreview, Point, PwlSourceFile, Snapshot, WavSourceFile } from "./types";
import { emptySnapshot } from "./types";
import type { AnalysisRequest, AnalysisRun, AnalysisStatus, ResultPageAction } from "./analysis";
import type { NodalProbeTarget, NodalVoltageReading } from "./nodal-probe";
import { emptyAnalysis } from "./analysis";
import type { CurvePresentation, DefaultChange, DrawingKind, PlotPen, ResultDefaults } from "./analysis-results/presentation";
import type { AxisFont, AxisPresentation } from "./analysis-results/axes";
import type { ArchiveTextAction, ResultTextDraft } from "./analysis-results/resultText";
import type { SeriesCalculation, SeriesDialogInfo, SeriesSettings, SeriesSource } from "./fourier-series/types";
import type { SpectrumDialogInfo, SpectrumSettings } from "./fourier-spectrum/FrequencySpectrumDialog";
import type { RulesOptions, RulesReport } from "./electrical-rules-check/types";
import type { SymbolicReport } from "./symbolic-analysis/types";
import type { AcOptimizationDraft, AcOptimizationInfo, AcOptimizationReport, OptimizationReport } from "./optimization/types";
import type { TemperatureOptimizationDraft, TemperatureOptimizationInfo } from "./optimization/types";
import type { ApplicationInfo } from "./about-box/types";

export async function openMaterials(): Promise<MaterialsReport>
{
  return requireNative("open_materials");
}
export async function createMaterials(session: string, settings: MaterialsSettings): Promise<MaterialsReport>
{
  return requireNative("create_materials", { session, settings });
}
export async function closeMaterials(session: string): Promise<void>
{
  return requireNative("close_materials", { session });
}
export async function exportMaterials(session: string, revision: string): Promise<string | null>
{
  return requireNative("export_materials", { session, revision });
}
export async function validateMaterialsPrint(session: string, revision: string): Promise<void>
{
  return requireNative("validate_materials_print", { session, revision });
}
export async function materialsHelp(): Promise<void>
{
  return requireNative("help_materials");
}

export async function openFinder(): Promise<FinderInfo>
{
  return requireNative("open_finder");
}
export async function changeFinderInput(session: string, query: string, position: MatchPosition | null): Promise<FinderInfo>
{
  return requireNative("change_finder_input", { session, query, position });
}
export async function searchFinder(session: string): Promise<FinderInfo>
{
  return requireNative("search_finder", { session });
}
export async function selectFinder(session: string, revision: string, action: FinderSelection): Promise<FinderInfo>
{
  return requireNative("select_finder", { session, revision, action });
}
export async function finderKey(session: string, revision: string, key: string, nowMs: number): Promise<FinderInfo>
{
  return requireNative("finder_key", { session, revision, key, nowMs });
}
export async function insertFinder(session: string, revision: string): Promise<FinderChoice>
{
  return requireNative("insert_finder", { session, revision });
}
export async function closeFinder(session: string): Promise<void>
{
  return requireNative("close_finder", { session });
}
export async function exportFinder(session: string): Promise<string | null>
{
  return requireNative("export_finder", { session });
}
export async function finderHelp(): Promise<void>
{
  return requireNative("help_finder");
}

export async function readApplicationInfo(): Promise<ApplicationInfo> { return requireNative("application_info"); }
export async function openSourceRepository(): Promise<void> { return requireNative("open_source_repository"); }

export async function dcOptimization(): Promise<OptimizationReport> { return requireNative("dc_optimization"); }
export async function openTemperatureOptimization(): Promise<TemperatureOptimizationInfo> { return requireNative("open_temperature_optimization"); }
export async function cancelTemperatureOptimization(session: string): Promise<void> { return requireNative("cancel_temperature_optimization", { session }); }
export async function temperatureOptimization(session: string, draft: TemperatureOptimizationDraft): Promise<OptimizationReport>
{
  return requireNative("temperature_optimization", { session, draft });
}
export async function openAcOptimization(): Promise<AcOptimizationInfo> { return requireNative("open_ac_optimization"); }
export async function cancelAcOptimization(session: string): Promise<void> { return requireNative("cancel_ac_optimization", { session }); }
export async function acOptimization(session: string, draft: AcOptimizationDraft): Promise<AcOptimizationReport> { return requireNative("ac_optimization", { session, draft }); }

export async function checkElectricalRules(): Promise<RulesReport> { return requireNative("check_electrical_rules"); }
export async function changeRulesOptions(options: RulesOptions): Promise<void> { return requireNative("change_rules_options", { options }); }
export async function closeElectricalRules(): Promise<void> { return requireNative("close_electrical_rules"); }
export async function selectRulesResult(session: string, index: number): Promise<Snapshot> { return requireNative("select_rules_result", { session, index }); }
export async function leaveMacroScope(): Promise<Snapshot> { return requireNative("leave_macro_scope"); }
export async function enterMacroScope(): Promise<Snapshot> { return requireNative("enter_macro_scope"); }
export async function exportMacro(): Promise<string | null> { return requireNative("export_macro"); }
export async function symbolicTransfer(): Promise<SymbolicReport>
{
  return requireNative("symbolic_transfer");
}
export async function polesAndZeros(): Promise<SymbolicReport> { return requireNative("poles_and_zeros"); }
export async function algebraicTransfer(): Promise<SymbolicReport> { return requireNative("algebraic_transfer"); }
export async function symbolicDc(): Promise<SymbolicReport> { return requireNative("symbolic_dc"); }
export async function semiSymbolicDc(): Promise<SymbolicReport> { return requireNative("semi_symbolic_dc"); }
export async function symbolicTransient(): Promise<SymbolicReport> { return requireNative("symbolic_transient"); }
export async function currentSymbolicExpression(): Promise<string | null> { return requireNative("current_symbolic_expression"); }
export async function openEquationDocument(): Promise<string | null> { return requireNative("open_equation_document"); }
export async function saveEquationDocument(source: string): Promise<boolean> { return requireNative("save_equation_document", { source }); }
export async function exportEquationDrawing(frame: Uint8Array): Promise<string | null> { return requireNative("export_equation_drawing", frame); }
export async function copyEquationDrawing(frame: Uint8Array): Promise<boolean> { return requireNative("copy_equation_drawing", frame); }
export async function helpEquationEditor(): Promise<void> { return requireNative("help_equation_editor"); }
export interface InterpreterResult
{
  output: string;
  diagnostic?: { message: string; line: number; column: number };
  analysis?: AnalysisStatus;
  proposal?: InterpreterProposal;
}
export interface InterpreterProposal { id: string; changes: DesignPreview["changes"] }
export interface NumericalControls
{
  notation: number;
  angle: number;
  complex: number;
  imaginary: number;
  precision: string;
  differentiationStep: string;
  integrationSubdivisions: string;
  allowComponentValues: boolean;
}
export interface NumericalInfo { session: string; controls: NumericalControls }
export function openNumericalFormat(owner?: string): Promise<NumericalInfo>
{
  return requireNative("open_numerical_format", owner === undefined ? {} : { owner });
}
export function changeNumericalFormat(session: string, controls: NumericalControls | null, owner?: string):
  Promise<{ changed: boolean; permissionChanged: boolean; error?: string }>
{
  return requireNative("change_numerical_format", { session, controls, ...(owner === undefined ? {} : { owner }) });
}
export function applyInterpreterValues(id: string): Promise<Snapshot>
{
  return requireNative("apply_interpreter_values", { id });
}
export function discardInterpreterValues(id: string): Promise<void>
{
  return requireNative("discard_interpreter_values", { id });
}
export interface InterpreterSymbol
{
  name: string;
  origin: string;
  value?: number;
  parameter?: string;
  error?: string;
}
export async function interpreterSymbols(): Promise<InterpreterSymbol[]> { return requireNative("interpreter_symbols"); }
export async function testInterpreterSignal(session: string, source: string, start: number, end: number, subdivisions: number): Promise<[number, number][]>
{
  return requireNative("test_interpreter_signal", { session, source, start, end, subdivisions });
}
export async function openInterpreterDrawing(): Promise<DrawingPreferencesInfo> { return requireNative("open_interpreter_drawing"); }
export async function changeInterpreterDrawing(session: string, action: DrawingPreferencesAction): Promise<DrawingPreferencesReply>
{
  return requireNative("change_interpreter_drawing", { session, action });
}
export async function openInterpreter(): Promise<{ source: string; path: string } | null> { return requireNative("open_interpreter"); }
export async function saveInterpreter(source: string, saveAs: boolean): Promise<string | null>
{
  return requireNative("save_interpreter", { source, saveAs });
}
export async function newInterpreter(): Promise<void> { return requireNative("new_interpreter"); }
export async function interpreterDirty(dirty: boolean): Promise<void> { return requireNative("interpreter_dirty", { dirty }); }
export async function runInterpreter(source: string, evaluate: boolean): Promise<InterpreterResult>
{
  return requireNative("run_interpreter", { source, evaluate });
}
export async function stopInterpreter(): Promise<void> { return requireNative("stop_interpreter"); }
export async function helpInterpreter(): Promise<void> { return requireNative("help_interpreter"); }
export async function translateEquation(source: string): Promise<string> { return requireNative("translate_equation", { source }); }
export interface EquationCapabilities { nativeClipboard: boolean; mathcad: boolean }
export async function equationCapabilities(): Promise<EquationCapabilities> { return requireNative("equation_capabilities"); }
export async function exportEquationMathcad(source: string): Promise<string | null> { return requireNative("export_equation_mathcad", { source }); }
export async function rulesHelp(): Promise<void> { return requireNative("help_rules"); }

export async function readComponentProperties(id: number): Promise<ComponentProperties> { return requireNative("component_properties", { id }); }
export interface PwlOptions {
  text: string;
  scales: [string, string];
  explicitRepeat: boolean;
}

export async function pwlSignalOptions(text: string, scales: [string, string] | null): Promise<PwlOptions>
{
  return requireNative("pwl_signal_options", { text, scales });
}

export async function previewComponentSignal(session: string, bias: string, generatorSignal: GeneratorSignal): Promise<GeneratorPreview>
{
  return requireNative("preview_component_signal", { session, bias, generatorSignal });
}
/** Samples a draft source SPICE value for `duration` seconds; the native side validates every field. */
export async function previewDraftSource(session: string, value: string, duration: string): Promise<GeneratorPreview>
{
  return requireNative("preview_draft_source", { session, value, duration });
}
export async function openPwlSignal(session: string): Promise<PwlSourceFile | null>
{
  return requireNative("open_pwl_signal", { session });
}
export async function openPsgFile(session: string): Promise<{ name: string; rows: PulseRow[] } | null>
{
  return requireNative("open_psg_file", { session });
}
export async function savePsgFile(session: string, rows: PulseRow[]): Promise<string | null>
{
  return requireNative("save_psg_file", { session, rows });
}
export async function openWavSignal(session: string, absolute: boolean): Promise<WavSourceFile | null>
{
  return requireNative("open_wav_signal", { session, absolute });
}
export async function convertWavSignalPath(session: string, path: string, absolute: boolean): Promise<string>
{
  return requireNative("convert_wav_signal_path", { session, path, absolute });
}
export async function readWavSignalAudio(session: string, path: string, absolute: boolean): Promise<ArrayBuffer>
{
  return requireNative("read_wav_signal_audio", { session, path, absolute });
}
export async function savePwlSignal(session: string, text: string, saveAs: boolean, repeatEntire: boolean): Promise<string | null>
{
  return requireNative("save_pwl_signal", { session, text, saveAs, repeatEntire });
}
export async function applyComponentProperties(session: string, label: string, value: string,
  generatorSignal?: GeneratorSignal, storageStartup?: StorageStartup, digitalPulse?: PulseDraft, switchHigh?: boolean,
  speakerIo?: ComponentProperties["speaker_io"], fault?: ComponentProperties["fault"],
  bomParameters?: ComponentProperties["bom_parameters"], moduleName?: string): Promise<Snapshot>
{
  return requireNative("apply_component_properties", { session, label, value,
    ...(generatorSignal && { generatorSignal }), ...(storageStartup && { storageStartup }), ...(digitalPulse && { digitalPulse }),
    ...(switchHigh !== undefined && { switchHigh }), ...(speakerIo !== undefined && { speakerIo }),
    ...(fault !== undefined && { fault }), ...(bomParameters && { bomParameters }),
    ...(moduleName !== undefined && { moduleName }) });
}
export async function cancelComponentProperties(session: string): Promise<void> { return requireNative("cancel_component_properties", { session }); }

export async function openFourierSeries(source?: SeriesSource): Promise<SeriesDialogInfo> { return requireNative("open_fourier_series", { source: source ?? null }); }
export async function calculateFourierSeries(session: string, settings: SeriesSettings): Promise<SeriesCalculation> { return requireNative("calculate_fourier_series", { session, settings }); }
export async function drawFourierSeries(session: string, calculation: string): Promise<AnalysisStatus> { return requireNative("draw_fourier_series", { session, calculation }); }
export async function cancelFourierSeries(session: string): Promise<void> { return requireNative("cancel_fourier_series", { session }); }
export async function openFourierSpectrum(source?: SeriesSource): Promise<SpectrumDialogInfo> { return requireNative("open_fourier_spectrum", { source: source ?? null }); }
export async function runFourierSpectrum(session: string, settings: SpectrumSettings): Promise<AnalysisStatus> { return requireNative("run_fourier_spectrum", { session, settings }); }
export async function cancelFourierSpectrum(session: string): Promise<void> { return requireNative("cancel_fourier_spectrum", { session }); }

export async function validateAxisPresentation(presentation: AxisPresentation): Promise<AxisPresentation> { return requireNative("validate_axis_presentation", { presentation }); }
export async function chooseAxisFont(font: AxisFont, themeColor: string): Promise<AxisFont | null> { return requireNative("choose_axis_font", { font, themeColor }); }

export async function readResultDefaults(): Promise<ResultDefaults> { return requireNative("result_defaults"); }
export async function changeResultDefaults(change: DefaultChange): Promise<ResultDefaults> { return requireNative("change_result_defaults", { change }); }
export async function validateCurvePresentation(presentation: CurvePresentation): Promise<CurvePresentation> { return requireNative("validate_curve_presentation", { presentation }); }
export async function readResultDrawingPen(kind: DrawingKind): Promise<PlotPen> { return requireNative("result_drawing_pen", { kind }); }
export async function changeResultDrawingPen(kind: DrawingKind, pen: PlotPen): Promise<PlotPen> { return requireNative("change_result_drawing_pen", { kind, pen }); }

export async function readAnalysisStatus(): Promise<AnalysisStatus> { return native ? invoke("analysis_status") : structuredClone(emptyAnalysis); }
export async function validateResultPrint(id: string, name: string, sampleRevision?: string): Promise<void>
{
  return requireNative("validate_result_print", { id, name, sampleRevision });
}
export type CurveDefinition = import("./analysis").CurveDefinition;
export interface CurvePreview
{
  type: "preview";
  points: [number, number][];
  unit?: string;
  imaginary?: number[];
  logarithmic?: boolean;
}
export async function processResultCurves(request: {
  id: string; name: string; sampleRevision?: string; plot: number; selected: number[];
  definitions: CurveDefinition[]; preview: boolean; edit?: string; remove?: string;
}): Promise<CurvePreview | { type: "applied"; status: AnalysisStatus }>
{
  return requireNative("process_result_curves", { request });
}
export async function changeResultPage(action: ResultPageAction): Promise<AnalysisStatus> { return requireNative("change_result_page", { action }); }
export async function openResultArchive(): Promise<AnalysisStatus | null> { return requireNative("open_result_archive"); }
export async function saveResultArchive(pageId: string, saveAs: boolean, plots?: import("./analysis-results/resultPlot").ComputedArchivePlot[], sampleRevision?: string): Promise<AnalysisStatus | null>
{
  return requireNative("save_result_archive", plots ? { pageId, saveAs, plots, sampleRevision } : { pageId, saveAs });
}
export async function stageResultArchiveFigure(pageId: string, plot: number, revision: number, action: import("./analysis-results/curveDrawing").DrawingEdit): Promise<AnalysisStatus>
{
  return requireNative("stage_result_archive_figure", { pageId, plot, revision, action });
}
export async function stageResultArchiveLayout(pageId: string, layouts: import("./analysis-results/resultPlot").ArchiveLayout[]): Promise<AnalysisStatus>
{
  return requireNative("stage_result_archive_layout", { pageId, layouts });
}
export async function stageResultArchiveGrid(pageId: string, plot: number, slot: number): Promise<AnalysisStatus>
{
  return requireNative("stage_result_archive_grid", { pageId, plot, slot });
}
export async function stageResultArchiveAxis(pageId: string, plot: number, axis: "x" | "y" | { rowX: number } | { rowY: number } | { lane: number }, previous: AxisPresentation, presentation: AxisPresentation): Promise<void>
{
  return requireNative("stage_result_archive_axis", { pageId, plot, axis, previous, presentation });
}
export async function stageResultArchiveText(pageId: string, plot: number, action: ArchiveTextAction): Promise<number>
{
  return requireNative("stage_result_archive_text", { pageId, plot, action });
}
export async function stageResultArchiveView(pageId: string, view: import("./analysis").DiagramView): Promise<void>
{
  return requireNative("stage_result_archive_view", { pageId, view });
}
export async function stageResultArchiveVisibility(pageId: string, plot: number, curve: number, visible: boolean): Promise<void>
{
  return requireNative("stage_result_archive_visibility", { pageId, plot, curve, visible });
}
export async function stageResultArchivePens(pageId: string, plot: number, curves: number[], previous: CurvePresentation, presentation: CurvePresentation): Promise<void>
{
  return requireNative("stage_result_archive_pens", { pageId, plot, curves, previous, presentation });
}
export async function runAnalysis(request: AnalysisRequest, runId?: string): Promise<AnalysisRun>
{
  return requireNative("analysis_run", runId ? { request, runId } : { request });
}
export async function cancelAnalysisRun(runId: string): Promise<boolean>
{
  return requireNative("cancel_analysis_run", { runId });
}
export async function readResultWavAudio(pageId: string, selectedColumns: number[], sampleRevision?: string, plotIndex?: number): Promise<ArrayBuffer>
{
  return requireNative("analysis_result_wav", { pageId, selectedColumns, sampleRevision, ...(plotIndex === undefined ? {} : { plotIndex }) });
}
export async function exportResultCsd(pageId: string, name: string, sampleRevision: string | undefined, plot: number, selected: number[]): Promise<string | null>
{
  return requireNative("export_result_csd", { pageId, name, sampleRevision, plot, selected });
}
export async function exportResultWav(pageId: string, selectedColumns?: number[], sampleRevision?: string, plotIndex?: number): Promise<string | null>
{
  return requireNative("export_result_wav", { pageId, selectedColumns, sampleRevision, ...(plotIndex === undefined ? {} : { plotIndex }) });
}
export async function exportResult(id: string, name: string, sampleRevision: string | undefined, plot: number,
  output: { target: "curve" | "diagram"; text: string } | { target: "picture"; image: Uint8Array }): Promise<string | null>
{
  const encoder = new TextEncoder();
  const metadata = encoder.encode(JSON.stringify({ id, name, sampleRevision, plot, target: output.target }));
  const data = output.target === "picture" ? output.image : encoder.encode(output.text);
  return requireNative("export_result", resultFrame(metadata, data));
}
export async function saveNodalTable(resultId: string, categories: import("./analysis").NodalCategory[]): Promise<string | null>
{
  return requireNative("save_nodal_table", { resultId, categories });
}
export async function probeNodalVoltage(target: NodalProbeTarget): Promise<NodalVoltageReading | null> { return requireNative("probe_nodal_voltage", { target }); }
export async function openNoiseAnalysis(): Promise<NoiseDialogInfo> { return requireNative("open_noise_analysis"); }
export async function acceptNoiseAnalysis(session: string, settings: NoiseSettings): Promise<void> { return requireNative("accept_noise_analysis", { session, settings }); }
export async function cancelNoiseAnalysis(session: string): Promise<void> { return requireNative("cancel_noise_analysis", { session }); }
export async function runNoiseAnalysis(session: string | null): Promise<AnalysisStatus> { return requireNative("run_noise_analysis", { session }); }
export async function helpNoiseAnalysis(): Promise<void> { return requireNative("help_noise_analysis"); }
export async function openBatchSimulation(): Promise<BatchDialogInfo> { return requireNative("open_batch_simulation"); }
export async function acceptBatchSimulation(session: string, settings: BatchSettings): Promise<BatchIssue[]> { return requireNative("accept_batch_simulation", { session, settings }); }
export async function cancelBatchSimulation(session: string): Promise<void> { return requireNative("cancel_batch_simulation", { session }); }
export async function runBatchSimulation(session: string): Promise<BatchReport> { return requireNative("run_batch_simulation", { session }); }
export async function helpBatchSimulation(): Promise<void> { return requireNative("help_batch_simulation"); }
export async function openHelp(): Promise<void> { return requireNative("help_contents"); }
export async function helpPhasorVector(): Promise<void> { return requireNative("help_phasor_vector"); }
export async function helpResultDrawingPen(): Promise<void> { return requireNative("help_result_drawing_pen"); }
export async function helpResultText(): Promise<void> { return requireNative("help_result_text"); }
export async function prepareResultText(draft: ResultTextDraft): Promise<EquationText>
{
  return prepareTextPreview(() => requireNative("prepare_result_text", { draft }), ensureEquationFonts);
}
export async function helpDigitalTiming(): Promise<void> { return requireNative("help_digital_timing"); }
export async function openDigitalTiming(): Promise<{ endTime: string; owner: string; repeatTiming: boolean }> { return requireNative("open_digital_timing"); }
export async function loadSystemVerilog(): Promise<string | null> { return requireNative("load_system_verilog"); }
export async function saveSystemVerilog(source: string): Promise<boolean> { return requireNative("save_system_verilog", { source }); }
export async function runSystemVerilog(owner: string, source: string, endTime: string, top: string):
  Promise<{ analysis: AnalysisStatus; report: string }>
{
  return requireNative("run_system_verilog", { owner, source, endTime, top });
}
export interface HdlDebug { analysis: AnalysisStatus; trace: import("./hdl-debugger/types").DebugTrace | null }
export async function debugHdl(owner: string, endTime: string, ideal: boolean): Promise<HdlDebug>
{
  return requireNative("debug_hdl", { owner, endTime, ideal });
}
export async function runDigitalTiming(endTime: string, ideal: boolean, owner: string): Promise<AnalysisStatus>
{
  return requireNative("run_digital_timing", { endTime, ideal, owner });
}
interface DigitalEdge { atPs: number; level: PulseLevel }
export interface DigitalNode { net: number; at: Point | null; name: string; input: boolean; edges: DigitalEdge[] }
export type DigitalChanges = Record<number, DigitalEdge[]>;
export interface DigitalPage { nodes: DigitalNode[]; nextPs: number | null }
export async function digitalSteps(owner: string, changes: DigitalChanges, startPs: number, ideal: boolean): Promise<DigitalPage>
{
  return requireNative("digital_steps", { owner, changes, startPs, ideal });
}
export type Website = "wiki" | "repository" | "license" | "downloads" | "logicDesign" | "filterDesign" | "pythonShell";
export async function openWebsite(website: Website): Promise<void> { return requireNative("open_website", { website }); }

export const serialMonitor = {
  open: (owner: string) => requireNative<MonitorInfo>("open_serial_monitor", { owner }),
  action: (session: string, action: SerialAction) => requireNative<SerialReply>("serial_monitor_action", { session, action }),
  load: (session: string) => requireNative<string | null>("load_serial_sequence", { session }),
  close: (session: string) => requireNative<void>("close_serial_monitor", { session }),
};

export const pythonShell = {
  open: (owner: string, id?: number) => requireNative<PythonSession>("open_python_shell", { owner, id }),
  close: (session: string) => requireNative<void>("close_python_shell", { session }),
  beforeExit: (callback: () => void) => listen("tiara:python-close-before-exit", callback),
  file: (session: string, mode: PythonMode, action: FileAction, text: string) =>
    requireNative<ScriptFile | null>("python_shell_file", { session, mode, action, text }),
  run: (session: string, mode: PythonMode, source: string, prompt: boolean) =>
    requireNative<RunReport>("python_shell_run", { session, mode, source, prompt }),
  stop: (session: string) => requireNative<void>("python_shell_stop", { session }),
  place: (session: string, text: string, at: Point, font: ScriptFont) =>
    requireNative<Snapshot>("python_shell_place", { session, text, at, font }),
};

export const native = isTauri();
export async function watchWorkspaceChanges(changed: () => void): Promise<() => void>
{
  return native ? listen("tiara:workspace-refresh", changed) : () => {};
}
export async function watchSchematicClipboard(changed: () => void): Promise<() => void>
{
  return native ? listen("tiara:schematic-clipboard", changed) : () => {};
}
export const emptyLibrary: LibrarySnapshot = { revision: "", installed: false, totalModels: 0, categories: [], groups: [] };

export async function readLibrary(): Promise<LibrarySnapshot>
{
  return native ? invoke("library_snapshot") : structuredClone(emptyLibrary);
}
export type LibraryIndexMode = "recompile" | "rebuild";
export async function reloadLibrary(mode?: LibraryIndexMode): Promise<{ library: LibrarySnapshot; document: Snapshot; message: string }>
{
  return requireNative("reload_library", { mode: mode ?? null });
}
export async function rereadSymbolDatabase(): Promise<Snapshot>
{
  return requireNative("reread_symbol_database");
}
export async function searchCatalogue(query: CatalogueQuery): Promise<CataloguePage>
{
  return requireNative("catalogue_search", { query });
}
export async function previewModel(id: number): Promise<ModelPreview>
{
  return requireNative("model_preview", { id });
}
export async function previewComponent(id: string): Promise<ModelPreview>
{
  return requireNative("component_preview", { id });
}

// Browser preview is deliberately read-only. It never substitutes a JS document
// editor or solver for the Rust backend. Tests mock the IPC boundary explicitly.
export async function readSnapshot(): Promise<Snapshot>
{
  return native ? invoke("snapshot") : structuredClone(emptySnapshot);
}
export interface CircuitTemplate { id: string; name: string; format: "tsm" | "tsc"; parts: number; wires: number }
export type TemplateAction = { type: "list" } | { type: "create"; owner: string; name: string } |
  { type: "rename"; id: string; name: string } | { type: "remove"; id: string } |
  { type: "preview"; id: string } |
  { type: "stage" | "replace" | "edit" | "saveChanges"; id: string; owner: string };
export function schematicTemplates(action: TemplateAction): Promise<{ templates: CircuitTemplate[]; document?: Snapshot; updated?: CircuitTemplate }> {
  return requireNative("schematic_templates", { action });
}
export async function editDocument(edit: Edit): Promise<Snapshot>
{
  if (edit.type === "optimizationTarget") { return requireNative("set_optimization_target", { id: edit.id }); }
  if (edit.type === "controlObject") { return requireNative("set_control_object", { id: edit.id }); }
  if (edit.type === "placeLibraryPart") { return requireNative("place_library_part", { id: edit.id, unit: edit.unit, style: edit.style, footprint: edit.footprint, functions: edit.functions, package: edit.package, model: edit.model, at: edit.at }); }
  if (edit.type === "placeModel") { return requireNative("place_model", { id: edit.id, at: edit.at }); }
  if (edit.type === "placeComponent") { return requireNative("place_component", { id: edit.id, at: edit.at }); }
  if (edit.type === "placePicture") { return requireNative("place_schematic_picture", { owner: edit.owner, id: edit.id, at: edit.at }); }
  if (edit.type === "placeSelection")
  {
    const { owner, id, at, renameDuplicateWireIds } = edit;
    return requireNative("place_schematic_selection", { owner, id, at, ...(renameDuplicateWireIds == null ? {} : { renameDuplicateWireIds }) });
  }
  return requireNative("edit", { edit });
}
export async function newDocument(kind: "native" | "macro" | "example" = "native"): Promise<Snapshot>
{
  return requireNative("new_document", { kind });
}
export function analyzeLogicDesign({ variables, expression }: LogicInput): Promise<LogicAnalysis>
{
  return requireNative("analyze_logic_design", { variables, expression });
}
export function createLogicSchematic({ variables, expression }: LogicInput): Promise<Snapshot>
{
  return requireNative("create_logic_schematic", { variables, expression });
}
export function openDesignTool(): Promise<DesignSession>
{
  return requireNative("design_tool_open");
}
export function previewDesignTool({ owner, procedure }: DesignSession): Promise<DesignPreview>
{
  return requireNative("design_tool_preview", { owner, procedure });
}
export function applyDesignTool({ owner, procedure }: DesignSession, run: boolean): Promise<Snapshot>
{
  return requireNative("design_tool_apply", { owner, procedure, run });
}
export function checkFilterDesign(spec: FilterSpec): Promise<FilterPreview>
{
  return requireNative("check_filter_design", { spec });
}
export function importFilterDtb(bytes: number[]): Promise<DtbFilter>
{
  return requireNative("import_filter_dtb", { bytes });
}
export function exportFilterDtb(spec: FilterSpec, original: number[] | null): Promise<number[]>
{
  return requireNative("export_filter_dtb", { spec, original });
}
export function exportFilterMacro(spec: FilterSpec): Promise<string>
{
  return requireNative("export_filter_macro", { spec });
}
export function createFilterSchematic(spec: FilterSpec): Promise<Snapshot>
{
  return requireNative("create_filter_schematic", { spec });
}
export async function activateDocument(id: string): Promise<Snapshot>
{
  return requireNative("activate_document", { id });
}
export async function saveAllDocuments(): Promise<Snapshot>
{
  return requireNative("save_all_documents");
}
export async function closeDocument(): Promise<Snapshot>
{
  return requireNative("close_document");
}
export async function closeAllDocuments(): Promise<Snapshot>
{
  return requireNative("close_all_documents");
}
export async function closeApplication(): Promise<void>
{
  return requireNative("close_application");
}
export async function openDocument(): Promise<Snapshot>
{
  return requireNative("open_document");
}
export function openProteus(owner: string): Promise<import("./proteus/Proteus").Report | null>
{
  return requireNative("open_proteus", { owner });
}
export function previewProteusModel(session: string, group: number): Promise<import("./proteus/ModelPicker").Preview | null>
{
  return requireNative("preview_proteus_model", { session, group });
}

export function setProteusModel(session: string, group: number, token: string, action: "confirm" | "discard" | "remove"): Promise<void>
{
  return requireNative("set_proteus_model", { session, group, token, action });
}

export function proteusAcSweep(session: string, models: string[], dcSources: import("./proteus/Proteus").DcAssignment[],
  wipers: import("./proteus/Potentiometers").WiperAssignment[], sweep: import("./proteus/AcSweep").Sweep): Promise<[number, number, number][]>
{
  return requireNative("proteus_ac_sweep", { session, models, dcSources, wipers, sweep });
}

export function proteusTransient(session: string, models: string[], dcSources: import("./proteus/Proteus").DcAssignment[],
  wipers: import("./proteus/Potentiometers").WiperAssignment[], timing: import("./proteus/Transient").Timing): Promise<[number, number, number][]>
{
  return requireNative("proteus_transient", { session, models, dcSources, wipers, timing });
}

export function proteusOperatingPoint(session: string, models: string[], dcSources: import("./proteus/Proteus").DcAssignment[],
  wipers: import("./proteus/Potentiometers").WiperAssignment[]): Promise<number[]>
{
  return requireNative("proteus_operating_point", { session, models, dcSources, wipers });
}

export function convertProteus(session: string, logicOnly = false, dcSources: import("./proteus/Proteus").DcAssignment[] = [],
  wipers: import("./proteus/Potentiometers").WiperAssignment[] = []): Promise<Snapshot>
{
  return requireNative("convert_proteus", { session, ...(logicOnly && { logicOnly }), ...(dcSources.length > 0 && { dcSources }), ...(wipers.length > 0 && { wipers }) });
}
export function closeProteus(session: string): Promise<void>
{
  return requireNative("close_proteus", { session });
}

export function openMultisimLive(): Promise<import("./multisim-live/MultisimLive").Report | null>
{
  return requireNative("open_msjs");
}
export function saveMultisimCopy(session: string, edits: [string, string][]): Promise<string | null>
{
  return requireNative("save_msjs_copy", { session, edits });
}
export function closeMultisimLive(session: string): Promise<void>
{
  return requireNative("close_msjs", { session });
}
/** Open selected layers, a job or an archive in a native preview session. */
export async function openGerberLayers(): Promise<import("./gerber/types").GerberPreview | null>
{
  return requireNative("open_gerber_layers");
}
export async function closeGerberLayers(session: string): Promise<void>
{
  return requireNative("close_gerber_layers", { session });
}
export async function exportGerberLayer(session: string, index: number): Promise<string | null>
{
  return requireNative("export_gerber_layer", { session, index });
}
export function readGerberSource(session: string, index: number)
{
  return requireNative<{ text: string; revision: number }>("read_gerber_source", { session, index });
}
export function updateGerberSource(session: string, index: number, revision: number, text: string)
{
  return requireNative<{ geometry: import("./gerber/types").GerberLayer["geometry"]; revision: number }>(
    "update_gerber_source", { session, index, revision, text });
}
export function saveGerberSource(session: string, index: number, revision: number)
{
  return requireNative<string | null>("save_gerber_source", { session, index, revision });
}
export function setGerberDirty(session: string, dirty: boolean)
{
  return requireNative<void>("set_gerber_dirty", { session, dirty });
}
export function onGerberExit(close: () => void)
{
  return listen("tiara:gerber-close-before-exit", close);
}
export async function openExamples(): Promise<Snapshot>
{
  return requireNative("open_examples");
}
export async function saveDocument(saveAs = false): Promise<Snapshot>
{
  return requireNative("save_document", { saveAs });
}
export async function exportTinaCircuit(): Promise<string | null>
{
  return requireNative("export_tina_circuit");
}
export async function readNetlist(): Promise<string>
{
  return requireNative("netlist");
}
export async function operatingPoint(): Promise<string>
{
  return requireNative("operating_point");
}
export async function copyResultSelection(id: string, name: string, sampleRevision: string | undefined, text: string, image?: Uint8Array): Promise<string>
{
  const metadata = new TextEncoder().encode(JSON.stringify({ id, name, sampleRevision, text }));
  if (metadata.length > 32 * 1024 * 1024) { throw new Error("Too many values for the clipboard. Select fewer curves."); }
  return requireNative("copy_result_selection", resultFrame(metadata, image));
}
function resultFrame(metadata: Uint8Array, image?: Uint8Array)
{
  const frame = new Uint8Array(4 + metadata.length + (image?.length ?? 0));
  new DataView(frame.buffer).setUint32(0, metadata.length, true);
  frame.set(metadata, 4);
  if (image) { frame.set(image, 4 + metadata.length); }
  return frame;
}
export async function resultClipboardMatches(token: string): Promise<boolean>
{
  return requireNative("result_clipboard_matches", { token });
}
export async function copyResultImage(frame: Uint8Array): Promise<void>
{
  return requireNative("copy_result_image", frame);
}
export interface XmlTranslation
{
  token: string;
  filename: string;
  changes: { id: string; before: string; after: string }[];
}

export async function importSchematicXml(owner: string): Promise<Snapshot | { translation: XmlTranslation } | null>
{
  return requireNative("import_schematic_xml", { owner });
}

export function finishXmlTranslation(token: string, apply: boolean): Promise<Snapshot | null>
{
  return requireNative("finish_xml_translation", { token, apply });
}

export async function importSchematicImage(owner: string, name: string, circuit: import("./image-import/types").Candidate): Promise<Snapshot>
{
  return requireNative("import_schematic_image", { owner, name, circuit });
}

export async function importKicadSchematic(owner: string): Promise<Snapshot | null>
{
  return requireNative("import_kicad_schematic", { owner });
}

export async function exportSchematicXml(source: string): Promise<string | null>
{
  return requireNative("export_schematic_xml", { source });
}

export async function exportAltiumSchematic(source: string): Promise<string | null>
{
  return requireNative("export_altium_schematic", { source });
}

export async function exportPcb(owner: string): Promise<string[] | null>
{
  return requireNative("export_pcb", { owner });
}

export function autosaveHistory(): Promise<import("./autosave/RecoveryDialog").RecoveryEntry[]>
{
  return requireNative("autosave_history");
}

export function recoverAutosave(id: string, owner: string): Promise<
  { type: "schematic"; document: Snapshot } | { type: "board"; board: import("./pcb-design/types").PcbView }>
{
  return requireNative("recover_autosave", { id, owner });
}

export function onAutosaveError(callback: (message: string) => void)
{
  return listen<string>("tiara:autosave-error", event => callback(event.payload));
}

export async function pcbDesign(action: import("./pcb-design/types").Action): Promise<import("./pcb-design/types").PcbView | null>
{
  return requireNative("pcb_design", { action });
}

export type PcbComponentRequest = {
  shape: number; footprint?: number; name: string; group: string; revision?: number; appendRegistry: boolean;
};

export function savePcbComponent(request: PcbComponentRequest)
{
  return requireNative<{ name: string; id: number } | null>("save_pcb_component", { request });
}

export async function onPcbExit(close: () => void)
{
  return listen("tiara:pcb-close-before-exit", close);
}

export async function exportSchematicPicture(source: string, image: Uint8Array): Promise<string | null>
{
  if (!/^[0-9a-f]{16}$/i.test(source)) { throw new Error("Missing schematic picture identity."); }
  const frame = new Uint8Array(16 + image.length);
  frame.set(new TextEncoder().encode(source));
  frame.set(image, 16);
  return requireNative("export_schematic_picture", frame);
}
export async function copySchematicArtwork(cut: boolean, source: string, image: Uint8Array): Promise<Snapshot>
{
  const metadata = new TextEncoder().encode(JSON.stringify({ cut, source }));
  const frame = new Uint8Array(4 + metadata.length + image.length);
  new DataView(frame.buffer).setUint32(0, metadata.length, true);
  frame.set(metadata, 4);
  frame.set(image, 4 + metadata.length);
  return requireNative("copy_schematic_artwork", frame);
}
import type { MacroPropertiesDraft, MacroPropertiesSpec, MacroShape, MacroSource, MacroSpec } from "./macro-wizard/types";

export function beginMacroProperties(owner: string, id: number): Promise<MacroPropertiesDraft>
{
  return requireNative("begin_macro_properties", { owner, id });
}
export function previewMacroProperties(spec: MacroPropertiesSpec): Promise<ModelPreview>
{
  return requireNative("preview_macro_properties", { spec });
}
export function commitMacroProperties(spec: MacroPropertiesSpec): Promise<Snapshot>
{
  return requireNative("commit_macro_properties", { spec });
}

export function beginSymbolEdit(owner: string, id: number): Promise<{ token: string; spec: import("./block-wizard/BlockWizard").BlockSpec }>
{
  return requireNative("begin_symbol_edit", { owner, id });
}
export function commitSymbolEdit(token: string, spec: import("./block-wizard/BlockWizard").BlockSpec): Promise<Snapshot>
{
  return requireNative("commit_symbol_edit", { token, spec });
}
export function beginBlockWizard(owner: string): Promise<{ token: string; name: string }>
{
  return requireNative("begin_block_wizard", { owner });
}
export function previewBlock(token: string, spec: import("./block-wizard/BlockWizard").BlockSpec): Promise<ModelPreview>
{
  return requireNative("preview_block", { token, spec });
}
export function stageBlock(token: string, spec: import("./block-wizard/BlockWizard").BlockSpec): Promise<ModelPreview>
{
  return requireNative("stage_block", { token, spec });
}
import type { IbisDetails, IbisDraft, IbisSelection } from "./ibis/types";
export function beginIbisImport(owner: string): Promise<IbisDraft | null>
{
  return requireNative("begin_ibis_import", { owner });
}
export function inspectIbisReceiver(spec: IbisSelection): Promise<IbisDetails>
{
  return requireNative("inspect_ibis_receiver", { spec });
}
export function stageIbisReceiver(spec: IbisSelection): Promise<ModelPreview>
{
  return requireNative("stage_ibis_receiver", { spec });
}
export function beginInsertMacro(owner: string): Promise<{ token: string; preview: ModelPreview } | null>
{
  return requireNative("begin_insert_macro", { owner });
}
export function refreshSpiceLink(owner: string, id: number): Promise<Snapshot | null>
{
  return requireNative("refresh_spice_link", { owner, id });
}
export function browseMacroSource(owner: string): Promise<MacroSource | null>
{
  return requireNative("browse_macro_source", { owner });
}
export function downloadMacroSource(owner: string, url: string): Promise<MacroSource | null>
{
  return requireNative("download_macro_source", { owner, url });
}
export function selectMacroMember(token: string, index: number): Promise<MacroSource>
{
  return requireNative("select_macro_member", { token, index });
}
export function currentMacroSource(owner: string): Promise<MacroSource>
{
  return requireNative("current_macro_source", { owner });
}
export function macroShapes(token: string, choice: number): Promise<MacroShape[]>
{
  return requireNative("macro_shapes", { token, choice });
}
export function previewMacro(spec: MacroSpec): Promise<ModelPreview>
{
  return requireNative("preview_macro", { spec });
}
export function saveNewMacro(spec: MacroSpec): Promise<ModelPreview | null>
{
  return requireNative("save_new_macro", { spec });
}
export function placeNewMacro(token: string, at: Point): Promise<Snapshot>
{
  return requireNative("place_new_macro", { token, at });
}
export function discardMacroWizard(token: string): Promise<void>
{
  return requireNative("discard_macro_wizard", { token });
}

export interface ReconciliationRow
{
  id: number;
  reference: string;
  name: string;
  modifiedMs: number | null;
  reason: string | null;
  recommended: boolean;
  parts: number;
}
export interface ReconciliationReview
{
  token: string;
  current: ReconciliationRow[];
  selected: ReconciliationRow[];
  file: string | null;
  changed: number[];
}
export function beginReconciliation(owner: string): Promise<ReconciliationReview>
{
  return requireNative("begin_reconciliation", { owner });
}
export function pickReconciliation(token: string): Promise<ReconciliationReview | null>
{
  return requireNative("pick_reconciliation", { token });
}
export function stageReconciliation(token: string, ids: number[]): Promise<ReconciliationReview>
{
  return requireNative("stage_reconciliation", { token, ids });
}
export function commitReconciliation(token: string): Promise<Snapshot>
{
  return requireNative("commit_reconciliation", { token });
}
export function discardReconciliation(token: string): Promise<void>
{
  return requireNative("discard_reconciliation", { token });
}

export type TitleDraft = { token: string; block: import("./title-block/TitleBlock").Block };
export async function beginTitleBlock(owner: string, id: number | null): Promise<TitleDraft | null>
{
  return requireNative("begin_title_block", { owner, id });
}
export async function commitTitleBlock(owner: string, token: string, values: string[], alignment: number): Promise<Snapshot>
{
  return requireNative("commit_title_block", { owner, token, values, alignment });
}
export async function discardTitleBlock(token: string): Promise<void>
{
  return requireNative("discard_title_block", { token });
}
export async function insertGraphics(owner: string): Promise<Snapshot | null>
{
  return requireNative("insert_graphics", { owner });
}
export async function readSchematicPicture(owner: string, id: number, pending = false, selection?: number): Promise<ArrayBuffer>
{
  return requireNative("schematic_picture_preview", { owner, id, pending, selection });
}
export async function readPictureProperties(owner: string, id: number): Promise<PicturePropertyInfo>
{
  return requireNative("schematic_picture_properties", { owner, id });
}
export async function applyPictureProperties(owner: string, id: number, original: PictureProperties, properties: PictureProperties): Promise<Snapshot>
{
  return requireNative("apply_schematic_picture_properties", { owner, id, original, properties });
}
export async function helpPictureProperties(): Promise<void>
{
  return requireNative("help_picture_properties");
}
export async function discardSchematicPicture(owner: string, id: number): Promise<void>
{
  return requireNative("discard_schematic_picture", { owner, id });
}
export async function discardSchematicSelection(owner: string, id: number): Promise<void>
{
  return requireNative("discard_schematic_selection", { owner, id });
}
function requireNative<T>(command: string, args?: Record<string, unknown> | Uint8Array): Promise<T>
{
  if (!native)
  {
    return Promise.reject(new Error("Start the desktop draft with npm run desktop to edit or solve a circuit."));
  }
  return invoke<T>(command, args);
}

export const partsLibrary = {
  previewManualFootprint: (spec: import("./parts/manualFootprint").ManualSpec) =>
    requireNative<import("./parts/types").FootprintDraft>("preview_manual_footprint", { spec }),
  createManualFootprint: (spec: import("./parts/manualFootprint").ManualSpec) =>
    requireNative<{ id: number; path: string } | null>("create_manual_footprint", { spec }),
  previewIcFootprint: (spec: import("./parts/icFootprint").IcSpec) =>
    requireNative<import("./parts/types").FootprintDraft>("preview_ic_footprint", { spec }),
  createIcFootprint: (spec: import("./parts/icFootprint").IcSpec) =>
    requireNative<{ id: number; path: string } | null>("create_ic_footprint", { spec }),
  footprintDefinition: (id: number) => requireNative<import("./parts/types").FootprintDefinition>("footprint_definition", { id }),
  chooseFootprintModel: (id: number, revision: number) =>
    requireNative<{ token: number; path: string; bytes: number } | null>("choose_footprint_model", { id, revision }),
  releaseFootprintModels: (tokens: number[]) =>
    requireNative<void>("release_footprint_models", { tokens }),
  previewFootprintAlignment: (id: number, revision: number, changes: import("./parts/types").FootprintChange[],
    origin: [number, number] | undefined, attachments: number[] | undefined, model: number) =>
    requireNative<import("./parts/types").Mesh>("preview_footprint_alignment", { id, revision, changes, origin, attachments, model }),
  previewFootprint: (id: number, revision: number, changes: import("./parts/types").FootprintChange[], origin?: [number, number], attachments?: number[]) =>
    requireNative<import("./parts/types").FootprintDraft>("preview_footprint_edit", { id, revision, changes, origin, attachments }),
  applyFootprint: (id: number, revision: number, changes: import("./parts/types").FootprintChange[], origin?: [number, number], attachments?: number[]) =>
    requireNative<number>("apply_footprint_edit", { id, revision, changes, origin, attachments }),
  fplOptions: (id: number, revision: number) => requireNative<import("./parts/types").FplOptions>("fpl_options", { id, revision }),
  exportFpl: (request: import("./parts/types").FplRequest) => requireNative<string | null>("export_fpl", { request }),
  exportFootprint: (id: number, revision: number) => requireNative<string | null>("export_footprint", { id, revision }),
  selectModel: (id: number, unit: number, style: number, name: string) =>
    requireNative<import("./parts/types").LocalModel | null>("select_part_model", { id, unit, style, name }),
  http: (id: number, action: import("./parts/types").HttpAction) =>
    requireNative<import("./parts/types").HttpView | null>("http_library", { id, action }),
  check: (id: number) => requireNative<{ name: string; terminals: [string, string][]; optionalTerminals: [string, string][]; defaults: string } | null>("check_part_subcircuit", { id }),
  add: (folder: boolean, source?: number, variable?: string) =>
    requireNative<number | null>("add_part_library", { folder, source, variable }),
  search: (query: string, offset: number, footprintsOnly = false, filterSymbol?: number) =>
    requireNative<import("./parts/types").Page>("find_library_parts", { query, offset, footprintsOnly, filterSymbol }),
  symbols: (query: string, offset: number, library: string) =>
    requireNative<import("./parts/types").Page>("find_library_parts", { query, offset, footprintsOnly: false, symbolsOnly: true, library: library || undefined }),
  libraries: () => requireNative<import("./parts/types").SavedLibrary[]>("symbol_libraries"),
  definition: (id: number) => requireNative<import("./parts/types").SymbolDefinition>("library_definition", { id }),
  change: (library: string, revision: number, edit: import("./parts/types").LibraryEdit) =>
    requireNative<{ name: string; id: number }>("change_symbol_library", { library, revision, edit }),
  previewConversion: (library: string, revision: number, format: import("./parts/types").ConversionFormat) =>
    requireNative<import("./parts/types").ConversionPreview>("preview_library_conversion", { library, revision, format }),
  exportLibrary: (library: string, revision: number, conversion?: { format: import("./parts/types").ConversionFormat; acceptLoss: boolean }) =>
    requireNative<string | null>("export_symbol_library", { library, revision, ...conversion }),
  remove: (library: string, revision: number) => requireNative<void>("remove_symbol_library", { library, revision }),
  offset: (id: number) => requireNative<number>("library_part_offset", { id }),
  compare: (symbol: number, footprint: number) =>
    requireNative<import("./parts/types").FootprintComparison>("compare_library_footprint", { symbol, footprint }),
  previewModel: (footprint: number, model: number) =>
    requireNative<import("./parts/types").Mesh>("preview_footprint_model", { footprint, model }),
  inspectModel: (footprint: number, model: number) =>
    requireNative<import("./parts/types").ModelInspection>("inspect_footprint_model", { footprint, model }),
  verifyResource: (id: number, index: number) =>
    requireNative<import("./parts/types").ResourceVerification>("verify_part_resource", { id, index }),
  saveResource: (id: number, index: number) => requireNative<boolean>("save_part_resource", { id, index }),
  detail: (id: number) => requireNative<import("./parts/types").Detail>("library_part", { id }),
};
