import { placementConflict, PlacementToast } from "./PlacementToast";
import { useEffect, useLayoutEffect, useMemo, useRef, useState, useSyncExternalStore } from "react";
import type { CSSProperties } from "react";
import { flushSync } from "react-dom";
import * as bridge from "./bridge";
import wordmark from "./brand/tiara.svg";
import appIcon from "./brand/icon.svg";
import { InstrumentProvider } from "./instruments/InstrumentProvider";
import { DeviceProvider } from "./instruments/DeviceContext";
import { InstrumentRack, PlacedInstrument, probeDevice, type Request as PlacedRequest } from "./instruments/PlacedInstruments";
import { Oscilloscope } from "./instruments/Oscilloscope";
import { FunctionGenerator } from "./instruments/FunctionGenerator";
import { Multimeters } from "./instruments/Multimeters";
import { PowerPanel } from "./instruments/PowerPanel";
import { DigitalPanel } from "./instruments/DigitalPanel";
import { RFPanel } from "./instruments/RFPanel";
import { XYPanel } from "./instruments/XYPanel";
import { SignalPanel } from "./instruments/SignalPanel";
import { NetworkPanel } from "./instruments/NetworkPanel";
import { SpectrumPanel } from "./instruments/SpectrumPanel";
import { QuickMeters, selectedMeter } from "./instruments/QuickMeters";
import { ComponentBrowser } from "./ComponentBrowser";
import { ComponentPropertiesDialog } from "./component-properties/ComponentPropertiesDialog";
import { ConnectionEditor, LabelInspector, NetLabelDialog } from "./virtual-connections/ConnectionEditor";
import { labelEdit, type LabelTarget } from "./virtual-connections/netLabels";
import { ComponentPlacementFields } from "./component-properties/ComponentPlacementFields";
import { ComponentReferenceField } from "./component-properties/ComponentReferenceField";
import type { PulseDraft, SheetNote, StorageStartup } from "./types";
import { MarkerLabelDialog, canSetMarkerLabel } from "./MarkerLabelDialog";
import { BlockWizard, type BlockSpec } from "./block-wizard/BlockWizard";
import { IbisDialog } from "./ibis/IbisDialog";
import type { IbisDraft, IbisSelection } from "./ibis/types";
import { MacroWizard } from "./macro-wizard/MacroWizard";
import { LogicDesignDialog, newFunction } from "./logic-design/LogicDesignDialog";
import { FilterDesignDialog } from "./filter-design/FilterDesignDialog";
import { DesignToolDialog } from "./design-tool/DesignToolDialog";
import type { DesignSession } from "./design-tool/types";
import { PythonShell } from "./python-shell/PythonShell";
import { DockSpace, type EditorPanel } from "./docking/DockSpace";
import { ToolPanel, useToolWindows } from "./docking/ToolWindows";
import { Templates } from "./docking/Templates";
import { Groups } from "./docking/Groups";
import { groupScope } from "./groupScope";
import { SerialMonitor } from "./serial-monitor/SerialMonitor";
import type { MonitorInfo } from "./serial-monitor/types";
import { SourceCode } from "./shared/SourceCode";
import type { PythonSession } from "./python-shell/types";
import { newFilter } from "./filter-design/settings";
import { MacroProperties } from "./macro-wizard/MacroProperties";
import type { MacroPropertiesDraft, MacroPropertiesSpec, MacroRequest } from "./macro-wizard/types";
import { TitleBlockDialog } from "./title-block/TitleBlock";
import { ReconciliationDialog } from "./reconciliation/ReconciliationDialog";
import { PicturePropertiesDialog } from "./picture-properties/PicturePropertiesDialog";
import { drawingTools, toolName } from "./drawingTools";
import { Icon } from "./Icon";
import { MenuBar } from "./MenuBar";
import { interactiveModeMenu } from "./interactive/modeMenu";
import { currentLastComponent } from "./lastComponent";
import { draftPlacementReason, draftRail } from "./draftSymbols";
import { RailValueField } from "./component-properties/RailValueField";
import type { Menu } from "./MenuBar";
import { enabledMenuCommand, referenceMenus, referenceShortcut } from "./referenceMenus";
import type { MenuActions } from "./referenceMenus";
import { groupViewItems } from "./viewMenu";
import { Schematic } from "./Schematic";
import { LiveImpedances, meterValue, NodalProbe } from "./nodal-probe";
import { tableLocation, type TablePick } from "./analysis-results/tableLocation";
import type { NodalVoltageReading } from "./nodal-probe";
import type { SchematicHandle } from "./Schematic";
import { setDisplay, toggleDisplay, useDisplayOptions } from "./editor-options/display";
import { SymbolPreview } from "./Symbol";
import { emptySnapshot, palette } from "./types";
import { defaultAc, defaultDc, defaultTemperature, defaultTransient, emptyAnalysis, runText } from "./analysis";
import type { AcTransferSettings, AnalysisRequest, DcTransferSettings, TemperatureSettings, TransientSettings } from "./analysis";
import { DcTransferDialog } from "./dc-transfer-analysis/DcTransferDialog";
import { TransientDialog } from "./transient-analysis/TransientDialog";
import { TemperatureDialog } from "./temperature-analysis/TemperatureDialog";
import { SteadyStateDialog } from "./steady-state-analysis/SteadyStateDialog";
import { InteractiveOptionsDialog } from "./interactive-options/InteractiveOptionsDialog";
import { MeasurementOptionsDialog } from "./measurement-options/MeasurementOptionsDialog";
import { realTimeMenuActions } from "./measurement-options/services";
import { useTestcard } from "./measurement-options/useTestcard";
import { AnalysisModeDialog } from "./analysis-mode/AnalysisModeDialog";
import type { AnalysisModeInfo } from "./analysis-mode/types";
import { ModalEntry } from "./shared/modalEntry";
import { Dialog } from "./shared/Dialog";
import type { InteractiveOptionsInfo } from "./interactive-options/types";
import type { SteadyStateInfo } from "./steady-state-analysis/types";
import { ConvertersDialog } from "./converters/ConvertersDialog";
import type { ConverterAction, ConverterInfo, ConverterReply } from "./converters/types";
import { LtspiceImportDialog } from "./ltspice-import/LtspiceImportDialog";
import type { LtspiceImportAction, LtspiceImportInfo, LtspiceImportReply } from "./ltspice-import/types";
import { AcTransferDialog } from "./ac-transfer-analysis/AcTransferDialog";
import { FrequencyDialog, type FrequencySettings } from "./ac-nodal-analysis/FrequencyDialog";
import { AcTimeDialog } from "./ac-nodal-analysis/AcTimeDialog";
import { AcNodalDialog } from "./ac-nodal-analysis/AcNodalDialog";
import { NoiseAnalysisDialog } from "./noise-analysis/NoiseAnalysisDialog";
import { DigitalTimingDialog } from "./DigitalTimingDialog";
import { SystemVerilogDialog } from "./system-verilog/SystemVerilogDialog";
import { ImageImportDialog } from "./image-import/ImageImportDialog";
import counterBench from "../examples/system-verilog/Counter.sv?raw";
import { useDigitalSteps } from "./DigitalSteps";
import type { NoiseDialogInfo, NoiseSettings } from "./noise-analysis/types";
import { BatchSimulationDialog } from "./batch-simulation/BatchSimulationDialog";
import { batchAnalyses } from "./batch-simulation/types";
import type { BatchDialogInfo, BatchSettings } from "./batch-simulation/types";
import { AcOptimizationDialog } from "./optimization/AcOptimizationDialog";
import { TemperatureOptimizationDialog } from "./optimization/TemperatureOptimizationDialog";
import type { TemperatureOptimizationInfo } from "./optimization/types";
import type { AcOptimizationDraft, AcOptimizationInfo } from "./optimization/types";
import { FourierSeriesDialog } from "./fourier-series/FourierSeriesDialog";
import { FrequencySpectrumDialog } from "./fourier-spectrum/FrequencySpectrumDialog";
import type { SeriesSource } from "./fourier-series/types";
import { RunResults } from "./analysis-results/RunResults";
import { AnalysisProgress } from "./analysis-results/AnalysisProgress";
import { ResultsWindow } from "./analysis-results/ResultsWindow";
import type { AnalysisRun, AnalysisStatus, ResultPageAction } from "./analysis";
import { ResultSession } from "./analysis-results/resultPlot";
import type { ComponentProperties, Edit, ExamAction, GeneratorSignal, LibrarySnapshot, PictureProperties, PicturePropertyInfo, Point, SelectionPlacementPreview, SheetPicture, Snapshot, Tool } from "./types";
import { ExamManager } from "./exam-manager/ExamManager";
import { Lessons } from "./lessons/Lessons";
import { ElectricalRulesWindow } from "./electrical-rules-check/ElectricalRulesWindow";
import type { RulesOptions, RulesReport } from "./electrical-rules-check/types";
import { EquationEditorWindow } from "./equation-editor/EquationEditorWindow";
import { InterpreterWindow } from "./interpreter/InterpreterWindow";
import { NetlistEditorWindow } from "./netlist-editor/NetlistEditorWindow";
import { NetlistEditorController } from "./netlist-editor/controller";
import { AboutDialog } from "./about-box/AboutDialog";
import { MaterialsDialog } from "./bill-of-materials/MaterialsDialog";
import type { MaterialsReport } from "./bill-of-materials/types";
import { FindComponentDialog } from "./find-component/FindComponentDialog";
import type { FinderChoice, FinderInfo } from "./find-component/types";
import { FootprintNameEditor } from "./footprint-name-editor/FootprintNameEditor";
import { PcbDesign } from "./pcb-design/PcbDesign";
import { RecoveryDialog, type RecoveryEntry } from "./autosave/RecoveryDialog";
import { PcbComponentWizard } from "./pcb-component-wizard/PcbComponentWizard";
import type { PcbView } from "./pcb-design/types";
import { PageSetupDialog } from "./page-setup/PageSetupDialog";
import type { PageInfo } from "./page-setup/types";
import { PrintPreviewDialog } from "./print-preview/PrintPreviewDialog";
import { PartsLibrary } from "./parts/PartsLibrary";
import { PowerPins } from "./parts/PowerPins";
import { PackagePads } from "./parts/Package";
import { PadBonds } from "./parts/PadBonds";
import { PinFunctions, type Assignments } from "./parts/PinFunctions";
import type { FootprintChoice, SymbolSelection } from "./parts/symbolSelection";
import type { LibraryChange, SavedLibrary } from "./parts/types";
import { Proteus, type Report as ProteusReport } from "./proteus/Proteus";
import { MultisimLive, type Report as MultisimReport } from "./multisim-live/MultisimLive";
import { useFlowchart } from "./flowchart/useFlowchart";
import { GerberIcon, GerberViewer } from "./gerber/GerberViewer";
import { isSource, useSources } from "./gerber/useSources";
import type { GerberPreview } from "./gerber/types";
import type { PrintPreviewInfo } from "./print-preview/types";
import { SpiceExportDialog } from "./spice-export/SpiceExportDialog";
import { DrawingPreferencesDialog } from "./drawing-preferences/DrawingPreferencesDialog";
import { EditorOptionsDialog, type SchematicEditorOptions } from "./editor-options/EditorOptionsDialog";
import { AnalysisParametersDialog } from "./analysis-parameters/AnalysisParametersDialog";
import { AnalysisOptionsDialog } from "./analysis-options/AnalysisOptionsDialog";
import { FpgaProjectDialog, FpgaSaved } from "./fpga-project/FpgaProjectDialog";
import type { FpgaCommand, FpgaProjectInfo, FpgaProjectFiles } from "./fpga-project/types";
import { TinaImportDialog } from "./tina-import/TinaImportDialog";
import { ComponentBarEditor } from "./component-bar/ComponentBarEditor";
import type { View as ComponentBarView, LibraryReload } from "./component-bar/types";
import type { TinaImportInfo } from "./tina-import/types";
import { AnalysisOptionsEntry } from "./analysis-options/entry";
import type { AnalysisOptionsAction, AnalysisOptionsInfo } from "./analysis-options/types";
import { GlobalParametersDialog } from "./global-parameters/GlobalParametersDialog";
import { XmlTranslationDialog } from "./schematic-xml/XmlTranslationDialog";
import { TextDialog } from "./insert-text/TextDialog";
import type { TextInsertionAction, TextInsertionInfo } from "./insert-text/types";
import { annotationTextLines, editableAnnotationText } from "./annotationText";
import type { GlobalParameterAction, GlobalParameterInfo } from "./global-parameters/types";
import { ComponentExplorerWindow } from "./component-explorer/ComponentExplorerWindow";
import type { ExplorerAction, ExplorerInfo, ExplorerReply } from "./component-explorer/types";
import type { AnalysisParametersInfo } from "./analysis-parameters/types";
import type { DrawingPreferencesInfo } from "./drawing-preferences/types";
import type { SpiceExportInfo } from "./spice-export/types";
import { SpiceCommandEditor } from "./spice-command-editor/SpiceCommandEditor";
import type { SpiceCommandEditorAction, SpiceCommandInfo } from "./spice-command-editor/types";
import type { Camera } from "./geometry";
import { InteractiveController, INTERACTIVE_INTERVAL_MS } from "./interactive/controller";
import { canStartInteractive, canStopInteractive, interactiveModeState } from "./interactive/availability";
import type { InteractiveOperation, InteractiveStatus } from "./interactive/types";
import { boundPanelSize, panelSizes, readWorkbenchLayout, saveWorkbenchLayout } from "./workbenchLayout";
import type { PanelSide, WorkbenchLayout } from "./workbenchLayout";
import { setTheme, useBlackCanvas, useTheme } from "./workbenchTheme";
import { restoreSheetPreferences, useMeasurementUnit } from "./editor-options/sheetPreferences";
import { measurement } from "./page-setup/measurements";

interface DocumentView
{
  output: string;
  outputTab: string;
  netlist: string;
  resultsWindow: boolean;
  rulesVisible: boolean;
  acSettings: AcTransferSettings;
  dcSettings: DcTransferSettings;
  dcTab: number;
  transientSettings: TransientSettings;
  temperatureSettings: TemperatureSettings;
}

type ClipboardPlacement =
  | { type: "pastePicture"; owner: string; preview: SheetPicture }
  | { type: "pasteSelection"; owner: string; preview: SelectionPlacementPreview };

export function Workbench()
{
  const [document, setDocument] = useState<Snapshot>(emptySnapshot);
  const [meterRequest, setMeterRequest] = useState<ReturnType<typeof selectedMeter>>();
  const [scopeRequest, setScopeRequest] = useState<{ owner: string }>();
  const [placedRequest, setPlacedRequest] = useState<PlacedRequest>();
  useEffect(() =>
  {
    if (placedRequest && (placedRequest.owner !== document.interactiveOwner ||
      !document.parts.some(p => p.id === placedRequest.id && p.kind === placedRequest.kind)))
    {
      setPlacedRequest(undefined);
    }
  }, [placedRequest, document]);
  const [generatorRequest, setGeneratorRequest] = useState<{ owner: string }>();
  const [measurementOwner, setMeasurementOwner] = useState<string>();
  useEffect(() =>
  {
    if (measurementOwner && measurementOwner !== document.interactiveOwner) { setMeasurementOwner(undefined); }
  }, [measurementOwner, document.interactiveOwner]);
  const [multimeterRequest, setMultimeterRequest] = useState<{ owner: string }>();
  const [supplyRequest, setSupplyRequest] = useState<{ owner: string }>();
  const [loadRequest, setLoadRequest] = useState<{ owner: string }>();
  const [patternRequest, setPatternRequest] = useState<{ owner: string }>();
  const [analyzerRequest, setAnalyzerRequest] = useState<{ owner: string }>();
  const [rfRequest, setRfRequest] = useState<{ owner: string }>();
  const [xyRequest, setXyRequest] = useState<{ owner: string }>();
  const [signalRequest, setSignalRequest] = useState<{ owner: string }>();
  const [networkRequest, setNetworkRequest] = useState<{ owner: string }>();
  const [spectrumRequest, setSpectrumRequest] = useState<{ owner: string }>();
  useEffect(() =>
  {
    if (scopeRequest && scopeRequest.owner !== document.interactiveOwner) { setScopeRequest(undefined); }
    if (generatorRequest && generatorRequest.owner !== document.interactiveOwner) { setGeneratorRequest(undefined); }
    if (multimeterRequest && multimeterRequest.owner !== document.interactiveOwner) { setMultimeterRequest(undefined); }
    if (supplyRequest && supplyRequest.owner !== document.interactiveOwner) { setSupplyRequest(undefined); }
    if (loadRequest && loadRequest.owner !== document.interactiveOwner) { setLoadRequest(undefined); }
    if (patternRequest && patternRequest.owner !== document.interactiveOwner) { setPatternRequest(undefined); }
    if (analyzerRequest && analyzerRequest.owner !== document.interactiveOwner) { setAnalyzerRequest(undefined); }
    if (rfRequest && rfRequest.owner !== document.interactiveOwner) { setRfRequest(undefined); }
    if (spectrumRequest && spectrumRequest.owner !== document.interactiveOwner) { setSpectrumRequest(undefined); }
    if (networkRequest && networkRequest.owner !== document.interactiveOwner) { setNetworkRequest(undefined); }
    if (signalRequest && signalRequest.owner !== document.interactiveOwner) { setSignalRequest(undefined); }
    if (xyRequest && xyRequest.owner !== document.interactiveOwner) { setXyRequest(undefined); }
  }, [scopeRequest, generatorRequest, multimeterRequest, supplyRequest, loadRequest, patternRequest, analyzerRequest, rfRequest, spectrumRequest, networkRequest, signalRequest, xyRequest, document.interactiveOwner]);
  useEffect(() => { if (meterRequest) { setMeterRequest(undefined); } }, [meterRequest]);
  const [tool, setTool] = useState<Tool>("select");
  const exam = document.examManager;
  const examTool = tool === "insertFault" ? "insert" : tool === "revertFault" ? "revert" : null;
  const [examTarget, setExamTarget] = useState<number | null>(null);
  const [lessonOwner, setLessonOwner] = useState<string>();
  useEffect(() =>
  {
    setExamTarget(null);
    setTool(current => current === "insertFault" || current === "revertFault" ? "select" : current);
  }, [document.interactiveOwner, exam?.token, exam?.version]);
  const placedPicture = useRef<ClipboardPlacement | null>(null);
  const [clipboardPlacement, setClipboardPlacement] = useState<ClipboardPlacement | null>(null);
  const [renameDuplicateWireIds, setRenameDuplicateWireIds] = useState<boolean | null>(null);
  const [autoRepeat, setAutoRepeat] = useState(true);
  const [autoWire, setAutoWire] = useState<boolean | null>(null);
  const [schematicLocked, setSchematicLocked] = useState<boolean | null>(null);
  const [pageLayout, setPageLayout] = useState<boolean | null>(null);
  const [language, setLanguage] = useState<string | null>(null);
  const [pcbLibrary, setPcbLibrary] = useState<string | null>(null);
  const [wireIds, setWireIds] = useState<boolean | null>(null);
  const [faultsEnabled, setFaultsEnabled] = useState<boolean | null>(null);
  const [stressEnabled, setStressEnabled] = useState<boolean | null>(null);
  const [powerDissipationEnabled, setPowerDissipationEnabled] = useState<boolean | null>(null);
  const [mcuDebuggerEnabled, setMcuDebuggerEnabled] = useState<boolean | null>(null);
  const [hdlDebuggerEnabled, setHdlDebuggerEnabled] = useState<boolean | null>(null);
  const [fastAnalyticEnabled, setFastAnalyticEnabled] = useState<boolean | null>(null);
  const [drawingPreferences, setDrawingPreferences] = useState<DrawingPreferencesInfo | null>(null);
  const [editorOptions, setEditorOptions] = useState<SchematicEditorOptions | null>(null);
  const [analysisParameters, setAnalysisParameters] = useState<AnalysisParametersInfo | null>(null);
  const [analysisMode, setAnalysisMode] = useState<AnalysisModeInfo | null>(null);
  const analysisModeEntry = useRef(new ModalEntry<AnalysisModeInfo>("Analysis Mode Selection"));
  const [analysisOptions, setAnalysisOptions] = useState<AnalysisOptionsInfo | null>(null);
  const [fpgaProject, setFpgaProject] = useState<FpgaProjectInfo>();
  const [fpgaFiles, setFpgaFiles] = useState<FpgaProjectFiles>();
  const analysisOptionsEntry = useRef(new AnalysisOptionsEntry<AnalysisOptionsInfo>());
  const [steadyState, setSteadyState] = useState<SteadyStateInfo | null>(null);
  const [batchSimulation, setBatchSimulation] = useState<BatchDialogInfo | null>(null);
  const [noiseAnalysis, setNoiseAnalysis] = useState<NoiseDialogInfo | null>(null);
  const [interactiveOptions, setInteractiveOptions] = useState<InteractiveOptionsInfo | null>(null);
  const [globalParameters, setGlobalParameters] = useState<GlobalParameterInfo | null>(null);
  const [translation, setTranslation] = useState<(bridge.XmlTranslation & { owner: string }) | null>(null);
  const [designSession, setDesignSession] = useState<DesignSession | null>(null);
  const [spiceCommands, setSpiceCommands] = useState<SpiceCommandInfo | null>(null);
  const [python, setPython] = useState<(PythonSession & { owner: string; noteId?: number }) | null>(null);
  const [activeEditor, setActiveEditor] = useState<"python" | EditorPanel["id"]>();
  const pythonActive = activeEditor === "python";
  const activePanel = activeEditor === "python" ? undefined : activeEditor;
  const recentEditors = useRef<{ current?: typeof activeEditor; previous?: typeof activeEditor }>({});
  useLayoutEffect(() =>
  {
    recentEditors.current = { current: activeEditor, previous: recentEditors.current.current };
  }, [activeEditor]);
  const [pythonMenu, setPythonMenu] = useState<HTMLSpanElement | null>(null);
  useEffect(() =>
  {
    if (python) { return () => { void bridge.pythonShell.close(python.session).catch(reason => setError(String(reason))); }; }
  }, [python]);
  const [textInsertion, setTextInsertion] = useState<TextInsertionInfo | null>(null);
  const [acOptimization, setAcOptimization] = useState<AcOptimizationInfo | null>(null);
  const [temperatureOptimization, setTemperatureOptimization] = useState<TemperatureOptimizationInfo | null>(null);
  const [converters, setConverters] = useState<ConverterInfo | null>(null);
  const [ltspiceImport, setLtspiceImport] = useState<LtspiceImportInfo | null>(null);
  const [tinaImport, setTinaImport] = useState<TinaImportInfo | null>(null);
  const [componentBar, setComponentBar] = useState<ComponentBarView | null>(null);
  const [componentExplorer, setComponentExplorer] = useState<ExplorerInfo | null>(null);
  const [serial, setSerial] = useState<(MonitorInfo & { owner: string }) | null>(null);
  useEffect(() => {
    if (serial && serial.owner !== document.interactiveOwner) { setSerial(null); }
  }, [serial, document.interactiveOwner]);
  useEffect(() => {
    if (serial) { return () => { void bridge.serialMonitor.close(serial.session).catch(reason => setError(String(reason))); }; }
  }, [serial]);
  const [explorerActivation, setExplorerActivation] = useState(0);
  const [explorerReveal, setExplorerReveal] = useState<{ owner: string; at: Point } | null>(null);
  const [modelName, setModelName] = useState("");
  const [libraryPackage, setLibraryPackage] = useState<{ instance: number; owner: string }>();
  const [libraryModel, setLibraryModel] = useState<import("./parts/types").LocalModel>();
  const [libraryFunctions, setLibraryFunctions] = useState<Assignments>([]);
  const [libraryFootprint, setLibraryFootprint] = useState<FootprintChoice>();
  const placementOwner = useRef(document.interactiveOwner);
  placementOwner.current = document.interactiveOwner;
  const [cursor, setCursor] = useState<Point>({ x: 0, y: 0 });
  const [busy, setBusy] = useState(false);
  const [analysisRunId, setAnalysisRunId] = useState<string>();
  const running = useRef(false);
  const [workspaceRefresh, setWorkspaceRefresh] = useState(0);
  const handledWorkspaceRefresh = useRef(0);
  const [error, setError] = useState("");
  const theme = useTheme();
  const measurementUnit = useMeasurementUnit();
  const length = measurement(measurementUnit);
  const sheetBackground = useBlackCanvas("schematic");
  const plotBackground = useBlackCanvas("results");
  const [layout, setLayout] = useState(readWorkbenchLayout);
  const { showToolbar, sizes: { left: leftWidth, right: rightWidth, bottom: bottomHeight } } = layout;
  const tools = useToolWindows(layout, changeLayout, !!exam);
  const library = tools.library.visible;
  const properties = tools.properties.visible;
  const [examWidth, setExamWidth] = useState(312);
  const inspectorWidth = exam ? examWidth : tools.right ? rightWidth : 0;
  // A new run can reveal the results panel without changing its saved visibility.
  const [results, setResults] = useState(layout.results);
  useEffect(() => saveWorkbenchLayout(layout), [layout]);
  const [reloadedLibrary, setReloadedLibrary] = useState<LibrarySnapshot | null>(null);
  const [libraryMessage, setLibraryMessage] = useState("");
  const [indexMode, setIndexMode] = useState<bridge.LibraryIndexMode>();
  const [symbolRevision, setSymbolRevision] = useState(0);
  const [propertiesDialog, setPropertiesDialog] = useState<ComponentProperties | null>(null);
  const [footprintOwner, setFootprintOwner] = useState<string>();
  const [pcb, setPcb] = useState<PcbView>();
  const [pcbDocument, setPcbDocument] = useState<string>();
  const [pcbModified, setPcbModified] = useState(false);
  const [pcbBusy, setPcbBusy] = useState(false);
  const [pcbClose, requestPcbClose] = useState(0);
  const [recovery, setRecovery] = useState<RecoveryEntry[] | null>(null);
  const [pcbComponentWizard, setPcbComponentWizard] = useState(false);
  useEffect(() =>
  {
    if (footprintOwner !== document.interactiveOwner) { setFootprintOwner(undefined); }
  }, [footprintOwner, document.interactiveOwner]);
  const [markerDialog, setMarkerDialog] = useState<{ owner: string; previous: SheetNote } | null>(null);
  const [titleDraft, setTitleDraft] = useState<(bridge.TitleDraft & { owner: string }) | null>(null);
  const [reconciliation, setReconciliation] = useState<{ owner: string; initial: bridge.ReconciliationReview }>();
  const [titleError, setTitleError] = useState("");
  const [pictureProperties, setPictureProperties] = useState<{ owner: string; id: number; info: PicturePropertyInfo } | null>(null);
  const display = useDisplayOptions();
  // View > Show Digital Node States only filters what the sheet draws. It starts
  // checked so step-by-step levels keep appearing as they did before the command
  // existed, and it never touches the session that produces those levels.
  const [digitalStates, setDigitalStates] = useState(true);
  const schematic = useRef<SchematicHandle>(null);
  const [pickedPin, setPickedPin] = useState<{ owner: string; id: number; pin: number }>();
  const [netLabel, setNetLabel] = useState<{ owner: string; target: LabelTarget }>();
  const [probeReading, setProbeReading] = useState<NodalVoltageReading | string | null>(null);
  const [tablePick, setTablePick] = useState<TablePick>();
  const probePick = useRef(0);
  const [rulesReport, setRulesReport] = useState<RulesReport | null>(null);
  const [rulesVisible, setRulesVisible] = useState(false);
  const [equationVisible, setEquationVisible] = useState(false);
  const [interpreterVisible, setInterpreterVisible] = useState(false);
  const [interpreterActivation, setInterpreterActivation] = useState(0);
  const [generatedProgram, setGeneratedProgram] = useState<{ source: string }>();
  function showInterpreter(source?: string)
  {
    if (source !== undefined) { setGeneratedProgram({ source }); }
    setInterpreterVisible(true);
    setInterpreterActivation(current => current + 1);
  }
  const [netlistEditor, setNetlistEditor] = useState<NetlistEditorController | null>(null);
  const netlistOpening = useRef(false);
  const [netlistDocked, setNetlistDocked] = useState(true);
  const changingDock = useRef(false);
  const netlistCurrent = useRef(netlistEditor);
  netlistCurrent.current = netlistEditor;
  useEffect(() =>
  {
    let alive = true; let stop = () => {};
    void bridge.onNetlistExitRequested((info) =>
    {
      const controller = netlistCurrent.current ?? new NetlistEditorController(info, bridge.netlistEditorDialog);
      if (!netlistCurrent.current) { setNetlistEditor(controller); netlistCurrent.current = controller; }
      controller.requestExit();
    }).then((unlisten) => { if (alive) { stop = unlisten; } else { unlisten(); } }).catch((reason) => setError(String(reason)));
    return () => { alive = false; stop(); };
  }, []);
  const [aboutVisible, setAboutVisible] = useState(false);
  const [materialsReport, setMaterialsReport] = useState<MaterialsReport | null>(null);
  const [finderInfo, setFinderInfo] = useState<FinderInfo | null>(null);
  const [pageInfo, setPageInfo] = useState<PageInfo | null>(null);
  const [pageSetupVisible, setPageSetupVisible] = useState(false);
  const [printPreview, setPrintPreview] = useState<PrintPreviewInfo | null>(null);
  const [proteus, setProteus] = useState<ProteusReport | null>(null);
  const [multisim, setMultisim] = useState<MultisimReport | null>(null);
  const charts = useFlowchart(document, () => setActiveEditor("flowchart"), () => closePanel("flowchart"),
    setError, rulesOperation, snapshot => {
      setDocument(current => current.interactiveOwner === snapshot.interactiveOwner ? snapshot : current);
      setNetlist(""); setTool("select");
    });
  const [gerberPreview, setGerberPreview] = useState<GerberPreview | null>(null);
  const [partsDialog, setPartsDialog] = useState<{
    initial?: SymbolSelection; library?: SavedLibrary; onChanged?: (change?: LibraryChange) => void;
  }>();
  const [gerberOpening, setGerberOpening] = useState(false);
  const [gerberBusy, setGerberBusy] = useState(false);
  const [gerberClose, requestGerberClose] = useState(0);
  const sources = useSources(gerberPreview, setGerberPreview, setActiveEditor, activeEditor, setError, () => {
    if (!gerberPreview) { return; }
    void bridge.closeGerberLayers(gerberPreview.session).catch(reason => setError(String(reason)));
    setGerberPreview(null); requestGerberClose(0); setGerberBusy(false);
    if (isSource(activeEditor)) { setActiveEditor(undefined); } else { closePanel("gerber"); }
  });
  async function openGerber()
  {
    if (gerberPreview) { setActiveEditor("gerber"); return; }
    setError(""); setGerberOpening(true);
    try
    {
      const preview = await bridge.openGerberLayers();
      if (preview) { setGerberPreview(preview); setActiveEditor("gerber"); }
    }
    catch (reason) { setError(String(reason)); }
    finally { setGerberOpening(false); }
  }
  const [spiceExport, setSpiceExport] = useState<SpiceExportInfo | null>(null);
  const [tinaExport, setTinaExport] = useState<{ error: string }>();
  const [automaticPrint, setAutomaticPrint] = useState(false);
  const [equationActivation, setEquationActivation] = useState(0);
  const [equationResult, setEquationResult] = useState<{ expression: string }>();
  const [rulesReveal, setRulesReveal] = useState<number[] | null>(null);
  useEffect(() =>
  {
    if (explorerReveal && explorerReveal.owner === document.documentId && schematic.current?.documentId === explorerReveal.owner)
    {
      schematic.current.revealPoint(explorerReveal.at); setExplorerReveal(null);
    }
  }, [document, explorerReveal]);
  useEffect(() =>
  {
    if (document.rules)
    {
      setRulesReport(document.rules);
      if (document.rules.showWindow) { setRulesVisible(true); }
    }
    else { setRulesReport(null); setRulesVisible(false); }
  }, [document.rules]);
  useEffect(() =>
  {
    if (rulesReveal)
    {
      if (rulesReveal.length) { schematic.current?.reveal(rulesReveal); }
      else { schematic.current?.fit(); }
      setRulesReveal(null);
    }
  }, [document, rulesReveal]);
  async function rulesOperation<T>(action: () => Promise<T>): Promise<T>
  {
    if (running.current) { throw new Error("Another operation is running."); }
    interactiveController.setPaused(true);
    running.current = true; setBusy(true);
    try { return await action(); }
    finally { running.current = false; setBusy(false); interactiveController.setPaused(false); }
  }
  async function recheckRules()
  {
    await rulesOperation(async () =>
    {
      const report = await bridge.checkElectricalRules();
      setRulesReport(report); setRulesVisible(true);
    });
  }
  async function selectRules(index: number)
  {
    if (!rulesReport) { return; }
    await rulesOperation(async () =>
    {
      const snapshot = await bridge.selectRulesResult(rulesReport.session, index);
      setDocument(snapshot); setRulesReveal(snapshot.selected); setTool("select"); setNetlist("");
      await refreshAnalysis();
    });
  }
  async function changeRules(options: RulesOptions)
  {
    await rulesOperation(async () =>
    {
      await bridge.changeRulesOptions(options);
      setRulesReport((report) => report ? { ...report, options } : null);
    });
  }
  async function closeRules()
  {
    await rulesOperation(bridge.closeElectricalRules);
    setRulesVisible(false); schematic.current?.focus();
  }
  async function leaveMacroScope()
  {
    await rulesOperation(async () =>
    {
      const snapshot = await bridge.leaveMacroScope();
      setDocument(snapshot); setRulesReveal(snapshot.selected); setTool("select"); setNetlist("");
      schematic.current?.focus(); await refreshAnalysis();
    });
  }
  async function enterMacroScope()
  {
    await rulesOperation(async () =>
    {
      const snapshot = await bridge.enterMacroScope();
      setDocument(snapshot); setRulesReveal([]); setTool("select"); setNetlist("");
      schematic.current?.focus(); await refreshAnalysis();
    });
  }
  function previewPicture(owner: string, preview: SheetPicture)
  {
    setClipboardPlacement({ type: "pastePicture", owner, preview });
    setTool("pastePicture");
    schematic.current?.focus();
  }
  const [ibisDraft, setIbisDraft] = useState<IbisDraft>();
  const [wizardOwner, setWizardOwner] = useState<string>();
  const [macroDraft, setMacroDraft] = useState<MacroPropertiesDraft>();
  const [blockDraft, setBlockDraft] = useState<{ token: string; name: string; editing?: { spec: BlockSpec; kind: "macro" | "block" }; preview: (spec: BlockSpec) => Promise<import("./types").ModelPreview> }>();
  const wizardToken = useRef<string | null>(null);
  const wizardGeneration = useRef(0);
  const [pendingMacro, setPendingMacro] = useState<{ owner: string; token: string; preview: import("./types").ModelPreview; block?: boolean }>();
  function discardWizard()
  {
    wizardGeneration.current += 1;
    const token = wizardToken.current;
    wizardToken.current = null;
    setWizardOwner(undefined); setBlockDraft(undefined); setIbisDraft(undefined); setMacroDraft(undefined); setPendingMacro(undefined);
    if (token) { void bridge.discardMacroWizard(token).catch((reason) => setError(String(reason))); }
  }
  useEffect(() =>
  {
    if ((wizardOwner && wizardOwner !== document.interactiveOwner) ||
        (pendingMacro && (pendingMacro.owner !== document.interactiveOwner || tool !== "placeMacro")))
    {
      discardWizard();
      if (tool === "placeMacro") { setTool("select"); }
    }
  }, [wizardOwner, pendingMacro, document.interactiveOwner, tool]);
  async function loadMacroSource(request: MacroRequest)
  {
    if (!wizardOwner || placementOwner.current !== wizardOwner) { return null; }
    const generation = wizardGeneration.current;
    const previous = wizardToken.current;
    if (request.kind === "member" && request.token !== previous) { throw new Error("Choose the ZIP file again."); }
    const source = await (request.kind === "member" ? bridge.selectMacroMember(request.token, request.index)
      : request.kind === "web" ? bridge.downloadMacroSource(wizardOwner, request.url)
      : request.kind === "current" ? bridge.currentMacroSource(wizardOwner) : bridge.browseMacroSource(wizardOwner));
    if (source && (placementOwner.current !== wizardOwner || generation !== wizardGeneration.current || previous !== wizardToken.current))
    {
      await bridge.discardMacroWizard(source.token);
      throw new Error("The active sheet changed. Reopen the wizard.");
    }
    if (request.kind === "member" && (source?.token !== previous || source?.member !== request.index))
    {
      throw new Error("The archive selection changed. Choose the file again.");
    }
    if (source) { wizardToken.current = source.token; }
    return source;
  }
  async function finishMacro(spec: import("./macro-wizard/types").MacroSpec)
  {
    if (!wizardOwner || spec.token !== wizardToken.current) { return false; }
    const preview = await bridge.saveNewMacro(spec);
    if (!preview) { return false; }
    return stageMacro(wizardOwner, { token: spec.token, preview });
  }
  async function openMacroProperties()
  {
    const owner = document.interactiveOwner;
    if (!editableMacro || !owner) { return; }
    setError("");
    try
    {
      await rulesOperation(async () =>
      {
        const draft = await bridge.beginMacroProperties(owner, selectedParts[0].id);
        if (placementOwner.current !== owner)
        {
          await bridge.discardMacroWizard(draft.token);
          throw new Error("The active sheet changed. Reopen Edit Macro Properties.");
        }
        if (pendingMacro) { discardWizard(); }
        setTool("select");
        wizardToken.current = draft.token;
        setMacroDraft(draft);
        setWizardOwner(owner);
      });
    }
    catch (reason) { setError(String(reason)); }
  }
  async function applyMacroProperties(spec: MacroPropertiesSpec)
  {
    if (!wizardOwner || wizardOwner !== placementOwner.current || spec.token !== wizardToken.current)
    {
      throw new Error("This session expired. Reopen Edit Macro Properties.");
    }
    const snapshot = await rulesOperation(() => bridge.commitMacroProperties(spec));
    if (wizardOwner !== placementOwner.current || spec.token !== wizardToken.current) { return; }
    wizardToken.current = null;
    setWizardOwner(undefined); setMacroDraft(undefined);
    setDocument(snapshot); setNetlist(""); setTool("select");
    requestAnimationFrame(() => schematic.current?.focus());
  }
  async function openBlockWizard(editId?: number)
  {
    const owner = document.interactiveOwner;
    if (!tsmEditable || !owner || wizardOwner) { return; }
    setError("");
    try
    {
      await rulesOperation(async () =>
      {
        const kind = editId === undefined ? undefined : symbolEditor;
        if (editId !== undefined && (!kind || selectedParts[0]?.id !== editId)) { return; }
        const draft = editId === undefined ? await bridge.beginBlockWizard(owner) : await bridge.beginSymbolEdit(owner, editId);
        if (placementOwner.current !== owner)
        {
          await bridge.discardMacroWizard(draft.token);
          throw new Error("The active sheet changed. Reopen the symbol editor.");
        }
        wizardToken.current = draft.token;
        setPendingMacro(undefined); setTool("select");
        const preview = (spec: BlockSpec) => bridge.previewBlock(draft.token, spec);
        if ("spec" in draft && kind)
        {
          setBlockDraft({ token: draft.token, name: draft.spec.name, editing: { spec: draft.spec, kind }, preview });
        }
        else if ("name" in draft) { setBlockDraft({ ...draft, preview }); }
        setWizardOwner(owner);
      });
    }
    catch (reason) { setError(String(reason)); }
  }
  async function finishBlock(spec: BlockSpec)
  {
    if (!wizardOwner || !blockDraft || blockDraft.token !== wizardToken.current)
    {
      throw new Error("The block session expired. Open Block Wizard again.");
    }
    if (blockDraft.editing)
    {
      const snapshot = await bridge.commitSymbolEdit(blockDraft.token, spec);
      wizardToken.current = null;
      setWizardOwner(undefined); setBlockDraft(undefined);
      setDocument(snapshot); setNetlist(""); setTool("select");
      requestAnimationFrame(() => schematic.current?.focus());
      return;
    }
    const preview = await bridge.stageBlock(blockDraft.token, spec);
    await stageMacro(wizardOwner, { token: blockDraft.token, preview, block: true });
  }
  async function openIbis()
  {
    const owner = document.interactiveOwner;
    if (!tsmEditable || !owner || wizardOwner) { return; }
    setError("");
    try
    {
      await rulesOperation(async () =>
      {
        const draft = await bridge.beginIbisImport(owner);
        if (!draft) { return; }
        if (placementOwner.current !== owner)
        {
          await bridge.discardMacroWizard(draft.token);
          throw new Error("The active sheet changed. Import the IBIS library again.");
        }
        if (pendingMacro) { discardWizard(); }
        setTool("select");
        wizardToken.current = draft.token;
        setIbisDraft(draft);
        setWizardOwner(owner);
      });
    }
    catch (reason) { setError(String(reason)); }
  }
  async function placeIbis(spec: IbisSelection)
  {
    if (!wizardOwner || spec.token !== wizardToken.current) { throw new Error("Reopen the IBIS library."); }
    const preview = await bridge.stageIbisReceiver(spec);
    if (wizardToken.current !== spec.token) { return; }
    await stageMacro(wizardOwner, { token: spec.token, preview });
    setIbisDraft(undefined);
  }
  async function refreshSpiceLink(owner: string, id: number)
  {
    setError("");
    try
    {
      await rulesOperation(async () =>
      {
        const updated = await bridge.refreshSpiceLink(owner, id);
        if (!updated) { return; }
        setDocument(updated);
        setNetlist("");
      });
    }
    catch (reason) { setError(String(reason)); }
  }
  async function insertMacro()
  {
    const owner = document.interactiveOwner;
    if (!tsmEditable || !owner || wizardOwner) { return; }
    setError("");
    try
    {
      await rulesOperation(async () =>
      {
        const picked = await bridge.beginInsertMacro(owner);
        if (picked) { await stageMacro(owner, picked); }
      });
    }
    catch (reason) { setError(String(reason)); }
  }
  async function stageMacro(owner: string, picked: { token: string; preview: import("./types").ModelPreview; block?: boolean })
  {
    if (placementOwner.current !== owner)
    {
      await bridge.discardMacroWizard(picked.token);
      throw new Error("The active sheet changed before macro placement.");
    }
    wizardToken.current = picked.token;
    setPendingMacro({ ...picked, owner });
    setTool("placeMacro"); setWizardOwner(undefined); setBlockDraft(undefined);
    requestAnimationFrame(() => schematic.current?.focus());
    return true;
  }
  async function openReconciliation()
  {
    const owner = document.interactiveOwner;
    if (!editable || !owner || reconciliation || running.current) { return; }
    setError("");
    try
    {
      const initial = await rulesOperation(() => bridge.beginReconciliation(owner));
      if (placementOwner.current !== owner)
      {
        await bridge.discardReconciliation(initial.token);
        throw new Error("The active sheet changed. Open Reconcile again.");
      }
      setTool("select");
      setReconciliation({ owner, initial });
    }
    catch (reason) { setError(String(reason)); }
  }
  function closeReconciliation(snapshot?: Snapshot, error?: string)
  {
    setReconciliation(undefined);
    if (error) { setError(error); }
    if (reconciliation?.owner !== placementOwner.current)
    {
      setError("The active sheet changed. Open Reconcile again.");
      return;
    }
    if (snapshot)
    {
      setDocument(snapshot); setNetlist("");
      void refreshAnalysis().catch((reason) => setError(String(reason)));
    }
    schematic.current?.focus();
  }
  async function openTitleBlock(id: number | null)
  {
    const owner = document.interactiveOwner;
    if (!owner || document.access !== "edit" || titleDraft) { return; }
    setError(""); setTitleError("");
    try
    {
      await rulesOperation(async () =>
      {
        const draft = await bridge.beginTitleBlock(owner, id);
        if (!draft) { return; }
        if (placementOwner.current !== owner)
        {
          await bridge.discardTitleBlock(draft.token);
          throw new Error("The active sheet changed. Open Title Block again.");
        }
        setTool("select");
        setTitleDraft({ ...draft, owner });
      });
    }
    catch (reason) { setError(String(reason)); }
  }
  async function commitTitle(values: string[], alignment: number)
  {
    if (!titleDraft || running.current) { return; }
    try
    {
      await rulesOperation(async () =>
      {
        const { owner, token } = titleDraft;
        setDocument(await bridge.commitTitleBlock(owner, token, values, alignment));
        setTitleDraft(null);
        schematic.current?.focus();
      });
    }
    catch (reason) { setTitleError(String(reason)); }
  }
  function cancelTitle()
  {
    if (!titleDraft || running.current) { return; }
    setTitleDraft(null);
    void bridge.discardTitleBlock(titleDraft.token).catch((reason) => setError(String(reason)));
    schematic.current?.focus();
  }
  async function insertGraphics()
  {
    const owner = document.interactiveOwner;
    if (!owner) { return; }
    await rulesOperation(async () =>
    {
      setError("");
      const staged = await bridge.insertGraphics(owner);
      if (!staged) { return; }
      if (!staged.pendingPicture || staged.interactiveOwner !== owner)
      {
        if (staged.pendingPicture && staged.interactiveOwner)
        {
          await bridge.discardSchematicPicture(staged.interactiveOwner, staged.pendingPicture.id);
        }
        throw new Error("The active schematic changed. Insert the picture again.");
      }
      previewPicture(owner, staged.pendingPicture);
    });
  }
  async function importSchematic(owner: string, format: "xml" | "kicad")
  {
    await rulesOperation(async () =>
    {
      setError("");
      const imported = await (format === "xml" ? bridge.importSchematicXml : bridge.importKicadSchematic)(owner);
      if (!imported) { return; }
      if ("translation" in imported)
      {
        if (placementOwner.current !== owner)
        {
          await bridge.finishXmlTranslation(imported.translation.token, false);
          return;
        }
        setTranslation({ ...imported.translation, owner });
        return;
      }
      const snapshot = await fileAction(async () => imported);
      if (format === "xml") { setDocument(snapshot); return; }
      // Keep the hierarchy summary in the banner and longer mapping warnings
      // in the scrollable Output panel so they cannot crowd out the drawing.
      const [summary, ...warnings] = snapshot.notices;
      setDocument({ ...snapshot, notices: summary ? [summary] : [] });
      setRulesReveal([]);
      if (warnings.length)
      {
        setOutput(warnings.join("\n")); setOutputTab("Output"); setResults(true);
      }
    });
  }
  useEffect(() =>
  {
    if (!translation || busy || document.interactiveOwner === translation.owner) { return; }
    setTranslation(null);
    void bridge.finishXmlTranslation(translation.token, false).catch(reason => setError(String(reason)));
  }, [translation, busy, document.interactiveOwner]);

  async function finishTranslation(apply: boolean)
  {
    if (!translation || running.current) { return; }
    const { owner, token } = translation;
    try
    {
      const snapshot = await rulesOperation(() => bridge.finishXmlTranslation(token, apply && owner === placementOwner.current));
      if (!apply || owner !== placementOwner.current) { return; }
      if (!snapshot || snapshot.interactiveOwner !== owner)
      {
        throw new Error("The active schematic changed. Import the translation again.");
      }
      setDocument(current => current.interactiveOwner === owner ? snapshot : current);
    }
    catch (reason) { setError(String(reason)); }
    finally { setTranslation(null); }
  }

  async function exportTinaCircuit()
  {
    setTinaExport({ error: "" });
    try
    {
      const path = await rulesOperation(bridge.exportTinaCircuit);
      setTinaExport(undefined);
      if (path)
      {
        setOutput(`Exported TINA circuit to ${path}`);
        setOutputTab("Output");
        setResults(true);
      }
    }
    catch (why) { setTinaExport({ error: String(why) }); }
  }
  async function exportSchematicXml(source: string)
  {
    await rulesOperation(async () =>
    {
      setError("");
      const path = await bridge.exportSchematicXml(source);
      if (path)
      {
        setOutput(`Exported schematic XML to ${path}`);
        setOutputTab("Output");
        setResults(true);
      }
    });
  }
  async function exportAltiumSchematic(source: string)
  {
    await rulesOperation(async () =>
    {
      setError("");
      const path = await bridge.exportAltiumSchematic(source);
      if (path)
      {
        setOutput(`Exported Altium schematic to ${path}\nThe electrical sheet uses generic symbols and pin names as designators. Graphics and simulation settings are omitted.`);
        setOutputTab("Output");
        setResults(true);
      }
    });
  }
  async function exportPcb(owner: string)
  {
    await rulesOperation(async () =>
    {
      setError("");
      const paths = await bridge.exportPcb(owner);
      if (paths?.length)
      {
        setOutput(`PCB export complete\n${paths.join("\n")}`);
        setOutputTab("Output");
        setResults(true);
      }
    });
  }
  async function exportPicture()
  {
    await rulesOperation(async () =>
    {
      setError("");
      if (!document.pictureSource || !schematic.current) { throw new Error("No schematic picture is available."); }
      const items = [...document.parts, ...document.wires, ...document.shapes, ...document.notes, ...(document.pictures ?? []), ...(document.titleBlocks ?? [])];
      const image = await schematic.current.copyArtwork(items.map(item => item.id), true);
      const path = await bridge.exportSchematicPicture(document.pictureSource, image);
      if (path)
      {
        setOutput(`Exported picture: ${path}`); setOutputTab("Output"); setResults(true);
      }
    });
  }
  async function exportMacro()
  {
    await rulesOperation(async () =>
    {
      const path = await bridge.exportMacro();
      if (path)
      {
        setOutput(`Exported macro: ${path}`); setOutputTab("Output"); setResults(true);
      }
    });
  }
  async function openMaterials()
  {
    await rulesOperation(async () => setMaterialsReport(await bridge.openMaterials()));
  }
  async function openFinder()
  {
    await rulesOperation(async () => setFinderInfo(await bridge.openFinder()));
  }
  function acceptFinder(choice: FinderChoice)
  {
    if (choice.documentId !== document.documentId) { throw new Error("The active circuit changed. Reopen Find Component."); }
    setModelName(choice.name); setTool(choice.tool);
  }
  const [outputTab, setOutputTab] = useState("Output");
  const [output, setOutput] = useState("Ready. Open the voltage divider from File, then run DC operating point.\n\nMiddle-drag to pan · Ctrl+wheel to zoom · Home to fit · R/C/L/V/G to place · W to wire · N for net labels");
  const [netlist, setNetlist] = useState("");
  const [analysis, setAnalysis] = useState(emptyAnalysis);
  const [resultsWindow, setResultsWindow] = useState(false);
  const interactivePage = useRef<string | null>(null);
  const interactiveCallbacks = useRef({
    accept: (_status: InteractiveStatus, _operation: InteractiveOperation) => {},
    error: (_reason: string, _owner: string) => {},
  });
  const [interactiveController] = useState(() => new InteractiveController(bridge.interactivePort,
    (status, operation) => interactiveCallbacks.current.accept(status, operation),
    (reason, owner) => interactiveCallbacks.current.error(reason, owner)));
  const interactive = useSyncExternalStore(interactiveController.subscribe, interactiveController.getSnapshot);
  interactiveCallbacks.current = {
    accept: acceptInteractiveStatus,
    error: (reason, owner) =>
    {
      if (owner === document.interactiveOwner)
      {
        setError(reason);
      }
    },
  };
  useLayoutEffect(() =>
  {
    interactivePage.current = null;
    interactiveController.setOwner(bridge.native ? document.interactiveOwner ?? null : null);
    return () => interactiveController.setOwner(null);
  }, [interactiveController, document.interactiveOwner]);
  useLayoutEffect(() => interactiveController.setPaused(busy), [interactiveController, busy]);
  useEffect(() => interactiveController.sourceChanged(), [interactiveController, document]);
  useEffect(() =>
  {
    if (!bridge.native)
    {
      return;
    }
    const timer = window.setInterval(() => interactiveController.pulse(), INTERACTIVE_INTERVAL_MS);
    return () => window.clearInterval(timer);
  }, [interactiveController]);
  const resultSessions = useRef(new Map<string, Map<string | AnalysisRun, ResultSession>>());
  const documentViews = useRef(new Map<string, DocumentView>());
  const cameras = useRef(new Map<string, Camera>());
  const emptySession = useRef(new ResultSession());
  function presentationSession(run: AnalysisRun): ResultSession
  {
    const identity = run.id ?? run;
    const owner = document.documentId ?? "preview";
    let sessions = resultSessions.current.get(owner);
    if (!sessions) { sessions = new Map(); resultSessions.current.set(owner, sessions); }
    let session = sessions.get(identity);
    if (!session) { session = new ResultSession(run); sessions.set(identity, session); }
    return session;
  }
  const resultPages = analysis.pages ?? (analysis.result?.id ? [{ id: analysis.result.id, name: analysis.result.title, title: analysis.result.title, summary: analysis.result.summary }] : []);
  useEffect(() =>
  {
    if (!analysis.pages) { return; }
    const retained = new Set(analysis.pages.map((page) => page.id));
    const sessions = resultSessions.current.get(document.documentId ?? "preview");
    if (sessions)
    {
      for (const identity of sessions.keys()) { if (typeof identity === "string" && !retained.has(identity)) { sessions.delete(identity); } }
    }
  }, [analysis.pages, document.documentId]);
  const [templateEdits, setTemplateEdits] = useState<Map<string, bridge.CircuitTemplate>>(new Map());
  function rememberTemplate(tab: string, entry: bridge.CircuitTemplate)
  {
    setTemplateEdits(current => new Map(current).set(tab, entry));
  }
  useEffect(() =>
  {
    if (!document.documents) { return; }
    const retained = new Set(document.documents.map((tab) => tab.id));
    setTemplateEdits(current => {
      if (!current.size || [...current.keys()].every(id => retained.has(id))) { return current; }
      return new Map([...current].filter(([id]) => retained.has(id)));
    });
    for (const cache of [resultSessions.current, documentViews.current, cameras.current])
    {
      for (const id of cache.keys()) { if (!retained.has(id)) { cache.delete(id); } }
    }
  }, [document.documents]);
  async function changeResultPage(action: ResultPageAction)
  {
    await rulesOperation(async () =>
    {
      const status = await bridge.changeResultPage(action);
      acceptAnalysisStatus(status);
      if (status.result)
      {
        setOutput(runText(status.result));
        if (status.result.nodalTable) { setOutputTab("Table"); }
      }
      else { setOutput("No result pages."); setOutputTab("Output"); }
    });
  }
  const [dialog, setDialog] = useState<"dc" | "transient" | "ac" | "acNodal" | "acTable" | "acTime" | "network" | "multisine" | "temperature" | "series" | "spectrum" | "timing" | "systemVerilog" | "imageImport" | "logicDesign" | "filterDesign" | null>(null);
  const [logicDesign, setLogicDesign] = useState(newFunction);
  const [filterDesign, setFilterDesign] = useState(newFilter);
  const [timingSetup, setTimingSetup] = useState<Awaited<ReturnType<typeof bridge.openDigitalTiming>>>();
  function openDigitalTiming()
  {
    void rulesOperation(async () =>
    {
      setError("");
      const setup = await bridge.openDigitalTiming();
      if (setup.owner !== placementOwner.current) { throw new Error("The active circuit changed. Reopen Digital Timing Analysis."); }
      if (setup.repeatTiming)
      {
        setAnalysis(status => ({ ...status, canRepeat: true, repeatTiming: true, repeatSymbolic: undefined,
          repeatSeries: null, repeatSpectrum: false, repeatNoise: false }));
      }
      setTimingSetup(setup);
      setDialog("timing");
    }).catch((reason) => setError(String(reason)));
  }
  function startInteractive()
  {
    if (hdlDebuggerEnabled && interactiveStatus?.mode === "digital" && document.symbols.some(symbol => symbol.hdlSource))
    {
      openDigitalTiming();
      return;
    }
    setError("");
    void interactiveController.start();
  }
  const [seriesSource, setSeriesSource] = useState<SeriesSource | undefined>();
  function openSeries(source?: SeriesSource) { setSeriesSource(source); setDialog("series"); }
  function showAnalysisCurves(status: AnalysisStatus)
  {
    interactiveController.setPaused(true);
    acceptAnalysisStatus(status); setResults(true); setResultsWindow(true); setOutputTab("Curves");
    if (status.result) { setOutput(runText(status.result)); }
    interactiveController.setPaused(false);
  }
  function seriesDrawn(status: AnalysisStatus)
  {
    setDialog(null);
    showAnalysisCurves(status);
  }
  async function refreshProject(owner?: string)
  {
    const snapshot = await bridge.readSnapshot();
    setDocument(current => current.documentId === snapshot.documentId &&
      (!owner || (current.interactiveOwner === owner && snapshot.interactiveOwner === owner)) ? snapshot : current);
  }
  const [frequencySettings, setFrequencySettings] = useState<Record<string, FrequencySettings>>({});
  const frequencyKey = `${document.interactiveOwner}:${dialog}`;
  const [acSettings, setAcSettings] = useState(() => structuredClone(defaultAc));
  const [dcSettings, setDcSettings] = useState(() => structuredClone(defaultDc));
  const [dcTab, setDcTab] = useState(0);
  const [transientSettings, setTransientSettings] = useState(() => structuredClone(defaultTransient));
  const [temperatureSettings, setTemperatureSettings] = useState(() => structuredClone(defaultTemperature));
  useEffect(() => { void bridge.readSnapshot().then(setDocument).catch((reason) => setError(String(reason))); }, []);
  useEffect(() =>
  {
    if (!bridge.native) { return; }
    let active = true;
    let stop = () => {};
    void bridge.onAutosaveError(setError).then(unlisten => { if (active) { stop = unlisten; } else { unlisten(); } })
      .catch(reason => { if (active) { setError(String(reason)); } });
    void bridge.autosaveHistory().then(entries =>
    {
      if (active && Array.isArray(entries) && entries.some(entry => entry.interrupted)) { setRecovery(entries); }
    }).catch(reason => { if (active) { setError(String(reason)); } });
    return () => { active = false; stop(); };
  }, []);
  useEffect(() =>
  {
    if (bridge.native) { void bridge.readAutoWire().then(setAutoWire).catch((reason) => setError(String(reason))); }
    if (bridge.native) { void restoreSheetPreferences(bridge.readSchematicEditorOptions).catch(reason => setError(String(reason))); }
    if (bridge.native) { void bridge.readSchematicLock().then(setSchematicLocked).catch((reason) => setError(String(reason))); }
  }, []);
  useEffect(() =>
  {
    if (bridge.native) { void bridge.readPageLayout().then(setPageLayout).catch((reason) => setError(String(reason))); }
  }, []);
  useEffect(() =>
  {
    if (bridge.native) { void bridge.readLanguage().then(setLanguage).catch((reason) => setError(String(reason))); }
  }, []);
  useEffect(() =>
  {
    if (bridge.native) { void bridge.readPcbLibrary().then(setPcbLibrary).catch((reason) => setError(String(reason))); }
  }, []);
  useEffect(() =>
  {
    if (bridge.native) { void bridge.readWireIds().then(setWireIds).catch((reason) => setError(String(reason))); }
  }, []);
  useEffect(() =>
  {
    if (bridge.native) { void bridge.analysisSwitch("faults").then(setFaultsEnabled).catch((reason) => setError(String(reason))); }
  }, []);
  useEffect(() =>
  {
    if (bridge.native) { void bridge.analysisSwitch("stress").then(setStressEnabled).catch((reason) => setError(String(reason))); }
  }, []);
  useEffect(() =>
  {
    if (bridge.native) { void bridge.analysisSwitch("powerDissipation").then(setPowerDissipationEnabled).catch((reason) => setError(String(reason))); }
  }, []);
  useEffect(() =>
  {
    if (bridge.native) { void bridge.analysisSwitch("mcuDebugger").then(setMcuDebuggerEnabled).catch((reason) => setError(String(reason))); }
  }, []);
  useEffect(() =>
  {
    if (bridge.native) { void bridge.analysisSwitch("hdlDebugger").then(setHdlDebuggerEnabled).catch((reason) => setError(String(reason))); }
  }, []);
  useEffect(() =>
  {
    if (bridge.native) { void bridge.analysisSwitch("fastAnalytic").then(setFastAnalyticEnabled).catch((reason) => setError(String(reason))); }
  }, []);
  function acceptAnalysisStatus(status: AnalysisStatus)
  {
    if (status.result)
    {
      presentationSession(status.result).reconcileRun(status.result);
    }
    setAnalysis(status);
    if (status.settings)
    {
      setAcSettings(structuredClone(status.settings.acTransfer));
      setDcSettings(structuredClone(status.settings.dcTransfer));
      setTransientSettings(structuredClone(status.settings.transient));
      setTemperatureSettings(structuredClone(status.settings.temperature));
    }
  }
  function acceptInteractiveStatus(status: InteractiveStatus, operation: InteractiveOperation)
  {
    if (status.owner !== document.interactiveOwner)
    {
      return;
    }
    const next = status.analysis.result;
    const previous = analysis.result;
    acceptAnalysisStatus(status.analysis);
    const firstVisible = !!status.page && status.page !== interactivePage.current;
    interactivePage.current = status.page;
    const singleShot = operation === "start" && status.mode === "transientSingleShot" && next && next.id !== previous?.id;
    if (next && (firstVisible || singleShot || (previous && output === runText(previous))))
    {
      setOutput(runText(next));
    }
    if (next && ((firstVisible && next.id === status.page) || singleShot))
    {
      setResults(true);
      setOutputTab(next.table.rows.length > 1 || next.plots ? "Curves" : "Table");
    }
  }
  useEffect(() =>
  {
    if (!bridge.native)
    {
      void bridge.readAnalysisStatus().then(acceptAnalysisStatus).catch((reason) => setError(String(reason)));
    }
  }, []);
  async function refreshAnalysis()
  {
    const status = await bridge.readAnalysisStatus();
    acceptAnalysisStatus(status);
    return status;
  }
  function createDesign(action: () => Promise<Snapshot>)
  {
    return rulesOperation(async () =>
    {
      setDocument(await fileAction(action));
      setRulesReveal([]);
      setDialog(null);
    });
  }
  async function fileAction(action: () => Promise<Snapshot>): Promise<Snapshot>
  {
    const previous = document.documentId;
    const snapshot = await action();
    const status = await bridge.readAnalysisStatus();
    if (snapshot.documentId !== previous)
    {
      if (previous)
      {
        documentViews.current.set(previous, { output, outputTab, netlist, resultsWindow, rulesVisible,
          acSettings, dcSettings, dcTab, transientSettings, temperatureSettings });
      }
      const saved = snapshot.documentId ? documentViews.current.get(snapshot.documentId) : undefined;
      setOutput(saved?.output ?? (status.result ? runText(status.result) : "Ready."));
      setOutputTab(saved?.outputTab ?? "Output"); setNetlist(saved?.netlist ?? "");
      setResultsWindow(saved?.resultsWindow ?? false); setRulesVisible(saved?.rulesVisible ?? false);
      setAcSettings(structuredClone(status.settings?.acTransfer ?? saved?.acSettings ?? defaultAc));
      setDcSettings(structuredClone(status.settings?.dcTransfer ?? saved?.dcSettings ?? defaultDc)); setDcTab(saved?.dcTab ?? 0);
      setTransientSettings(structuredClone(status.settings?.transient ?? saved?.transientSettings ?? defaultTransient));
      setTemperatureSettings(structuredClone(status.settings?.temperature ?? saved?.temperatureSettings ?? defaultTemperature));
      setTool("select"); setModelName(""); setCursor({ x: 0, y: 0 });
      setPropertiesDialog(null); setPictureProperties(null); setDialog(null); setRulesReveal(null);
      setGlobalParameters(null);
      setDesignSession(null);
      setTextInsertion(null);
      if (acOptimization) { void bridge.cancelAcOptimization(acOptimization.session).catch((reason) => setError(String(reason))); }
      setAcOptimization(null);
      if (temperatureOptimization) { void bridge.cancelTemperatureOptimization(temperatureOptimization.session).catch((reason) => setError(String(reason))); }
      setTemperatureOptimization(null);
      setMaterialsReport(null);
      setFinderInfo(null);
      setPrintPreview(null);
      setSpiceCommands(null);
    }
    setAnalysis(status);
    return snapshot;
  }
  async function importLtspice(action: LtspiceImportAction): Promise<LtspiceImportReply>
  {
    return rulesOperation(async () =>
    {
      const reply = await bridge.ltspiceImport(action);
      if (reply.document)
      {
        const snapshot = await fileAction(async () => reply.document!);
        setDocument(snapshot);
      }
      return reply;
    });
  }
  async function converterAction(action: ConverterAction): Promise<ConverterReply>
  {
    return rulesOperation(async () =>
    {
      const reply = await bridge.converterDialog(action);
      if (reply.document) { setDocument(await fileAction(async () => reply.document!)); }
      if (reply.notice && !reply.info) { setError(reply.notice); }
      return reply;
    });
  }
  function applyDesign(session: DesignSession, run: boolean)
  {
    return rulesOperation(async () =>
    {
      const snapshot = await bridge.applyDesignTool(session, run);
      setDocument(snapshot);
      setNetlist("");
      if (run)
      {
        try { return await bridge.openDesignTool(); }
        catch (reason) { setError(`Design applied. Could not reopen the Design Tool. ${String(reason)}`); }
      }
      setDesignSession(null);
      return null;
    });
  }
  async function openParameters(attached?: number)
  {
    if (globalParameters) { return; }
    const owner = document.interactiveOwner;
    // A double-click can arrive while the first click's selection is still pending.
    const info = attached === undefined ? await rulesOperation(() => bridge.openGlobalParameters())
      : await bridge.openGlobalParameters(attached);
    if (placementOwner.current !== owner)
    {
      await bridge.changeGlobalParameters(info.session, { type: "cancel" });
      return;
    }
    setGlobalParameters(info);
  }
  async function globalParameterAction(session: string, action: GlobalParameterAction)
  {
    return rulesOperation(async () =>
    {
      const reply = await bridge.changeGlobalParameters(session, action);
      if (reply.document) { setDocument(reply.document); }
      if (reply.changed) { setNetlist(""); }
      return reply;
    });
  }
  async function spiceCommandAction(session: string, action: SpiceCommandEditorAction)
  {
    await rulesOperation(async () =>
    {
      if (action.type === "execute")
      {
        const { document: snapshot, status, published, issues } = await bridge.executeSpiceCommands(session, action.rows);
        if (snapshot) { setDocument(snapshot); setNetlist(""); }
        if (status) { acceptAnalysisStatus(status); }
        if (issues.length)
        {
          setOutput(issues.join("\n")); setOutputTab("Output"); setResults(true);
        }
        else if (published && status?.result)
        {
          setOutput(runText(status.result)); setOutputTab("Curves"); setResults(true);
        }
        return;
      }
      const snapshot = await bridge.changeSpiceCommands(session, action);
      if (snapshot) { setDocument(snapshot); setNetlist(""); }
    });
  }
  async function openText(target: Point | number)
  {
    const owner = document.interactiveOwner;
    if (!owner || document.access !== "edit" || textInsertion) { return; }
    if (typeof target === "number")
    {
      const note = document.notes.find((candidate) => candidate.id === target);
      if (!note || !editableAnnotationText(note, document.format === "tsc")) { return; }
    }
    const info = typeof target === "number" ? await bridge.openEditText(owner, target)
      : await rulesOperation(() => bridge.openInsertText(owner, target));
    if (placementOwner.current !== owner)
    {
      await bridge.changeInsertText(info.session, { type: "cancel" });
      return;
    }
    setTextInsertion(info);
  }
  async function textInsertionAction(session: string, action: TextInsertionAction)
  {
    await rulesOperation(async () =>
    {
      const snapshot = await bridge.changeInsertText(session, action);
      if (snapshot) { setDocument(snapshot); }
    });
  }
  async function openFpgaProject(command?: FpgaCommand)
  {
    const owner = document.interactiveOwner;
    await rulesOperation(async () =>
    {
      setError("");
      setFpgaFiles(undefined);
      const info = await bridge.fpgaProject(command ? { type: "open", command } : { type: "open" });
      const changedOwner = placementOwner.current !== owner;
      if (changedOwner || (info.command ?? undefined) !== command)
      {
        await bridge.fpgaProject({ type: "cancel", session: info.session });
        throw new Error(changedOwner ? "The active schematic changed. Reopen the FPGA project dialog." :
          "The FPGA export command changed. Reopen the export dialog.");
      }
      setFpgaProject(info);
    });
  }
  async function analysisOptionsAction(action: AnalysisOptionsAction)
  {
    return rulesOperation(async () =>
    {
      const reply = await bridge.analysisOptionsDialog(action);
      if (reply.document) { setDocument(reply.document); }
      return reply;
    });
  }
  async function openAnalysisOptions(owner: "schematic" | "netlist")
  {
    if (analysisModeEntry.current.active)
    {
      throw new Error("Close Analysis Mode Selection before opening Analysis Options.");
    }
    await analysisOptionsEntry.current.open(owner,
      () => rulesOperation(async () => (await bridge.analysisOptionsDialog({ type: "open" })).info), setAnalysisOptions);
  }
  async function openAnalysisMode(owner: "schematic" | "netlist")
  {
    if (analysisOptionsEntry.current.active)
    {
      throw new Error("Close Analysis Options before opening Analysis Mode Selection.");
    }
    await analysisModeEntry.current.open(owner,
      () => rulesOperation(() => bridge.analysisModeDialog({ type: "open" })), setAnalysisMode);
  }
  function closeAnalysisMode(session: string)
  {
    const owner = analysisModeEntry.current.close(session);
    if (!owner)
    {
      return;
    }
    setAnalysisMode(null);
    if (owner === "schematic")
    {
      schematic.current?.focus();
    }
  }
  function closeAnalysisOptions(session: string)
  {
    const owner = analysisOptionsEntry.current.close(session);
    if (!owner) { return; }
    setAnalysisOptions(null);
    if (owner === "schematic") { schematic.current?.focus(); }
  }
  function toggleNetlistDock()
  {
    if (changingDock.current || netlistOpening.current || !document.interactiveOwner) { return; }
    changingDock.current = true;
    setError("");
    const session = netlistCurrent.current?.getSnapshot().info.session ?? null;
    void bridge.dockNetlistEditor(session, document.interactiveOwner, !netlistDocked)
      .then(setNetlistDocked).catch(reason => setError(String(reason)))
      .finally(() => { changingDock.current = false; });
  }
  async function openNetlistEditor()
  {
    if (netlistOpening.current) { return; }
    netlistOpening.current = true;
    try
    {
      await netlistEditor?.suspend();
      const info = await bridge.netlistEditorDialog({ type: "open" });
      if (!info) { throw new Error("The Netlist Editor did not open."); }
      const replacement = new NetlistEditorController(info, bridge.netlistEditorDialog);
      if (netlistEditor?.getSnapshot().exitRequested) { replacement.requestExit(); }
      setNetlistEditor(replacement);
    }
    catch (reason) { netlistEditor?.resume(); setError(String(reason)); }
    finally { netlistOpening.current = false; }
  }
  async function backAnnotate()
  {
    return rulesOperation(async () =>
    {
      setError("");
      const reply = await bridge.backAnnotate();
      if (reply.message !== null)
      {
        setDocument(reply.document);
        if (reply.changed) { setNetlist(""); }
        setOutput(reply.message); setOutputTab("Output"); setResults(true);
      }
    });
  }
  async function explorerAction(action: ExplorerAction): Promise<ExplorerReply>
  {
    return rulesOperation(async () =>
    {
      const reply = await bridge.componentExplorer(action);
      if (reply.document)
      {
        const snapshot = await fileAction(async () => reply.document!);
        setDocument(snapshot);
        setExplorerReveal(reply.reveal && snapshot.documentId ? { owner: snapshot.documentId, at: reply.reveal } : null);
      }
      if (reply.properties) { setPropertiesDialog(reply.properties); }
      return reply;
    });
  }
  async function openAnalysis(kind: "dc" | "transient" | "ac" | "acNodal" | "acTable" | "acTime" | "network" | "multisine" | "temperature")
  {
    if (running.current) { return; }
    interactiveController.setPaused(true);
    running.current = true; setBusy(true); setError("");
    try
    {
      const status = await refreshAnalysis();
      if (kind === "transient" && document.format === "tsc")
      {
        const setup = status.nativeTransient;
        if (setup?.type !== "ready")
        {
          setError(setup?.message ?? "The native transient setup is unavailable.");
          return;
        }
        setTransientSettings(structuredClone(setup.settings));
      }
      if (kind === "ac" && document.format === "tsc")
      {
        const setup = status.nativeAcTransfer;
        if (setup?.type !== "ready")
        {
          setError(setup?.message ?? "The native AC Transfer setup is unavailable.");
          return;
        }
        setAcSettings(structuredClone(setup.settings));
      }
      setDialog(kind);
    }
    catch (reason) { setError(String(reason)); }
    finally { running.current = false; setBusy(false); interactiveController.setPaused(false); }
  }
  async function lifecycleAction(action: () => Promise<Snapshot>): Promise<Snapshot>
  {
    try { return await action(); }
    catch (reason)
    {
      // Earlier successful writes remain saved if a later circuit fails.
      await bridge.readSnapshot().then(setDocument).catch(() => {});
      throw reason;
    }
  }
  const tableVisible = results && outputTab === "Table" && !!analysis.result?.nodalTable;
  const probePage = tool === "voltageProbe" && (!analysis.result?.nodalTable || tableVisible)
    && analysis.result?.id === document.nodalProbePage
    ? document.nodalProbePage : undefined;
  const currentTable = tableVisible && analysis.result?.id && analysis.result.id === document.nodalProbePage
    ? analysis.result.nodalTable : undefined;
  const tableTarget = probePage && tablePick?.resultId === probePage ? tablePick : undefined;
  const located = useMemo(() => tableLocation(currentTable, tableTarget, document.selected), [currentTable, tableTarget, document.selected]);
  function locateReading(row: import("./analysis").NodalRow)
  {
    if (!currentTable || !document.nodalProbePage) { return; }
    setTablePick({ resultId: document.nodalProbePage, row: currentTable.rows.indexOf(row) });
    setTool("voltageProbe");
  }
  useEffect(() =>
  {
    if (tool === "voltageProbe" && !probePage) { setTool("select"); }
  }, [tool, probePage]);
  useEffect(() =>
  {
    if (probePage && !dialog) { schematic.current?.focus(); }
  }, [probePage, dialog]);

  async function pickNodalVoltage(at: Point, wire?: number, part?: number, note?: number)
  {
    if (!probePage) { return; }
    if (analysis.result?.nodalTable)
    {
      setTablePick({ resultId: probePage, at, wire, part: part ?? note });
      return;
    }
    const pick = ++probePick.current;
    try
    {
      const reading = await bridge.probeNodalVoltage({ resultId: probePage, at, wire, part });
      if (pick === probePick.current) { setProbeReading(reading ?? "No electrical node at this point."); }
    }
    catch (reason)
    {
      if (pick === probePick.current) { setProbeReading(String(reason)); }
    }
  }

  async function solveAnalysis(request: AnalysisRequest)
  {
    if (request.type !== "acTransfer" && request.type !== "dcTransfer" && request.type !== "repeat")
    {
      return bridge.runAnalysis(request);
    }
    const runId = crypto.randomUUID();
    // Keep fast solves and validation errors in the original dialog.
    const timer = window.setTimeout(() => setAnalysisRunId(runId), 300);
    try { return await bridge.runAnalysis(request, runId); }
    finally { window.clearTimeout(timer); setAnalysisRunId(undefined); }
  }

  async function runAnalysis(request: AnalysisRequest, openProbe = false): Promise<string | null>
  {
    if (running.current) { return "An analysis is already running"; }
    interactiveController.setPaused(true);
    running.current = true; setBusy(true); setError("");
    try
    {
      const result = await solveAnalysis(request);
      const useProbe = !!result.nodalTable || openProbe || (request.type === "repeat" && tool === "voltageProbe");
      const nativeSetupRun = document.format === "tsc" && (request.type === "transient" || request.type === "acTransfer" || request.type === "repeat");
      if (useProbe || nativeSetupRun)
      {
        const snapshot = await bridge.readSnapshot().catch((reason) => { setError(String(reason)); return null; });
        if (snapshot)
        {
          setDocument(snapshot);
          if (useProbe && snapshot.nodalProbePage && snapshot.nodalProbePage === result.id)
          {
            probePick.current++;
            setProbeReading(null);
            setTablePick(undefined);
            setTool("voltageProbe");
          }
        }
      }
      // Replaying project functions can create several XY or AC pages along with
      // the source result. Use their native IDs rather than assuming one tab.
      const project = result.postProcessor;
      if (project?.definitions.some(item => !!project.acSignals || item.xExpression != null)) { await refreshAnalysis(); }
      else
      {
        setAnalysis((status) => ({
          ...status,
          repeatSymbolic: undefined, repeatTiming: false,
          ...(result.nodalTable || result.phasorDiagram || request.type === "acTimeFunction" || request.type === "frequency" ? { repeatSeries: null, repeatSpectrum: false, repeatNoise: false } : {}),
          canRepeat: true, result, pages: result.id ? [...(status.pages ?? (status.result?.id ? [{ id: status.result.id, name: status.result.title, title: status.result.title, summary: status.result.summary }] : [])), { id: result.id, name: result.title, title: result.title, summary: result.summary }] : status.pages,
        }));
      }
      setOutput(runText(result));
      setOutputTab(result.nodalTable ? "Table" : result.phasorDiagram ? "Curves" : result.plots?.length === 0 ? "Table" : result.table.rows.length > 1 || result.plots ? "Curves" : "Output");
      setResults(true);
      if (result.phasorDiagram) { setResultsWindow(true); }
      return null;
    }
    catch (reason)
    {
      const why = String(reason); if (!dialog && !steadyState) { setError(why); }
      if (document.format === "tsc" && request.type === "transient")
      {
        // A parsed TR_Mode edit survives a rejected display range.
        await bridge.readSnapshot().then(setDocument).catch((error) => setError(String(error)));
      }
      await refreshAnalysis().catch(() => {}); return why;
    }
    finally { running.current = false; setBusy(false); interactiveController.setPaused(false); }
  }
  async function acceptDc(settings: DcTransferSettings, tab: number)
  {
    const why = await runAnalysis({ type: "dcTransfer", settings });
    if (!why) { setDcSettings(structuredClone(settings)); setDcTab(tab); setDialog(null); }
    return why;
  }
  async function acceptTransient(settings: TransientSettings)
  {
    const why = await runAnalysis({ type: "transient", settings });
    if (!why) { setTransientSettings(structuredClone(settings)); setDialog(null); }
    return why;
  }
  async function acceptAc(settings: AcTransferSettings)
  {
    const why = await runAnalysis({ type: "acTransfer", settings });
    if (!why) { setAcSettings(structuredClone(settings)); setDialog(null); }
    return why;
  }
  async function acceptAcNodal(frequency: string)
  {
    const why = await runAnalysis({ type: dialog === "acTable" ? "acTable" : "acNodal", frequency }, true);
    if (!why) { setDialog(null); }
    return why;
  }
  async function acceptTemperature(settings: TemperatureSettings)
  {
    const why = await runAnalysis({ type: "temperature", settings });
    if (!why) { setTemperatureSettings(structuredClone(settings)); setDialog(null); }
    return why;
  }
  async function acceptBatch(session: string, settings: BatchSettings)
  {
    return rulesOperation(async () =>
    {
      const failures = await bridge.acceptBatchSimulation(session, settings);
      if (document.format === "tsc") { setDocument(await bridge.readSnapshot()); }
      if (failures.length) { return failures; }
      flushSync(() => setBatchSimulation(null));
      try
      {
        const { status, issues } = await bridge.runBatchSimulation(session);
        const result = status.result;
        acceptAnalysisStatus(status);
        if (issues.length)
        {
          setOutput(issues.map(({ analysis: kind, message }) => `${batchAnalyses[kind]} — ${message}`).join("\n"));
          setOutputTab("Output"); setResults(true);
        }
        else if (result && result.id !== analysis.result?.id)
        {
          setOutput(runText(result)); setOutputTab(result.plots?.length === 0 ? "Table" : "Curves"); setResults(true);
        }
      }
      catch (reason) { setError(String(reason)); }
      return [];
    });
  }
  async function showNoiseResults(session: string | null)
  {
    const status = await bridge.runNoiseAnalysis(session);
    const result = status.result;
    acceptAnalysisStatus(status);
    if (result && result.id !== analysis.result?.id)
    {
      setOutput(runText(result)); setOutputTab("Curves"); setResults(true); setResultsWindow(true);
    }
  }
  async function acceptNoise(session: string, settings: NoiseSettings)
  {
    return rulesOperation(async () =>
    {
      await bridge.acceptNoiseAnalysis(session, settings);
      flushSync(() => setNoiseAnalysis(null));
      try { await showNoiseResults(session); }
      catch (reason) { setError(String(reason)); }
    });
  }
  const help = () => { void bridge.openHelp().catch((reason) => setError(String(reason))); };
  useEffect(() =>
  {
    if (!(document.documents?.some((tab) => tab.modified) ?? document.modified)) { return; }
    const warn = (event: BeforeUnloadEvent) => { event.preventDefault(); event.returnValue = ""; };
    window.addEventListener("beforeunload", warn);
    return () => window.removeEventListener("beforeunload", warn);
  }, [document.modified, document.documents]);
  async function perform(action: () => Promise<Snapshot | string>, destination?: "Output" | "Netlist", onSuccess?: (snapshot: Snapshot) => void)
  {
    if (running.current) { return; }
    interactiveController.setPaused(true);
    running.current = true; setBusy(true); setError("");
    try
    {
      const result = await action();
      if (typeof result === "string")
      {
        if (destination === "Netlist") { setNetlist(result); }
        else { setOutput(result); }
        setOutputTab(destination ?? "Output"); setResults(true);
      }
      else
      {
        setDocument(result);
        if (result.documentId === document.documentId) { setNetlist(""); }
        if (result.access === "inspect") { setTool("select"); }
        onSuccess?.(result);
      }
    }
    catch (reason) { setError(String(reason)); }
    finally { running.current = false; setBusy(false); interactiveController.setPaused(false); }
  }
  const edit = (action: Edit) => action.type === "note" && action.kind === "Text"
    ? openText(action.at).catch((reason) => setError(String(reason)))
    : perform(async () =>
  {
    if ((action.type === "copy" || action.type === "cut") && document.clipboardSource && schematic.current)
    {
      let artwork;
      try { artwork = await schematic.current.copyArtwork(document.selected); }
      catch (reason)
      {
        const snapshot = await bridge.editDocument(action);
        return { ...snapshot, notices: [...snapshot.notices, `Could not copy the schematic image. ${String(reason)}`] };
      }
      return bridge.copySchematicArtwork(action.type === "cut", document.clipboardSource, artwork);
    }
    if (action.type === "placeMacro")
    {
      if (!pendingMacro || pendingMacro.owner !== placementOwner.current) { throw new Error("The macro placement expired."); }
      const result = await bridge.placeNewMacro(pendingMacro.token, action.at);
      wizardToken.current = null; setPendingMacro(undefined); setTool("select");
      return result;
    }
    const selectionPlacement = action.type === "placeSelection" && clipboardPlacement?.type === "pasteSelection" &&
      clipboardPlacement.owner === action.owner && clipboardPlacement.preview.id === action.id;
    const snapshot = await bridge.editDocument(selectionPlacement && renameDuplicateWireIds != null
      ? { ...action, renameDuplicateWireIds }
      : action.type === "placeLibraryPart" ? { ...action, functions:libraryFunctions, package:libraryPackage, model:libraryModel, footprint:libraryFootprint } : action);
    if (action.type === "paste" && snapshot.interactiveOwner)
    {
      const owner = snapshot.interactiveOwner;
      if (snapshot.pendingSelection)
      {
        setRenameDuplicateWireIds(null);
        setClipboardPlacement({ type: "pasteSelection", owner, preview: snapshot.pendingSelection });
        setTool("pasteSelection");
        schematic.current?.focus();
      }
      else if (snapshot.pendingPicture)
      {
        previewPicture(owner, snapshot.pendingPicture);
      }
      else if (clipboardPlacement) { setTool("select"); }
    }
    return snapshot;
  }, undefined, snapshot =>
  {
    // Reveal the inspector together with the new sheet. A selection that
    // persists through other edits, saves or reloads should never take focus.
    if (snapshot.interactiveOwner && (action.type === "select" || action.type === "place" ||
        action.type === "placeComponent" || action.type === "placeModel"))
    {
      const meter = selectedMeter(snapshot);
      if (snapshot.selected.length === 1 && probeDevice(snapshot.parts.find(p => p.id === snapshot.selected[0])))
      {
        changeLayout({ properties: true });
      }
      if (meter && (action.type !== "select" || action.id === meter.id))
      {
        changeLayout({ properties: true });
        setMeterRequest(meter);
      }
    }
    if (action.type === "placePicture" && clipboardPlacement?.type === "pastePicture" &&
        clipboardPlacement.owner === action.owner && clipboardPlacement.preview.id === action.id)
    {
      // Successful placement consumes the native preview. Only abandoned previews need disposal.
      placedPicture.current = clipboardPlacement;
    }
    if (action.type === "optimizationTarget" || action.type === "controlObject" || action.type === "placePicture" || action.type === "placeSelection" ||
        (clipboardPlacement && (action.type === "copy" || action.type === "cut"))) { setTool("select"); }
    if ((!autoRepeat || (action.type === "placeLibraryPart" && libraryPackage)) && ["place", "placeModel", "placeLibraryPart", "placeComponent"].includes(action.type))
    {
      setTool("select");
    }
  });
  const selectionPreview = tool === "pasteSelection" && clipboardPlacement?.type === "pasteSelection" &&
    clipboardPlacement.owner === document.interactiveOwner ? clipboardPlacement.preview : undefined;
  const duplicateWireIds = renameDuplicateWireIds == null ? selectionPreview?.duplicateWireIds ?? [] : [];
  function answerWireIdQuestion(rename: boolean)
  {
    setRenameDuplicateWireIds(rename);
    requestAnimationFrame(() => schematic.current?.focus());
  }
  useEffect(() =>
  {
    if (!clipboardPlacement || (tool === clipboardPlacement.type && clipboardPlacement.owner === document.interactiveOwner)) { return; }
    setClipboardPlacement(null);
    if (tool === clipboardPlacement.type) { setTool("select"); }
  }, [document.interactiveOwner, clipboardPlacement, tool]);
  useEffect(() =>
  {
    if (!clipboardPlacement) { return; }
    return () =>
    {
      if (placedPicture.current === clipboardPlacement) { placedPicture.current = null; return; }
      const discard = clipboardPlacement.type === "pastePicture" ? bridge.discardSchematicPicture : bridge.discardSchematicSelection;
      void discard(clipboardPlacement.owner, clipboardPlacement.preview.id).catch((reason) => setError(String(reason)));
    };
  }, [clipboardPlacement]);
  useEffect(() =>
  {
    let active = true;
    let unsubscribe: (() => void) | undefined;
    void bridge.watchSchematicClipboard(() =>
    {
      void bridge.readSnapshot().then((snapshot) =>
      {
        if (active) { setDocument((current) => current.interactiveOwner === snapshot.interactiveOwner && current.canPaste !== snapshot.canPaste
          ? { ...current, canPaste: snapshot.canPaste } : current); }
      }).catch((reason) => { if (active) { setError(String(reason)); } });
    }).then((stop) => { if (active) { unsubscribe = stop; } else { stop(); } })
      .catch((reason) => { if (active) { setError(String(reason)); } });
    return () => { active = false; unsubscribe?.(); };
  }, []);
  useEffect(() =>
  {
    let stopped = false;
    let unsubscribe: (() => void) | undefined;
    void bridge.watchWorkspaceChanges(() => setWorkspaceRefresh((version) => version + 1))
      .then((stop) => { if (stopped) { stop(); } else { unsubscribe = stop; } })
      .catch((reason) => setError(String(reason)));
    return () => { stopped = true; unsubscribe?.(); };
  }, []);
  useEffect(() =>
  {
    if (busy || workspaceRefresh === handledWorkspaceRefresh.current) { return; }
    handledWorkspaceRefresh.current = workspaceRefresh;
    void perform(() => fileAction(bridge.readSnapshot));
  }, [workspaceRefresh, busy]);
  const available = bridge.native && !busy;
  const lockDisabled = !available || schematicLocked == null;
  function toggleSchematicLock()
  {
    if (lockDisabled) { return; }
    void rulesOperation(async () => setSchematicLocked(await bridge.toggleSchematicLock()))
      .catch((reason) => setError(String(reason)));
  }
  const testcard = useTestcard(document.interactiveOwner, available && !measurementOwner,
    action => rulesOperation(() => bridge.measurementHardware(action)), setError);
  const editable = available && document.access === "edit" && !examTool;
  const renumberBlock = document.macroDepth ? "Return to the main sheet to renumber the circuit."
    : document.access !== "edit" ? "Open an editable circuit to renumber components."
      : !document.parts.length ? "There are no components to renumber."
        : document.parts.some(part => part.locked) ? "Unlock all components before renumbering the circuit." : undefined;
  const renumber = {
    disabled: !editable || !!renumberBlock,
    reason: renumberBlock ?? "Renumber updates the main sheet and every macro instance. One Undo restores all references.",
  };
  const tsmEditable = editable && document.format === "tsm";
  const nativePartIds = new Set(document.symbols.filter((symbol) => symbol.class != null).map((symbol) => symbol.id));
  const analyzable = tsmEditable && !document.parts.some((part) => !part.hidden &&
    (part.catalogue || part.registry || nativePartIds.has(part.id)));
  const nativeEditable = editable && document.format === "tsc";
  const draftNodal = tsmEditable && (document.canSolveDraftNodal ?? analyzable);
  const canRunDc = document.parts.length > 0 && (draftNodal || nativeEditable);
  const interactiveStatus = interactive.status?.owner === document.interactiveOwner ? interactive.status : null;
  const nativeMeterAc = nativeEditable && interactiveStatus?.mode === "ac" &&
    document.symbols.some((symbol) => (symbol.class === 0x209 || symbol.class === 0x263)
      && document.parts.some((part) => part.id === symbol.id && !part.hidden));
  const liveMeters = nativeMeterAc && interactiveStatus.running && !interactiveStatus.busy && !interactive.error &&
    !interactive.operation ? interactiveStatus.impedances : undefined;
  const interactiveActive = !!interactiveStatus && (interactiveStatus.running || interactiveStatus.busy || interactive.operation === "start");
  const repeatSourceAvailable = analysis.repeatTiming ? !!document.parts.length && !interactiveActive :
    analysis.repeatNoise ? tsmEditable || nativeEditable :
    !!analysis.repeatSeries?.source || analyzable || canRunDc;
  const interactiveName = {
    dc: "DC", ac: "AC", transient: "Transient", transientSingleShot: "Transient Single Shot", digital: "Digital",
  }[interactiveStatus?.mode ?? "dc"];
  const interactiveStarting = interactive.operation === "start" || (!!interactiveStatus?.busy && !interactiveStatus.running);
  const interactiveStopping = interactive.operation === "stop";
  const interactiveMessage = interactiveActive ? `Interactive ${interactiveName}: ${interactiveStopping ? "stopping" : interactiveStarting ? "starting" : "running"}` : null;
  const interactiveCanStart = canStartInteractive(interactive, document.interactiveOwner,
    available && document.parts.length > 0 && (interactiveStatus?.mode === "digital" ? tsmEditable : analyzable || nativeMeterAc));
  const interactiveCanStop = canStopInteractive(interactive, document.interactiveOwner, available);
  const interactiveDisabled = interactiveActive ? !interactiveCanStop : !interactiveCanStart;
  const groupState = useMemo(() => groupScope(document), [document]);
  const selectedGroup = groupState.selectedGroups[0];
  const selected = document.parts.find((part) => document.selected.includes(part.id));
  const selectedSymbol = document.symbols.find((symbol) => symbol.id === selected?.id);
  const selectedAnnotation = [...document.notes, ...document.shapes].find((item) => document.selected.includes(item.id));
  const selectedTitle = document.titleBlocks?.find((item) => document.selected.includes(item.id));
  const titleEditable = editable && document.selected.length === 1 && !!selectedTitle;
  const selectedPicture = document.pictures?.find((item) => document.selected.includes(item.id));
  const nativeGround = document.format === "tsc" && selectedSymbol?.class === 0x203;
  const selectedRail = selected && document.format === "tsm" && selectedSymbol?.class == null ? draftRail(selected) : undefined;
  const transformable = editable && !!selected && !nativeGround && !selectedGroup && !groupState.partial;
  const choose = (next: Tool) => { setTool(next); };
  function manageParts(initial?: SymbolSelection, library?: SavedLibrary, onChanged?: (change?: LibraryChange) => void)
  {
    if (tool.startsWith("library:")) { choose("select"); }
    setPartsDialog({ initial, library, onChanged });
  }
  function chooseLibraryPart(id: number, unit: number, style: number, name: string, functions: Assignments = [],
    instance?: number, model?: import("./parts/types").LocalModel, footprint?: FootprintChoice)
  {
    setLibraryFootprint(footprint);
    setLibraryPackage(instance ? { instance, owner: document.interactiveOwner ?? "" } : undefined);
    setLibraryFunctions(functions);
    setLibraryModel(model);
    setModelName(name);
    choose(`library:${id}:${unit}:${style}`);
    setPartsDialog(undefined);
  }
  const selectedParts = document.parts.filter((part) => document.selected.includes(part.id));
  const propertiesEditable = editable && document.selected.length === 1 && selectedParts.length === 1 &&
    !selectedParts[0].locked && groupState.direct(selectedParts[0].id);
  const editFlowchart = document.mcuFlowchart != null && propertiesEditable && document.interactiveOwner &&
    document.mcuFlowchart === selectedParts[0].id && !charts.busy ? charts.open : undefined;
  const editableMacro = tsmEditable && propertiesEditable && document.interactiveOwner && !wizardOwner &&
    selectedParts[0].kind === "Macro" && !selectedParts[0].hidden;
  const macroSymbol = editableMacro ? document.symbols.find(s => s.id === selectedParts[0].id) : undefined;
  const symbolEditor = macroSymbol?.available ? macroSymbol.symbolEditor : undefined;
  const componentOwner = document.interactiveOwner;
  const examBlock = document.macroDepth ? "Return to the main sheet to manage exam versions."
    : document.format !== "tsm" || document.access !== "edit" || !componentOwner ? "Exam Manager requires an editable TIARA draft (.tsm)." : undefined;
  async function runExam(action: ExamAction): Promise<void>
  {
    if (!componentOwner || examBlock) { throw new Error(examBlock ?? "No active document."); }
    await rulesOperation(async () =>
    {
      setError("");
      const snapshot = await bridge.examManager(componentOwner, exam?.token ?? null, action);
      if (action.type === "testVersion")
      {
        // The native tab is already active even if its analysis pane fails to refresh.
        try { await fileAction(async () => snapshot); }
        catch (reason) { setError(String(reason)); }
      }
      setDocument(snapshot);
      setTool("select");
      setExamTarget(null);
    });
  }
  function armExam(mode: "insert" | "revert" | null)
  {
    if (mode || examTool) { setError(""); }
    setExamTarget(null);
    setTool(mode === "insert" ? "insertFault" : mode === "revert" ? "revertFault" : "select");
    if (mode) { requestAnimationFrame(() => schematic.current?.focus()); }
  }
  function pickExamPart(id: number)
  {
    if (!exam || !examTool || busy) { return; }
    const revert = examTool === "revert";
    if (revert ? !exam.faults.some(fault => fault.id === id) : !exam.eligible.includes(id))
    {
      setError(revert ? "Click a component with a fault in this version." : "This component cannot take a fault. Choose another component.");
      return;
    }
    armExam(null);
    if (revert) { void runExam({ type: "revert", id }).catch(reason => setError(String(reason))); }
    else { setExamTarget(id); }
  }
  function toggleProperties()
  {
    if (!exam) { changeLayout({ properties: !properties }); return; }
    void runExam({ type: "toggle" }).then(() => changeLayout({ properties: true })).catch(reason => setError(String(reason)));
  }
  const pcbDesignBlock = document.macroDepth ? "Return to the main sheet to design a PCB."
    : interactiveActive ? "Stop interactive simulation before designing a PCB."
      : !componentOwner || !document.parts.some(part => !part.hidden) ? "Open a schematic with components to design a PCB." : undefined;
  const pcbExportBlock = document.macroDepth ? "Return to the main sheet to export a PCB."
    : !componentOwner || !document.parts.some(part => !part.hidden) ? "Open a schematic with components to export a PCB."
      : !pcbLibrary ? "Select a PCB library from the File menu." : undefined;
  const pcbDestination = pcbLibrary === "ALTIUM" ? "an Altium PCB project as a ZIP file"
    : pcbLibrary === "REDAC" ? "the REDAC component list (.CMP) and netlist (.NET)" : `the ${pcbLibrary} netlist (.NET)`;
  const selectedLabel = document.selected.length === 1 && document.format === "tsm" && componentOwner
    ? document.virtualLabels?.find(item => item.id === document.selected[0]) : undefined;
  function openNetLabel(target: LabelTarget)
  {
    if (!componentOwner || document.format !== "tsm" || document.access !== "edit") { return; }
    setTool("select");
    setNetLabel({ owner: componentOwner, target });
  }
  async function applyNetLabel(label: string)
  {
    if (!netLabel || netLabel.owner !== componentOwner || !tsmEditable) { return; }
    const action = labelEdit(netLabel.owner, netLabel.target, label);
    const next = await rulesOperation(() => bridge.editDocument(action));
    setNetlist("");
    setDocument(next);
    setNetLabel(undefined);
    if (label && !properties) { changeLayout({ properties: true }); }
  }
  const selectedWire = document.selected.length === 1 && document.format === "tsm" && componentOwner
    ? document.wires.find(wire => wire.id === document.selected[0] && wire.kind !== "Bus") : undefined;
  function pickConnectionPin(id: number, pin: number)
  {
    if (!componentOwner) { return; }
    if (!properties) { changeLayout({ properties: true }); }
    setPickedPin({ owner: componentOwner, id, pin });
  }
  const spiceLink = document.selected.length === 1 && document.spiceLink?.id === selected?.id ? document.spiceLink : undefined;
  const catalogueSymbol = selected?.catalogue?.symbol;
  const libraryDrawing = catalogueSymbol && typeof catalogueSymbol === "object" && "Library" in catalogueSymbol
    ? catalogueSymbol.Library.drawing : undefined;
  const picturePropertiesEditable = editable && document.selected.length === 1 && !!selectedPicture;
  const selectedMarker = selectedAnnotation && "text" in selectedAnnotation && selectedAnnotation.kind !== "Text"
    ? selectedAnnotation : undefined;
  const markerEditable = editable && !!componentOwner && document.selected.length === 1 &&
    !!selectedMarker && canSetMarkerLabel(selectedMarker);
  const selectedParameters = selectedAnnotation && "text" in selectedAnnotation && selectedAnnotation.kind === "Text" &&
    selectedAnnotation.purpose === "GlobalParameters" ? selectedAnnotation : undefined;
  const textPropertiesEditable = editable && !textInsertion && document.selected.length === 1 &&
    !!selectedAnnotation && "text" in selectedAnnotation &&
    (!!selectedParameters || selectedAnnotation.purpose === "PythonScript" || editableAnnotationText(selectedAnnotation, document.format === "tsc"));
  function openSerialMonitor()
  {
    const owner = document.interactiveOwner;
    if (!owner || serial) { return; }
    setError("");
    void rulesOperation(async () => {
      const info = await bridge.serialMonitor.open(owner);
      if (placementOwner.current === owner) { setSerial({ ...info, owner }); }
      else { await bridge.serialMonitor.close(info.session); }
    }).catch(reason => setError(String(reason)));
  }
  function openPythonShell(id?: number)
  {
    const owner = document.interactiveOwner;
    if (python)
    {
      if (id !== undefined && (python.noteId !== id || python.owner !== owner)) {
        setError("Close the current Python tab before opening another script.");
      }
      else { setActiveEditor("python"); }
      return;
    }
    if (!owner) { return; }
    setError("");
    void rulesOperation(async () =>
    {
      const info = await bridge.pythonShell.open(owner, id);
      if (placementOwner.current === owner) { setPython({ ...info, owner, noteId: id }); setActiveEditor("python"); }
      else { await bridge.pythonShell.close(info.session); }
    }).catch(reason => setError(String(reason)));
  }
  function openTextProperties(id: number)
  {
    const note = document.notes.find(item => item.id === id);
    if (note?.kind === "Text" && note.purpose === "GlobalParameters")
    {
      void openParameters(id).catch(reason => setError(String(reason)));
      return;
    }
    if (note?.purpose === "PythonScript")
    {
      openPythonShell(id);
      return;
    }
    if (selectedMarker?.id === id)
    {
      if (markerEditable && componentOwner) { setMarkerDialog({ owner: componentOwner, previous: selectedMarker }); }
      return;
    }
    void openText(id).catch((reason) => setError(String(reason)));
  }
  async function acceptMarkerLabel(label: string)
  {
    if (!markerDialog) { return; }
    const snapshot = await rulesOperation(() => bridge.editDocument({ type: "markerLabel", ...markerDialog, label }));
    setDocument(snapshot); setNetlist(""); setMarkerDialog(null);
  }
  async function followSchematicLink(id: number, destination: string)
  {
    const owner = document.interactiveOwner;
    if (!owner || running.current) { return; }
    setError("");
    try
    {
      const command = await rulesOperation(() => bridge.openSchematicLink(owner, id, destination));
      if (!command) { return; }
      if (placementOwner.current !== owner)
      {
        setError("The circuit or scope changed. Select the action link again.");
        return;
      }
      const menu = menus.find((entry) => entry.id === "mnAnalysis");
      const run = menu && enabledMenuCommand(menu.items, command);
      if (run) { run(); }
      else { setError("This analysis is unavailable for the current circuit."); }
    }
    catch (reason) { setError(String(reason)); }
  }
  async function openPictureProperties(id: number)
  {
    const owner = document.interactiveOwner;
    if (!owner || document.access !== "edit") { return; }
    setError("");
    try
    {
      const info = await bridge.readPictureProperties(owner, id);
      if (placementOwner.current !== owner) { throw new Error("The active sheet changed. Open Picture Properties again."); }
      setPictureProperties({ owner, id, info });
      setTool("select");
    }
    catch (reason) { setError(String(reason)); }
  }
  async function acceptPictureProperties(properties: PictureProperties): Promise<string | null>
  {
    if (running.current || !pictureProperties) { return "Picture Properties is unavailable."; }
    const { owner, id, info } = pictureProperties;
    interactiveController.setPaused(true);
    running.current = true; setBusy(true);
    try
    {
      setDocument(await bridge.applyPictureProperties(owner, id, info.properties, properties));
      setPictureProperties(null);
      return null;
    }
    catch (reason) { return String(reason); }
    finally { running.current = false; setBusy(false); interactiveController.setPaused(false); }
  }
  async function openProperties(id: number)
  {
    if (running.current) { return; }
    interactiveController.setPaused(true);
    running.current = true; setBusy(true); setError("");
    try { setPropertiesDialog(await bridge.readComponentProperties(id)); setTool("select"); }
    catch (reason) { setError(String(reason)); }
    finally { running.current = false; setBusy(false); interactiveController.setPaused(false); }
  }
  async function acceptProperties(label: string, value: string, signal?: GeneratorSignal, startup?: StorageStartup, pulse?: PulseDraft,
    switchHigh?: boolean, speakerIo?: ComponentProperties["speaker_io"], fault?: ComponentProperties["fault"],
    bomParameters?: ComponentProperties["bom_parameters"], moduleName?: string): Promise<string | null>
  {
    if (running.current || !propertiesDialog) { return "Properties is not ready to apply."; }
    interactiveController.setPaused(true);
    running.current = true; setBusy(true);
    try
    {
      setDocument(await bridge.applyComponentProperties(propertiesDialog.session, label, value, signal, startup, pulse,
        switchHigh, speakerIo, fault, bomParameters, moduleName));
      setNetlist(""); setPropertiesDialog(null); return null;
    }
    catch (reason) { return String(reason); }
    finally { running.current = false; setBusy(false); interactiveController.setPaused(false); }
  }
  function cancelProperties()
  {
    if (!propertiesDialog) { return; }
    void bridge.cancelComponentProperties(propertiesDialog.session).catch((reason) => setError(String(reason)));
    setPropertiesDialog(null);
  }
  function symbolicResponse(command: import("./symbolic-analysis/types").SymbolicResponse)
  {
    return { disabled: !analyzable || !document.parts.length, run: () => { void perform(async () =>
    {
      const report = await bridge[command]();
      setEquationResult({ expression: report.expression });
      setEquationVisible(true);
      setEquationActivation((value) => value + 1);
      setAnalysis((status) => ({ ...status, canRepeat: true, repeatTiming: false, repeatSymbolic: command, repeatSeries: null, repeatSpectrum: false, repeatNoise: false }));
      return report.text;
    }); } };
  }
  function transferAction(calculate: typeof bridge.symbolicTransfer)
  {
    return { disabled: !analyzable || !document.parts.length, run: () => { void perform(async () =>
    {
      const report = await calculate();
      setAnalysis((status) => status.repeatSymbolic ? { ...status, canRepeat: false, repeatSymbolic: undefined } : status);
      return report.text;
    }); } };
  }
  const semiSymbolicAcAction = transferAction(bridge.symbolicTransfer);
  const symbolicAcAction = transferAction(bridge.algebraicTransfer);
  const dcOptimizationAction = { disabled: !analyzable || !document.parts.length,
    run: () => { void perform(async () => (await bridge.dcOptimization()).text); } };
  async function openAcOptimization()
  {
    await rulesOperation(async () =>
    {
      const info = await bridge.openAcOptimization();
      if (schematic.current?.documentId !== info.documentId)
      {
        await bridge.cancelAcOptimization(info.session);
        throw new Error("The active circuit changed. Reopen AC Optimization.");
      }
      setAcOptimization(info);
    });
  }
  async function acceptAcOptimization(draft: AcOptimizationDraft): Promise<string | null>
  {
    if (!acOptimization) { return "Reopen AC Optimization."; }
    try
    {
      await rulesOperation(async () =>
      {
        const report = await bridge.acOptimization(acOptimization.session, draft);
        if (schematic.current?.documentId !== acOptimization.documentId)
        {
          throw new Error("The active circuit changed. Reopen AC Optimization.");
        }
        setOutput(report.text); setOutputTab("Output"); setResults(true);
        setAcOptimization(null); schematic.current?.focus();
      });
      return null;
    }
    catch (reason) { return String(reason); }
  }
  function cancelAcOptimization()
  {
    if (!acOptimization) { return; }
    void rulesOperation(() => bridge.cancelAcOptimization(acOptimization.session))
      .catch((reason) => setError(String(reason)))
      .finally(() => { setAcOptimization(null); schematic.current?.focus(); });
  }
  async function openTemperatureOptimization()
  {
    await rulesOperation(async () =>
    {
      const info = await bridge.openTemperatureOptimization();
      if (schematic.current?.documentId !== info.documentId)
      {
        await bridge.cancelTemperatureOptimization(info.session);
        throw new Error("The circuit changed. Reopen Temperature Optimization.");
      }
      setTemperatureOptimization(info);
    });
  }
  const acOptimizationAction = { disabled: !analyzable || !document.parts.length || acOptimization !== null,
    run: () => { void openAcOptimization().catch((reason) => setError(String(reason))); } };
  const analysisResultsAction = { disabled: !available, run: () => setResultsWindow(true) };
  async function fitPaper(whole: boolean)
  {
    const owner = document.documentId ?? "preview";
    await rulesOperation(async () =>
    {
      const page = await bridge.readPageSetup();
      setPageInfo(page);
      if (schematic.current?.documentId === owner)
      {
        if (whole) { schematic.current.wholePage(page); }
        else { schematic.current.pageWidth(page); }
      }
    });
  }
  async function openPrintPreview(automatic = false)
  {
    await rulesOperation(async () =>
    {
      const info = await bridge.openPrintPreview();
      if (schematic.current?.documentId !== info.document.documentId)
      {
        await bridge.closePrintPreview(info.session);
        throw new Error("The active circuit changed. Open Print Preview again.");
      }
      setAutomaticPrint(automatic); setPrintPreview(info);
    });
  }
  const helpAction = { disabled: !available, run: help };
  function websiteAction(website: bridge.Website)
  {
    return { disabled: !available, run: () => { void bridge.openWebsite(website).catch((reason) => setError(String(reason))); } };
  }
  function languageAction(command: bridge.LanguageCommand, value: string)
  {
    return { checked: language === value, disabled: !available || language == null, run: () =>
    {
      void rulesOperation(async () => setLanguage(await bridge.selectLanguage(command))).catch((reason) => setError(String(reason)));
    } };
  }
  function pcbLibraryAction(command: bridge.PcbLibraryCommand, value: string)
  {
    return { checked: pcbLibrary === value, disabled: !available || pcbLibrary == null, run: () =>
    {
      void rulesOperation(async () =>
      {
        setPcbLibrary(await bridge.selectPcbLibrary(command));
        setDocument(await bridge.readSnapshot());
      }).catch((reason) => setError(String(reason)));
    } };
  }
  const steps = useDigitalSteps(document, available && !dialog && !interactiveActive,
    (owner, changes, startPs, ideal) => rulesOperation(() => bridge.digitalSteps(owner, changes, startPs, ideal)), setError);
  function applyComponentLibrary(result: LibraryReload)
  {
    setDocument(result.document); setTool("select"); setModelName(""); setFinderInfo(null);
    setReloadedLibrary(result.library); setLibraryMessage(result.message);
  }
  async function refreshComponentLibrary(mode?: bridge.LibraryIndexMode)
  {
    applyComponentLibrary(await bridge.reloadLibrary(mode));
  }
  const reloadLibraryAction = (mode: bridge.LibraryIndexMode) => ({ disabled: !available, run: () =>
    {
      setError(""); setLibraryMessage(""); setIndexMode(mode);
      void rulesOperation(() => refreshComponentLibrary(mode))
        .catch((reason) => setError(String(reason))).finally(() => setIndexMode(undefined));
    } });
  const progress = indexMode === "recompile" ? "Recompiling SPICE libraries…"
    : indexMode === "rebuild" ? "Rebuilding SPICE libraries…" : "Working…";
  const fpgaExport = (command?: FpgaCommand) => ({
    disabled: !available || !!fpgaProject,
    run: () => { void openFpgaProject(command).catch(reason => setError(String(reason))); },
  });
  const actions: MenuActions = {
    mnXYRecVirtual: { disabled: !available || !document.interactiveOwner || !document.parts.length, run: () =>
    {
      if (document.interactiveOwner) { setTool("select"); setXyRequest({ owner: document.interactiveOwner }); }
    } },
    mnSAVirtual: { disabled: !available || !document.interactiveOwner || !document.parts.length, run: () =>
    {
      if (document.interactiveOwner) { setTool("select"); setSignalRequest({ owner: document.interactiveOwner }); }
    } },
    Virtual1: { disabled: !available || !document.interactiveOwner || !document.parts.length, run: () =>
    {
      if (document.interactiveOwner) { setTool("select"); setNetworkRequest({ owner: document.interactiveOwner }); }
    } },
    mnSPAVirtual: { disabled: !available || !document.interactiveOwner || !document.parts.length, run: () =>
    {
      if (document.interactiveOwner) { setTool("select"); setSpectrumRequest({ owner: document.interactiveOwner }); }
    } },
    mnDSGVirtual: { disabled: !available || !document.interactiveOwner || !document.parts.length, run: () =>
    {
      if (document.interactiveOwner) { setTool("select"); setPatternRequest({ owner: document.interactiveOwner }); }
    } },
    mnLAVirtual: { disabled: !available || !document.interactiveOwner || !document.parts.length, run: () =>
    {
      if (document.interactiveOwner) { setTool("select"); setAnalyzerRequest({ owner: document.interactiveOwner }); }
    } },
    mnDMMVirtual: { disabled: !available || !document.interactiveOwner || !document.parts.length, run: () =>
    {
      if (document.interactiveOwner) { setTool("select"); setMultimeterRequest({ owner: document.interactiveOwner }); }
    } },
    ...realTimeMenuActions,
    mnExportToISE: fpgaExport("mnExportToISE"),
    mnExportToVivado: fpgaExport("mnExportToVivado"),
    mnExportToQuartus: fpgaExport("mnExportToQuartus"),
    mnOpenTestcard: testcard.open,
    mnCloseTestcard: testcard.close,
    MeasOptions: { disabled: !available || !document.interactiveOwner || !!measurementOwner,
      run: () => setMeasurementOwner(document.interactiveOwner) },
    mnFGVirtual: { disabled: !available || !document.interactiveOwner || !document.parts.length, run: () =>
    {
      if (document.interactiveOwner) { setTool("select"); setGeneratorRequest({ owner: document.interactiveOwner }); }
    } },
    mnSCPVirtual: { disabled: !available || !document.interactiveOwner || !document.parts.length, run: () =>
    {
      if (document.interactiveOwner) { setTool("select"); setScopeRequest({ owner: document.interactiveOwner }); }
    } },
    mnComponent: { disabled: !editable || !document.parts.length || !document.interactiveOwner, run: () =>
    {
      void rulesOperation(async () =>
      {
        const choice = currentLastComponent(await bridge.lastComponent(document.interactiveOwner!), placementOwner.current);
        setModelName(choice.name);
        setTool(choice.tool);
      }).catch((reason) => setError(String(reason)));
    } },
    mnIntOptions: { disabled: !available || interactiveOptions !== null, run: () =>
    {
      void rulesOperation(async () => setInteractiveOptions((await bridge.interactiveOptionsDialog({ type: "open" })).info)).catch((reason) => setError(String(reason)));
    } },
    mnIntDigital: { ...interactiveModeState(interactive, document.interactiveOwner, available, "digital"), run: () =>
    {
      setError("");
      void interactiveController.selectMode("digital");
    } },
    mnIntTransientSingleShot: { ...interactiveModeState(interactive, document.interactiveOwner, available, "transientSingleShot"), run: () =>
    {
      setError("");
      void interactiveController.selectMode("transientSingleShot");
    } },
    mnIntTransient: { ...interactiveModeState(interactive, document.interactiveOwner, available, "transient"), run: () =>
    {
      setError("");
      void interactiveController.selectMode("transient");
    } },
    mnIntDC: { ...interactiveModeState(interactive, document.interactiveOwner, available, "dc"), run: () =>
    {
      setError("");
      void interactiveController.selectMode("dc");
    } },
    mnIntAC: { ...interactiveModeState(interactive, document.interactiveOwner, available, "ac"), run: () =>
    {
      setError("");
      void interactiveController.selectMode("ac");
    } },
    mnStopInteractive: { disabled: !interactiveCanStop, run: () =>
    {
      setError("");
      void interactiveController.stop();
    } },
    mnStartInteractive: { disabled: !interactiveCanStart, run: startInteractive },
    mnSetGlobalParameters: { disabled: !available || globalParameters !== null, run: () =>
    {
      void openParameters().catch((reason) => setError(String(reason)));
    } },
    mnSpiceCommands: { disabled: !(tsmEditable || nativeEditable) || !document.interactiveOwner || spiceCommands !== null, run: () =>
    {
      const owner = document.interactiveOwner;
      if (owner)
      {
        void rulesOperation(async () => setSpiceCommands(await bridge.openSpiceCommands(owner, cursor)))
          .catch((reason) => setError(String(reason)));
      }
    } },
    Mode: { disabled: !available || analysisMode !== null || analysisModeEntry.current.active || analysisOptionsEntry.current.active, run: () =>
    {
      void openAnalysisMode("schematic").catch((reason) => setError(String(reason)));
    } },
    AnalOptions: { disabled: !available || analysisOptions !== null || analysisOptionsEntry.current.active || analysisModeEntry.current.active, run: () =>
    {
      void openAnalysisOptions("schematic").catch((reason) => setError(String(reason)));
    } },
    mnBatchSimulation: { disabled: !(tsmEditable || nativeEditable) || batchSimulation !== null, run: () =>
    {
      void rulesOperation(async () => { setError(""); setBatchSimulation(await bridge.openBatchSimulation()); })
        .catch((reason) => setError(String(reason)));
    } },
    Noise: { disabled: !(tsmEditable || nativeEditable) || noiseAnalysis !== null, run: () =>
    {
      void rulesOperation(async () => { setError(""); setNoiseAnalysis(await bridge.openNoiseAnalysis()); })
        .catch((reason) => setError(String(reason)));
    } },
    SteadyStateSolver: { disabled: !available || !(document.parts.length + document.wires.length + document.shapes.length + document.notes.length) || steadyState !== null, run: () =>
    {
      void rulesOperation(async () => setSteadyState((await bridge.steadyStateDialog({ type: "open" })).info)).catch((reason) => setError(String(reason)));
    } },
    mnFastAnalyticSimulation: { checked: fastAnalyticEnabled === true, disabled: !available || fastAnalyticEnabled == null, run: () =>
    {
      void rulesOperation(async () => setFastAnalyticEnabled(await bridge.analysisSwitch("fastAnalytic", true))).catch((reason) => setError(String(reason)));
    } },
    EnableHDLDebugger: { checked: hdlDebuggerEnabled === true, disabled: !available || hdlDebuggerEnabled == null, run: () =>
    {
      void rulesOperation(async () => setHdlDebuggerEnabled(await bridge.analysisSwitch("hdlDebugger", true))).catch((reason) => setError(String(reason)));
    } },
    EnableMCUCodedebugger: { checked: mcuDebuggerEnabled === true, disabled: !available || mcuDebuggerEnabled == null, run: () =>
    {
      void rulesOperation(async () => setMcuDebuggerEnabled(await bridge.analysisSwitch("mcuDebugger", true))).catch((reason) => setError(String(reason)));
    } },
    PowerDissipationCalculation: { checked: powerDissipationEnabled === true, disabled: !available || powerDissipationEnabled == null, run: () =>
    {
      void rulesOperation(async () => setPowerDissipationEnabled(await bridge.analysisSwitch("powerDissipation", true))).catch((reason) => setError(String(reason)));
    } },
    StressReportEnabled: { checked: stressEnabled === true, disabled: !available || stressEnabled == null, run: () =>
    {
      void rulesOperation(async () => setStressEnabled(await bridge.analysisSwitch("stress", true))).catch((reason) => setError(String(reason)));
    } },
    ErrorInsertion1: { checked: faultsEnabled === true, disabled: !available || faultsEnabled == null, run: () =>
    {
      void rulesOperation(async () => setFaultsEnabled(await bridge.analysisSwitch("faults", true))).catch((reason) => setError(String(reason)));
    } },
    mnComponentRackEditor: { disabled: !available || componentBar !== null, run: () =>
    {
      void rulesOperation(async () =>
      {
        const reply = await bridge.componentBar({ kind: "open" });
        if (reply.type === "dialog") { setComponentBar(reply.view); }
      }).catch((reason) => setError(String(reason)));
    } },
    mnComponentExplorer: { disabled: !available, run: () =>
    {
      if (componentExplorer) { setExplorerActivation((current) => current + 1); return; }
      void explorerAction({ type: "open" }).then((reply) =>
      {
        setComponentExplorer(reply.info); setExplorerActivation((current) => current + 1);
      }).catch((reason) => setError(String(reason)));
    } },
    TINAPCB1: pcbLibraryAction("TINAPCB1", "TINA"),
    AltiumPCBProject1: pcbLibraryAction("AltiumPCBProject1", "ALTIUM"),
    ORCADPCB1: pcbLibraryAction("ORCADPCB1", "ORCAD"),
    PCADPCB1: pcbLibraryAction("PCADPCB1", "PCAD"),
    PROTELPCB1: pcbLibraryAction("PROTELPCB1", "PROTEL"),
    REDACPCB1: pcbLibraryAction("REDACPCB1", "REDAC"),
    TANGOPCB1: pcbLibraryAction("TANGOPCB1", "TANGO"),
    EDSPCB1: pcbLibraryAction("EDSPCB1", "EDS"),
    SetParameters: { disabled: !available || analysisParameters != null, run: () =>
    {
      void rulesOperation(async () => setAnalysisParameters(await bridge.openAnalysisParameters())).catch((reason) => setError(String(reason)));
    } },
    mnEditorOptions: { disabled: !available || editorOptions != null, run: () =>
    {
      void rulesOperation(async () => setEditorOptions(await bridge.readSchematicEditorOptions())).catch((reason) => setError(String(reason)));
    } },
    mnReReadSymbolDatabase: { disabled: !available, run: () =>
    {
      void rulesOperation(async () =>
      {
        setDocument(await bridge.rereadSymbolDatabase());
        setSymbolRevision((revision) => revision + 1);
      }).catch((reason) => setError(String(reason)));
    } },
    mnReCompileLibrary: reloadLibraryAction("recompile"),
    mnReBuildLibrary: reloadLibraryAction("rebuild"),
    ExportNetlist: { disabled: !available || !document.parts.length, run: () =>
    {
      void rulesOperation(async () => setSpiceExport(await bridge.openSpiceExport())).catch((reason) => setError(String(reason)));
    } },
    About: { disabled: !available, run: () => setAboutVisible(true) },
    mnAnalysisResults: analysisResultsAction,
    DCOptimization: dcOptimizationAction,
    DCOptimizationTransfer: dcOptimizationAction,
    ACOptimizationSingle: acOptimizationAction,
    ACOptimizationTransfer: acOptimizationAction,
    TemperatureOptimization: { disabled: !analyzable || !document.parts.length || !!temperatureOptimization,
      run: () => { void openTemperatureOptimization().catch((reason) => setError(String(reason))); } },
    mnSymbolicResults: { checked: equationVisible, run: () => { setEquationVisible(true); setEquationActivation((current) => current + 1); } },
    mnFlowchartEditor: { disabled: !available || charts.busy || (document.mcuFlowchart != null && !editFlowchart),
      run: () => void charts.open() },
    mnInterpreter: { checked: interpreterVisible, disabled: !bridge.native, run: () => showInterpreter() },
    mnSPiceEditor: { checked: !!netlistEditor, disabled: !available, run: () => { void openNetlistEditor(); } },
    FixSchematicEditor: { checked: schematicLocked ?? true, disabled: lockDisabled, run: toggleSchematicLock },
    mnFaultManager: { checked: !!exam, disabled: !available || !!examBlock, reason: examBlock,
      run: () => { void runExam({ type: "toggle" }).catch(reason => setError(String(reason))); } },
    mnDockNetlistEditor: { checked: netlistDocked, disabled: !available || !document.interactiveOwner, run: toggleNetlistDock },
    SymbolicACtrf1: symbolicAcAction,
    SymbolicDCResult1: symbolicResponse("symbolicDc"),
    SemisymbolicDCResult1: symbolicResponse("semiSymbolicDc"),
    SymbolicTransient1: symbolicResponse("symbolicTransient"),
    SACResMnu: symbolicAcAction,
    PolesAndZerosMnu: transferAction(bridge.polesAndZeros),
    SemisymbolicACtrf1: semiSymbolicAcAction,
    SSACResMnu: semiSymbolicAcAction,
    OptimizationTarget2: { disabled: !editable, checked: tool === "optimizationTarget", run: () => choose("optimizationTarget") },
    OptimizationTarget1: { disabled: !editable, checked: tool === "controlObject", run: () => choose("controlObject") },
    ImportIbis: { disabled: !tsmEditable || !document.interactiveOwner || !!wizardOwner, run: () => void openIbis() },
    ImportXML: {
      disabled: !available || !document.interactiveOwner,
      run: () =>
      {
        if (document.interactiveOwner) { void importSchematic(document.interactiveOwner, "xml").catch((reason) => setError(String(reason))); }
      }
    },
    ExportXML: {
      disabled: !available || !document.pictureSource,
      run: () =>
      {
        if (document.pictureSource) { void exportSchematicXml(document.pictureSource).catch((reason) => setError(String(reason))); }
      }
    },
    ExportAltiumSchematic: {
      disabled: !available || !document.pictureSource || !(document.parts.length || document.wires.length),
      run: () =>
      {
        if (document.pictureSource) { void exportAltiumSchematic(document.pictureSource).catch((reason) => setError(String(reason))); }
      }
    },
    ExportWMF: { disabled: !available || !document.pictureSource,
      run: () => { void exportPicture().catch((reason) => setError(String(reason))); } },
    PCBAuto1: {
      disabled: !available || !!pcbExportBlock,
      reason: pcbExportBlock ?? `Save ${pcbDestination}. Change the format under File → PCB library.`,
      run: () =>
      {
        if (componentOwner) { void exportPcb(componentOwner).catch((reason) => setError(String(reason))); }
      }
    },
    mnExportMacro: { disabled: !editable || (!document.macroDepth && !editableMacro),
      run: () => { void exportMacro().catch((reason) => setError(String(reason))); } },
    mnImportBan: { disabled: !available, run: () => { void backAnnotate().catch((reason) => setError(String(reason))); } },
    mnAutoRepeat: { checked: autoRepeat, disabled: !available, run: () => setAutoRepeat((repeat) => !repeat) },
    mnAutoReWire: { checked: autoWire ?? true, disabled: !available || autoWire == null, run: () =>
    {
      void rulesOperation(async () => setAutoWire(await bridge.toggleAutoWire())).catch((reason) => setError(String(reason)));
    } },
    mnOpenMacro: { disabled: !editable || !selectedParts.length,
      run: () => {
        if (macroSymbol?.hdlSource) { void openMacroProperties(); }
        else { void enterMacroScope().catch((reason) => setError(String(reason))); }
      } },
    mnCloseMacro: { hidden: !document.macroDepth, disabled: !editable || !document.macroDepth,
      run: () => { void leaveMacroScope().catch((reason) => setError(String(reason))); } },
    mnERC: { disabled: !available, run: () => { void recheckRules().catch((reason) => setError(String(reason))); } },
    mnExit: { disabled: !available, run: () => { void bridge.closeApplication().catch((reason) => setError(String(reason))); } },
    mnEditSymbol: { disabled: !symbolEditor, run: () => void openBlockWizard(selectedParts[0]?.id) },
    mnEditMacroProperties: { disabled: !editableMacro, run: () => void openMacroProperties() },
    mnEditAttributes: { disabled: !propertiesEditable && !titleEditable && !picturePropertiesEditable && !textPropertiesEditable && !markerEditable, run: () =>
    {
      if (titleEditable && selectedTitle) { void openTitleBlock(selectedTitle.id); }
      else if (picturePropertiesEditable && selectedPicture) { void openPictureProperties(selectedPicture.id); }
      else if ((textPropertiesEditable || markerEditable) && selectedAnnotation) { openTextProperties(selectedAnnotation.id); }
      else if (selected) { void openProperties(selected.id); }
    } },
    mnNew: { disabled: !available, run: () => { setTool("select"); void perform(() => fileAction(() => bridge.newDocument())); } },
    Open: { disabled: !available, run: () => { setTool("select"); void perform(() => fileAction(bridge.openDocument)); } },
    OpenExamples: { disabled: !available, run: () => { setTool("select"); void perform(() => fileAction(bridge.openExamples)); } },
    ConvertersMnu: { disabled: !available || converters !== null, run: () =>
    {
      void rulesOperation(async () => setConverters((await bridge.converterDialog({ type: "open" })).info)).catch((reason) => setError(String(reason)));
    } },
    Import: { disabled: !available || tinaImport !== null },
    ImportUserLibs: { disabled: !available || tinaImport !== null, run: () =>
    {
      void rulesOperation(async () =>
      {
        const reply = await bridge.tinaLibraryImport({ type: "open" });
        if (reply.type === "dialog") { setTinaImport(reply.info); }
      }).catch((reason) => setError(String(reason)));
    } },
    mnLTSpiceImport: { disabled: !available || ltspiceImport !== null
      || !(document.parts.length + document.wires.length + document.shapes.length + document.notes.length), run: () =>
    {
      void rulesOperation(async () => setLtspiceImport((await bridge.ltspiceImport({ type: "open" })).info)).catch((reason) => setError(String(reason)));
    } },
    Save: { disabled: !available, run: () => { void perform(bridge.saveDocument); } },
    SaveAs: { disabled: !available, run: () => { void perform(() => bridge.saveDocument(true)); } },
    mnSaveAll: { disabled: !available, run: () => { void perform(() => lifecycleAction(bridge.saveAllDocuments)); } },
    mnClose: { disabled: !available, run: () => { void perform(() => fileAction(() => lifecycleAction(bridge.closeDocument))); } },
    mnCloseAll: { disabled: !available, run: () => { void perform(() => fileAction(() => lifecycleAction(bridge.closeAllDocuments))); } },
    ListofMaterials1: { disabled: !available, run: () => { void openMaterials().catch((reason) => setError(String(reason))); } },
    PrintSetup: { disabled: !available || !document.parts.length, run: () =>
    {
      void rulesOperation(async () => { setPageInfo(await bridge.readPageSetup()); setPageSetupVisible(true); }).catch((reason) => setError(String(reason)));
    } },
    mnPrintPreview: { disabled: !available || !document.parts.length, run: () => { void openPrintPreview().catch((reason) => setError(String(reason))); } },
    Print: { disabled: !available || !document.parts.length, run: () => { void openPrintPreview(true).catch((reason) => setError(String(reason))); } },
    FindComponent: { disabled: !available, run: () => { void openFinder().catch((reason) => setError(String(reason))); } },
    mnUndo: { disabled: !editable || !document.canUndo, run: () => edit({ type: "undo" }) },
    mnRedo: { disabled: !editable || !document.canRedo, run: () => edit({ type: "redo" }) },
    Cut: { disabled: !editable || !document.selected.length, run: () => edit({ type: "cut" }) },
    Copy: { disabled: !editable || !document.selected.length, run: () => edit({ type: "copy" }) },
    Paste: { disabled: !editable || !document.canPaste, run: () => edit({ type: "paste" }) },
    mnSelectAll: { disabled: !editable || !(document.parts.length + document.wires.length + document.shapes.length + document.notes.length), run: () => edit({ type: "selectAll" }) },
    mnRotateLeft: { disabled: !transformable, run: () => edit({ type: "rotateLeft" }) },
    mnRotateRight: { disabled: !transformable, run: () => edit({ type: "rotate" }) },
    mnMirror: { disabled: !transformable, run: () => edit({ type: "mirror" }) },
    mnDelete: { disabled: !editable || !document.selected.length, run: () => edit({ type: "delete" }) },
    mnHideReconnect: document.format === "tsc"
      ? { disabled: !editable, checked: tool === "hideReconnect", run: () => choose("hideReconnect") }
      : { disabled: !tsmEditable || !selectedParts.length, run: () => edit({ type: "hide" }) },
    mnLock: { disabled: !tsmEditable || !selectedParts.some((part) => !part.locked), reason: document.format === "tsc" ? "Native locking is not supported yet." : undefined, run: () => edit({ type: "lock", locked: true }) },
    mnUnlock: { disabled: !editable || !selectedParts.some((part) => part.locked), run: () => edit({ type: "lock", locked: false }) },
    mnClearLock: { disabled: !editable || !document.parts.some((part) => part.locked), run: () => edit({ type: "clearLocks" }) },
    mnReconciliate: { disabled: !editable || !componentOwner || !!reconciliation,
      run: () => void openReconciliation() },
    mnPCBOnlyCompWizard: { disabled: !available || pcbComponentWizard, run: () =>
    {
      setError("");
      setPcbComponentWizard(true);
    } },
    mnPCBWizard: { disabled: !available || (!pcb && !!pcbDesignBlock), reason: pcb ? undefined : pcbDesignBlock, run: () =>
    {
      if (pcb) { void activateEditor("pcb"); return; }
      if (!componentOwner || pcbDesignBlock) { return; }
      setError("");
      void rulesOperation(async () =>
      {
        const view = await bridge.pcbDesign({ kind: "open", owner: componentOwner });
        if (view) { openBoard(view, document.documentId); }
      }).catch(reason => setError(String(reason)));
    } },
    mnCompReport: { disabled: !editable || !componentOwner || !document.footprints?.length,
      run: () => setFootprintOwner(componentOwner) },
    mnRenumberComps: { ...renumber, run: () => edit({ type: "renumber" }) },
    ...Object.fromEntries((["mnBringToFront", "mnSendToBack", "mnBringForward", "mnSendBackward"] as const).map((command) => [command,
      { disabled: !editable || !selectedParts.length, run: () => edit({ type: "arrange", command }) }])),
    ...Object.fromEntries(drawingTools.map((item) =>
    {
      const noOutputSlot = item.id === "mnOutput" && !document.canInsertOutputMarker;
      const unsupported = !item.native && document.format === "tsc";
      return [item.id, { disabled: !editable || unsupported || noOutputSlot,
        reason: noOutputSlot ? "All 100 output marker slots are in use." : unsupported ? "Native annotation editing is not supported yet." : undefined,
        run: () => choose(item.tool) }];
    })),
    LogicConverter1: { disabled: !available, run: () => { setError(""); setDialog("logicDesign"); } },
    mnDesignTool: { disabled: !editable || !!designSession, run: () =>
    {
      setError("");
      void rulesOperation(bridge.openDesignTool).then(setDesignSession).catch(reason => setError(String(reason)));
    } },
    FilterDesign1: { disabled: !available, run: () => { setError(""); setDialog("filterDesign"); } },
    mnPythonShell: { disabled: !available || !document.interactiveOwner, run: () => openPythonShell() },
    mnUARTTerminalWindow: { disabled: !available || !document.interactiveOwner, run: openSerialMonitor },
    mnBlock: { disabled: !tsmEditable || !document.interactiveOwner || !!wizardOwner, run: () => void openBlockWizard() },
    mnMacro: { disabled: !tsmEditable || !document.interactiveOwner || !!wizardOwner, run: () => void insertMacro() },
    mnMacroManager: { disabled: !tsmEditable || !document.interactiveOwner || !!wizardOwner, run: () =>
    {
      if (pendingMacro) { discardWizard(); }
      setError(""); setTool("select"); setWizardOwner(document.interactiveOwner);
    } },
    mnTitleBlock: { disabled: !editable || !document.interactiveOwner || !!titleDraft, run: () => { void openTitleBlock(null); } },
    mnGraphics: { disabled: !editable || !document.interactiveOwner,
      run: () => { void insertGraphics().catch((reason) => setError(String(reason))); } },
    mnText: { disabled: !editable || textInsertion !== null,
      run: () => { void openText(cursor).catch((reason) => setError(String(reason))); } },
    mnComponentBar: { checked: library, run: () => changeLayout({ library: !library }) },
    mnToolBar: { checked: showToolbar, run: () => changeLayout({ showToolbar: !showToolbar }) },
    mnGrid: { checked: display.grid, run: () => setDisplay({ ...display, grid: !display.grid }) },
    mnShowDigitalNodeStates: { checked: digitalStates, run: () => setDigitalStates((shown) => !shown) },
    mnShowWireIDs: { checked: wireIds === true, disabled: !available || wireIds == null, run: () =>
    {
      void rulesOperation(async () => setWireIds(await bridge.toggleWireIds())).catch((reason) => setError(String(reason)));
    } },
    mnNormalView: { checked: pageLayout === false, disabled: !available || pageLayout == null, run: () =>
    {
      void rulesOperation(async () => setPageLayout(await bridge.selectNormalView())).catch((reason) => setError(String(reason)));
    } },
    // The schematic renderer is always 2D, including when a legacy file requests 3D.
    mn2DView: { checked: true, disabled: !available, run: () =>
    {
      setError("");
      void rulesOperation(bridge.select2DView).catch((reason) => setError(String(reason)));
    } },
    mnNative: languageAction("mnNative", "English"),
    "mnLanguage.zh-Hans": languageAction("mnLanguage.zh-Hans", "Chinese, Simplified"),
    "mnLanguage.zh-Hant": languageAction("mnLanguage.zh-Hant", "Chinese, Traditional"),
    "mnLanguage.fr": languageAction("mnLanguage.fr", "French"),
    "mnLanguage.de": languageAction("mnLanguage.de", "German"),
    "mnLanguage.hu": languageAction("mnLanguage.hu", "Hungarian"),
    "mnLanguage.ja": languageAction("mnLanguage.ja", "Japanese"),
    "mnLanguage.pt": languageAction("mnLanguage.pt", "Portuguese"),
    "mnLanguage.ru": languageAction("mnLanguage.ru", "Russian"),
    "mnLanguage.es": languageAction("mnLanguage.es", "Spanish"),
    mnPageLayoutView: { checked: pageLayout === true, disabled: !available || pageLayout == null, run: () =>
    {
      void rulesOperation(async () => setPageLayout(await bridge.selectPageLayoutView())).catch((reason) => setError(String(reason)));
    } },
    mnPinMarkers: { checked: display.pins, run: () => setDisplay({ ...display, pins: !display.pins }) },
    mnShowLabels: { checked: display.labels, run: () => setDisplay({ ...display, labels: !display.labels }) },
    // FUN_01c8e8b0 clears dependent annotations when values are hidden.
    mnAppendValueToLabel: { checked: display.values, run: () => setDisplay(toggleDisplay(display, "values")) },
    mnPackageNumbers: { checked: !!display.packageNumbers, run: () => setDisplay({ ...display, packageNumbers: !display.packageNumbers }) },
    mnAppendToleranceToLabel: { checked: !!display.tolerance, disabled: !display.values, run: () => setDisplay({ ...display, tolerance: !display.tolerance }) },
    mnAppendUnitToLabel: { checked: !!display.units, disabled: !display.values, run: () => setDisplay({ ...display, units: !display.units }) },
    ZoomIn: { run: () => schematic.current?.zoom(1.25) },
    ZoomOut: { run: () => schematic.current?.zoom(0.8) },
    ZoomNormal: { run: () => schematic.current?.normal() },
    ZoomAll: { run: () => schematic.current?.fit() },
    mnZoomWindow: { disabled: !available, checked: tool === "zoomWindow", run: () => choose("zoomWindow") },
    PageWidth: { disabled: !available || !document.parts.length, run: () => { void fitPaper(false).catch((reason) => setError(String(reason))); } },
    WholePage: { disabled: !available || !document.parts.length, run: () => { void fitPaper(true).catch((reason) => setError(String(reason))); } },
    mnRedraw: { run: () => setDisplay({ ...display }) },
    CalculateOperatingPoint: { disabled: !canRunDc, run: () => { void runAnalysis({ type: "operatingPoint" }, true); } },
    CalculateNodalVoltages: { disabled: !canRunDc, run: () => { void openAnalysis("acNodal"); } },
    ACMultiSine: { disabled: !analyzable, run: () => { void openAnalysis("multisine"); } },
    NetworkAnalysisMnu: { disabled: !analyzable, run: () => { void openAnalysis("network"); } },
    ACTimeFunctionMnu: { disabled: !canRunDc, run: () => { void openAnalysis("acTime"); } },
    ACVectorDiagram: { disabled: !canRunDc, run: () => { void runAnalysis({ type: "acPhasor" }); } },
    DCTransferCharacteristic: { disabled: !canRunDc, run: () => { void openAnalysis("dc"); } },
    TemperatureAnalysis1: { disabled: !draftNodal || !document.parts.length, run: () => { void openAnalysis("temperature"); } },
    Transient: { disabled: !canRunDc, run: () => { void openAnalysis("transient"); } },
    DigitalTransient: { disabled: !available || !document.parts.length || interactiveActive, run: openDigitalTiming },
    mnDigitalStepbyStep: { disabled: !available || !document.parts.length || !document.interactiveOwner || interactiveActive,
      checked: !!steps.panel, run: () => { setTool("select"); void steps.start(); } },
    FourierSeries: { disabled: !(analyzable || nativeEditable) || !document.parts.length, run: () => openSeries() },
    FourierSpectrum: { disabled: !(analyzable || nativeEditable) || !document.parts.length, run: () => setDialog("spectrum") },
    ACTransferCharateristic: { disabled: !canRunDc, run: () => { void openAnalysis("ac"); } },
    RunLastSimulation: { disabled: !available || !analysis.canRepeat || !repeatSourceAvailable, run: () =>
    {
      if (analysis.repeatTiming) { openDigitalTiming(); }
      else if (analysis.repeatSymbolic) { symbolicResponse(analysis.repeatSymbolic).run(); }
      else if (analysis.repeatSeries) { openSeries(analysis.repeatSeries.source ?? undefined); }
      else if (analysis.repeatSpectrum) { setDialog("spectrum"); }
      else if (analysis.repeatNoise)
      {
        void rulesOperation(async () => { setError(""); await showNoiseResults(null); }).catch((reason) => setError(String(reason)));
      }
      else { void runAnalysis({ type: "repeat" }); }
    } },
    mnTableofDCresults: { disabled: !canRunDc, run: () => { void runAnalysis({ type: "dcTable" }); } },
    mnTableofACresults: { disabled: !canRunDc, run: () => { void openAnalysis("acTable"); } },
    Contents: helpAction,
    HelpOnComponents: helpAction,
    miTiaraWiki: websiteAction("wiki"),
    miTiaraRepository: websiteAction("repository"),
    miTiaraLicense: websiteAction("license"),
    miTiaraDownloads: websiteAction("downloads"),
  };
  const menuState = { insideMacro: (document.macroDepth ?? 0) > 0, interactiveRunning: interactiveActive };
  const menus: Menu[] = referenceMenus(actions, {
    Import: [
      { id: "draft-import-image", label: "Schematic image…", disabled: !available || !componentOwner,
        reason: "Review detected parts, wires and labels before opening a new draft.",
        run: () => { setError(""); setDialog("imageImport"); } },
      { id: "draft-import-kicad", label: "KiCad schematic…", disabled: !available || !componentOwner,
        reason: "Choose a root .kicad_sch file. TIARA places all sheet instances side by side in one editable draft.",
        run: () => { if (componentOwner) { void importSchematic(componentOwner, "kicad").catch(reason => setError(String(reason))); } } },
    ],
    mnTM: [
      { id: "draft-supply", label: "DC power supply (simulated)", disabled: !available || !document.interactiveOwner || !document.parts.length,
        run: () => { if (document.interactiveOwner) { setTool("select"); setSupplyRequest({ owner: document.interactiveOwner }); } } },
      { id: "draft-load", label: "Electronic load (simulated)", disabled: !available || !document.interactiveOwner || !document.parts.length,
        run: () => { if (document.interactiveOwner) { setTool("select"); setLoadRequest({ owner: document.interactiveOwner }); } } },
      { id: "draft-rf", label: "RF signal generator (simulated)", disabled: !available || !document.interactiveOwner || !document.parts.length,
        run: () => { if (document.interactiveOwner) { setTool("select"); setRfRequest({ owner: document.interactiveOwner }); } } },
    ],
    mnFile: [
      { id: "recover-autosave", label: "Recover autosave…", disabled: !available || !!pcb || !!recovery || !componentOwner,
        run: () => { void rulesOperation(async () => setRecovery(await bridge.autosaveHistory())).catch(reason => setError(String(reason))); } },
      { id: "draft-export-tina-circuit", label: "Export TINA circuit…", disabled: !available || !!tinaExport,
        run: () => { setError(""); setTinaExport({ error: "" }); } },
      { id: "draft-import-proteus", label: "Import Proteus project (.pdsprj)…", disabled: !available || !!proteus || !document.interactiveOwner, run: () =>
      {
        const owner = document.interactiveOwner;
        if (owner) { void rulesOperation(() => bridge.openProteus(owner)).then(setProteus).catch(reason => setError(String(reason))); }
      } },
      { id: "draft-inspect-msjs", label: "Inspect Multisim Live (.msjs)…", disabled: !available || !!multisim, run: () =>
      {
        setError("");
        void rulesOperation(bridge.openMultisimLive).then(setMultisim).catch(reason => setError(String(reason)));
      } },
      { id: "draft-new-tiara-macro", label: "New TIARA macro", disabled: !available, run: () => { setTool("select"); void perform(() => fileAction(() => bridge.newDocument("macro"))); } },
      { id: "draft-example", label: "Open voltage divider", disabled: !available, run: () => { setTool("select"); void perform(() => fileAction(() => bridge.newDocument("example"))); } },
    ],
    View: [
      { id: "view-analysis-results", label: "Analysis results", ...analysisResultsAction },
      { id: "draft-drawing-preferences", label: "Drawing Preferences...", disabled: !available || drawingPreferences != null, run: () =>
      {
        void rulesOperation(async () => setDrawingPreferences(await bridge.openDrawingPreferences())).catch((reason) => setError(String(reason)));
      } },
      { id: "view-templates", label: "Templates", checked: tools.templates.visible, run: () => changeLayout({ templates: !tools.templates.visible }) },
      { id: "view-groups", label: "Groups", checked: tools.groups.visible, run: () => changeLayout({ groups: !tools.groups.visible }) },
      { id: "view-properties", label: "Properties", checked: properties && !exam, run: toggleProperties },
      { id: "view-results", label: "Results", checked: results, run: () => changeResultsVisibility(!results) },
      { id: "sheet-black", label: "Black schematic background", checked: sheetBackground.black, run: sheetBackground.toggle },
      { id: "plot-black", label: "Black results background", checked: plotBackground.black, run: plotBackground.toggle },
      { id: "theme-light", label: "Use light theme", checked: theme === "light", run: () => setTheme("light") },
      { id: "theme-dark", label: "Use dark theme", checked: theme === "dark", run: () => setTheme("dark") },
      { id: "theme-contrast", label: "Use high contrast theme", checked: theme === "contrast", run: () => setTheme("contrast") },
    ],
    mnAnalysis: [
      { id: "draft-system-verilog", label: "SystemVerilog Test Bench…",
        disabled: !available || !document.interactiveOwner || interactiveActive || !!examTool,
        run: () => { setError(""); setDialog("systemVerilog"); } },
      { id: "draft-netlist", label: "SPICE netlist", disabled: !tsmEditable, run: () => { void perform(bridge.readNetlist, "Netlist"); } },
    ],
  }, menuState);
  const view = menus.find(menu => menu.id === "View");
  if (view) { view.items = groupViewItems(view.items); }
  const editItems = menus.find(menu => menu.id === "Edit")?.items;
  if (editItems)
  {
    const draftOnly = "Groups require an editable TIARA draft.";
    editItems.splice(editItems.findIndex(item => item.id === "mnSelectAll") + 1, 0,
      { id: "draft-group", label: "Group selection", disabled: !tsmEditable || !groupState.canGroup,
        reason: !tsmEditable ? draftOnly : groupState.canGroup ? undefined : "Select two or more components at this level.",
        run: () => void edit({ type: "group" }) },
      { id: "draft-ungroup", label: "Ungroup", disabled: !tsmEditable || !selectedGroup,
        reason: !tsmEditable ? draftOnly : selectedGroup ? undefined : "Select a group outline.",
        run: () => void edit({ type: "ungroup" }) });
  }
  const measurementItems = menus.find(menu => menu.id === "mnTM")?.items;
  const fpgaIndex = measurementItems?.findIndex(item => item.id === "mnConfigFPGA") ?? -1;
  if (measurementItems && fpgaIndex >= 0)
  {
    measurementItems.splice(fpgaIndex + 1, 0, {
      id: "draft-fpga-project", label: "Create VHD & UCF File…", ...fpgaExport(),
    });
  }
  function changeLayout(change: Partial<WorkbenchLayout>)
  {
    if (change.templates) { tools.show("templates"); }
    if (change.groups) { tools.show("groups"); }
    if (change.library && !change.properties) { tools.show("library"); }
    if (change.properties && !change.library) { tools.show("properties"); }
    setLayout((current) => ({ ...current, ...change }));
  }
  function changeResultsVisibility(visible: boolean)
  {
    setResults(visible);
    changeLayout({ results: visible });
  }
  function resizePanel(side: PanelSide, value: number)
  {
    const size = boundPanelSize(side, value);
    if (side === "right" && exam) { setExamWidth(Math.max(300, size)); return; }
    setLayout((current) => ({ ...current, sizes: { ...current.sizes, [side]: size } }));
  }
  function resize(side: PanelSide, start: { clientX: number; clientY: number; currentTarget: HTMLElement })
  {
    const initial = side === "right" && exam ? examWidth : layout.sizes[side];
    const target = start.currentTarget;
    const move = (event: globalThis.PointerEvent) =>
    {
      const delta = side === "bottom" ? start.clientY - event.clientY : (event.clientX - start.clientX) * (side === "left" ? 1 : -1);
      resizePanel(side, initial + delta);
    };
    const end = () => { window.removeEventListener("pointermove", move); window.removeEventListener("pointerup", end); target.classList.remove("dragging"); };
    target.classList.add("dragging");
    window.addEventListener("pointermove", move); window.addEventListener("pointerup", end, { once: true });
  }
  function separator(side: PanelSide)
  {
    const current = side === "right" && exam ? examWidth : layout.sizes[side];
    const { min, max } = side === "right" && exam ? { min: 300, max: panelSizes.right.max } : panelSizes[side];
    return <div className={`resize ${side}`} role="separator" tabIndex={0} aria-label={`Resize ${side} panel`}
      aria-orientation={side === "bottom" ? "horizontal" : "vertical"} aria-valuenow={current} aria-valuemin={min} aria-valuemax={max}
      onPointerDown={(event) => { event.preventDefault(); resize(side, event); }} onKeyDown={(event) =>
      {
        const delta = ["ArrowRight", "ArrowUp"].includes(event.key) ? 10 : ["ArrowLeft", "ArrowDown"].includes(event.key) ? -10 : 0;
        if (!delta) { return; }
        event.preventDefault(); resizePanel(side, current + delta);
      }} />;
  }
  function openBoard(view: PcbView, owner?: string)
  {
    setPcb(view);
    setPcbDocument(owner);
    setPcbModified(view.dirty);
    setActiveEditor("pcb");
  }
  async function activateEditor(id?: string)
  {
    if (id === "python" || id === "flowchart" || id === "gerber" || isSource(id)) { setActiveEditor(id); return true; }
    const board = id === "pcb";
    // Board requests validate against their original sheet. Re-select it when
    // returning from a different circuit, without opening a fresh PCB session.
    const target = board ? pcbDocument : id;
    if ((board && (!target || !document.documents?.some(t => t.id === target))) ||
        (target && target === (document.documentId ?? "preview")))
    {
      setActiveEditor(board ? "pcb" : undefined);
      return true;
    }
    let succeeded = false;
    await perform(() => fileAction(() => target ? bridge.activateDocument(target) : bridge.newDocument()), undefined,
      () => { succeeded = true; setActiveEditor(board ? "pcb" : undefined); });
    return succeeded;
  }
  function closePanel(id: EditorPanel["id"])
  {
    // A native close may finish after another tab has taken focus.
    const recent = recentEditors.current;
    if (recent.current !== id) { return; }
    if (recent.previous === "pcb" && pcb && pcbDocument === document.documentId) { setActiveEditor("pcb"); return; }
    if (id !== "flowchart" && recent.previous === "flowchart" && charts.panel) { setActiveEditor("flowchart"); return; }
    if (id !== "gerber" && recent.previous === "gerber" && gerberPreview) { setActiveEditor("gerber"); return; }
    setActiveEditor(undefined);
    requestAnimationFrame(() => schematic.current?.focus());
  }
  const panels: EditorPanel[] = [];
  if (charts.panel) { panels.push(charts.panel); }
  if (pcb)
  {
    panels.push({
      id: "pcb", name: "PCB Design", icon: <Icon name="pcb" />, modified: pcbModified, busy: pcbBusy,
      window: { id: "pcb", view: pcb, execute: async action => {
        setPcbBusy(true);
        try {
          const next = await bridge.pcbDesign(action);
          if (next) { setPcb(next); setPcbModified(next.dirty); }
          return next;
        } finally { setPcbBusy(false); }
      } },
      onClose: () => { void activateEditor("pcb").then(ok => { if (ok) { requestPcbClose(n => n + 1); } }); },
      render: props => <PcbDesign key={pcb.session} initial={pcb} {...props} closeRequest={pcbClose}
        onActivate={() => void activateEditor("pcb")} onModified={setPcbModified} onBusy={setPcbBusy} onView={setPcb}
        onClose={() => {
          setPcb(undefined); setPcbDocument(undefined); setPcbModified(false); setPcbBusy(false);
          requestPcbClose(0); closePanel("pcb");
        }} />,
    });
  }
  if (gerberPreview)
  {
    panels.push({
      id: "gerber", name: "Gerber Viewer", modified: false, icon: <GerberIcon />, busy: gerberBusy || sources.busy,
      window: { id: "gerber", view: gerberPreview, open: sources.open, exportLayer: sources.exportLayer },
      onClose: () => requestGerberClose(n => n + 1),
      render: props => <GerberViewer key={gerberPreview.session} {...gerberPreview} {...props}
        onEditSource={sources.open} exportLayer={sources.exportLayer}
        onBusy={setGerberBusy} closeRequest={gerberClose} onClose={sources.close} />,
    });
    panels.push(...sources.panels);
  }
  function keyDown(event: KeyboardEvent)
  {
    if (activeEditor) { return; }
    if (lessonOwner || window.document.querySelector("dialog[open]"))
    {
      if (event.key === "F5" || ((event.ctrlKey || event.metaKey) && ["n", "o", "s", "p"].includes(event.key.toLowerCase()))) { event.preventDefault(); }
      return;
    }
    if (event.key === "F5") { event.preventDefault(); if (!busy) { actions.mnRedraw.run?.(); } return; }
    if (event.defaultPrevented || event.isComposing) { return; }
    if ((event.ctrlKey || event.metaKey) && !event.altKey && !event.shiftKey && event.key === ",")
    {
      event.preventDefault();
      if (!event.repeat && !actions.mnEditorOptions.disabled) { actions.mnEditorOptions.run?.(); }
      return;
    }
    if (examTool && event.key === "Escape") { event.preventDefault(); armExam(null); return; }
    if (event.key === " " && event.target instanceof Element && event.target.closest("button")) { return; }
    if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "c")
    {
      const selection = window.getSelection();
      if (selection && !selection.isCollapsed && selection.anchorNode?.parentElement?.closest(".part-metadata")) { return; }
    }
    if (event.key !== "F1" && event.target instanceof Element &&
      (event.target.matches("input, textarea, select") || event.target.closest(".analysis-table"))) { return; }
    if (examTool && !event.ctrlKey && !event.metaKey) { return; }
    const referenceCommand = referenceShortcut(event, menuState, actions);
    if (referenceCommand)
    {
      event.preventDefault();
      if (referenceCommand === "Contents" && event.repeat) { return; }
      if (!busy && !actions[referenceCommand]?.disabled) { actions[referenceCommand]?.run?.(); }
      return;
    }
    if (event.altKey) { return; }
    if (!available) { return; }
    const control = event.ctrlKey || event.metaKey;
    if (control)
    {
      const key = event.key.toLowerCase();
      // The unavailable AI Assistant shortcut must not fall through to Select All.
      if (event.shiftKey && key === "a") { event.preventDefault(); return; }
      const command = ({ n: "mnNew", o: "Open", s: event.shiftKey ? "SaveAs" : "Save", z: event.shiftKey ? "mnRedo" : "mnUndo", y: "mnRedo",
        a: "mnSelectAll", c: "Copy", x: "Cut", v: "Paste" } as Record<string, string>)[key];
      if (command)
      {
        event.preventDefault();
        if (!actions[command].disabled) { actions[command].run?.(); }
      }
      return;
    }
    if (event.target instanceof Element && event.target.closest("[role=menubar]")) { return; }
    if (event.key === "Escape") { setTool("select"); }
    if (!editable) { return; }
    if (event.key.toLowerCase() === "n" && tsmEditable && componentOwner)
    {
      event.preventDefault();
      choose("netLabel");
      return;
    }
    const toolKey: Record<string, Tool> = { r: "R", c: "C", l: "L", d: "D", v: "V", i: "I", g: "GND", w: "wire", h: "pan", s: "select" };
    const next = toolKey[event.key.toLowerCase()];
    if (next)
    {
      const why = draftPlacementReason(next, document.format === "tsc");
      if (why)
      {
        setTool("select");
        setError(why);
      }
      else
      {
        setTool(next);
      }
    }
    if (event.key === "Delete") { event.preventDefault(); edit({ type: "delete" }); }
    if (event.key === " " && transformable) { event.preventDefault(); edit({ type: "rotate" }); }
  }
  useEffect(() =>
  {
    window.addEventListener("keydown", keyDown);
    return () => window.removeEventListener("keydown", keyDown);
  });
  return <InstrumentProvider port={bridge.instrumentPort} owner={document.interactiveOwner}>
    <DeviceProvider sheet={document}>
    <div className="workbench" data-theme={theme} data-python={pythonActive || undefined} data-board={activePanel} data-black-sheet={sheetBackground.black || undefined}
      data-black-results={plotBackground.black || undefined}>
    {lessonOwner && <Lessons owner={lessonOwner} close={() => setLessonOwner(undefined)} />}
    <header className="title-bar">
      <img className="brand" src={wordmark} alt="TIARA" />
      {pythonActive ? <span className="py-slot" ref={setPythonMenu} /> : activePanel ?
        <nav className="board-nav" aria-label={activePanel === "flowchart" ? "Flowchart tools" : "Board tools"}>
          <button onClick={() => setActiveEditor(undefined)}>Schematic</button>
          {isSource(activePanel) && <button onClick={() => setActiveEditor("gerber")}>Gerber Viewer</button>}
          {activePanel === "flowchart" ? null : activePanel === "pcb" ? <button disabled={gerberOpening} onClick={() => void openGerber()}>
            {gerberPreview ? "Gerber Viewer" : "Open Gerber…"}</button>
            : <button disabled={actions.mnPCBWizard.disabled} onClick={() => actions.mnPCBWizard.run?.()}>PCB Design</button>}
        </nav> : <MenuBar menus={menus} />}
      <span className="title-divider" /><span className="project-title">{pythonActive ? "Python Shell" :
        activePanel === "flowchart" ? charts.panel?.name : activePanel === "pcb" ? pcb?.name : activePanel === "gerber" ? gerberPreview?.layers[0]?.name :
          sources.panels.find(panel => panel.id === activePanel)?.name ?? "Circuit workbench"}</span>
      {!activeEditor && <span className="draft-badge">DRAFT</span>}
      <div className="title-actions"><button aria-label="Toggle theme" title="Toggle theme" onClick={() => setTheme(theme === "dark" ? "light" : "dark")}><Icon name="sun" /></button></div>
    </header>
    {!bridge.native && <div className="preview-banner">Layout preview · Start the Tauri desktop to edit, open, save, and solve circuits.</div>}
    <div className="work-area" style={{ "--left-width": `${tools.left ? leftWidth : 0}px`, "--right-width": `${inspectorWidth}px`, "--right-limit": exam ? "max(300px, 40vw)" : "23vw", "--bottom-height": `${results ? bottomHeight : 0}px` } as CSSProperties}>
      <nav className="activity-rail" aria-label="Tool windows">
        <button aria-label="Component library" title="Component library" aria-pressed={library} onClick={() => changeLayout({ library: !library })}><Icon name="library" /></button>
        <button aria-label="Templates" title="Templates" aria-pressed={tools.templates.visible} onClick={() => changeLayout({ templates: !tools.templates.visible })}><Icon name="templates" /></button>
        <button aria-label="Groups" title="Groups" aria-pressed={tools.groups.visible} onClick={() => changeLayout({ groups: !tools.groups.visible })}><Icon name="groups" /></button>
        <button aria-label="Results panel" title="Results panel" aria-pressed={results} onClick={() => changeResultsVisibility(!results)}><Icon name="results" /></button>
        <span className="rail-spacer" /><img src={appIcon} width="24" height="24" alt="" />
      </nav>
      <div className="panel-grid" data-library={tools.left} data-properties={tools.right} data-results={results}>
        <ComponentBrowser editable={editable} tool={tool} onChoose={choose} dock={tools.library} nativeDocument={document.format === "tsc"}
          imported={{ available, canPlace: tsmEditable, managerOpen: !!partsDialog || pcbComponentWizard, onManage: manageParts,
            onPlace: ({ id, unit, style, footprint }, name) => chooseLibraryPart(id, unit, style, name, [], undefined, undefined, footprint) }}
          initial={reloadedLibrary ?? undefined} symbolRevision={symbolRevision}
          onChooseModel={(id, name) => { setModelName(name); choose(`model:${id}`); }}
          onChooseComponent={(id, name) => { setModelName(name); choose(`component:${id}`); }} />
        <Groups dock={tools.groups} sheet={document} editable={tsmEditable} edit={edit} />
        <Templates dock={tools.templates} document={document} editable={editable}
          editing={document.documentId && !document.macroDepth ? templateEdits.get(document.documentId) : undefined}
          saved={entry => { if (document.documentId) { rememberTemplate(document.documentId, entry); } }}
          edit={async entry => {
            const owner = document.interactiveOwner;
            if (!owner || !editable) { return; }
            await perform(() => fileAction(async () => {
              const { document: copy } = await bridge.schematicTemplates({ type: "edit", id: entry.id, owner });
              if (!copy?.documentId || copy.documentId === document.documentId) {
                throw new Error("TIARA could not open a separate sheet for this template.");
              }
              return copy;
            }), undefined, copy => {
              if (copy.documentId) { rememberTemplate(copy.documentId, entry); }
              setActiveEditor(undefined);
              setClipboardPlacement(null);
            });
          }}
          place={async id => {
            const owner = document.interactiveOwner;
            if (!owner || !editable) { return; }
            await perform(async () => {
              const { document: staged } = await bridge.schematicTemplates({ type: "stage", id, owner });
              if (!staged?.pendingSelection || staged.interactiveOwner !== owner) {
                throw new Error("The template could not be prepared for this sheet.");
              }
              setRenameDuplicateWireIds(null);
              setClipboardPlacement({ type: "pasteSelection", owner, preview: staged.pendingSelection });
              setTool("pasteSelection");
              schematic.current?.focus();
              return staged;
            });
          }} />
        {tools.left && separator("left")}
        <main className="editor island" inert={!pythonActive && !!netlistEditor && netlistDocked} data-locked={schematicLocked ?? true}>
          <DockSpace sheet={document} busy={!available} pythonActive={pythonActive} cameras={cameras.current} onError={setError}
            panels={panels} activePanel={activePanel} onActivate={activateEditor}
            onRefresh={snapshot => {
              void (snapshot ? Promise.resolve(snapshot) : bridge.readSnapshot()).then(next => {
                setDocument(prev => next.documentId === prev.documentId && !running.current ? next :
                  { ...prev, documents: prev.documents?.map(tab => next.documents?.find(item => item.id === tab.id) ?? tab) });
              }).catch(why => setError(String(why)));
            }}
            trail={activePanel ? null : <>
            {!!document.macroDepth && !pythonActive && <button disabled={busy} onClick={() => { void leaveMacroScope().catch((reason) => setError(String(reason))); }}>Back to parent sheet</button>}
            {document.optimizationTarget && <span className="target-status" role="status">Target: {document.optimizationTarget.label}{document.optimizationTarget.node != null ? ` · V(${document.optimizationTarget.node})` : " · no net"}</span>}
            {document.controlObject && <span className="control-status" role="status">Control: {document.controlObject.label}</span>}
            <span className="tab-trail">{pythonActive ? "CODE EDITOR" : document.macroDepth ? `MACRO LEVEL ${document.macroDepth}` : "SCHEMATIC EDITOR"}</span></>}
          python={python ? props => <PythonShell key={python.session} info={python} {...props}
            menu={pythonMenu} onActivate={() => setActiveEditor("python")}
            editable={document.access === "edit" && python.owner === document.interactiveOwner && available}
            onClose={() => {
              setActiveEditor(current => current === "python" ? undefined : current); setPython(null);
              requestAnimationFrame(() => schematic.current?.focus());
            }}
            onPlace={(text, font) => rulesOperation(async () =>
            {
              const snapshot = await bridge.pythonShell.place(python.session, text, cursor, font);
              // The annotation needs a visible SVG for its first text measurement.
              setActiveEditor(undefined);
              setDocument(snapshot); setTool("select"); setNetlist(""); setRulesReveal(snapshot.selected);
            })} /> : undefined}>
          {showToolbar && <div className="editor-toolbar schematic-toolbar" role="toolbar" aria-label="Editor toolbar">
            {(["select", "pan", "wire"] as const).map((item) => <button key={item} title={item === "select" ? "Select (S)" : item === "pan" ? "Pan (H)" : "Wire: click two points (W)"} aria-label={item === "select" ? "Select" : item === "pan" ? "Pan" : "Wire"} aria-pressed={tool === item} disabled={item === "wire" && !editable} onClick={() => choose(item)}><Icon name={item === "select" ? "pointer" : item} /></button>)}
            <button title="Net label (N) — click a pin or wire" aria-label="Net label" aria-keyshortcuts="N"
              aria-pressed={tool === "netLabel"} disabled={!tsmEditable || !componentOwner}
              onClick={() => choose("netLabel")}><Icon name="netLabel" /></button>
            {document.format === "tsc" && <button title="Hide/Reconnect" aria-label="Hide/Reconnect" aria-pressed={tool === "hideReconnect"}
              disabled={!editable} onClick={() => choose("hideReconnect")}><Icon name="junction" /></button>}
            <button title="Insert Text" aria-label="Insert Text" aria-pressed={tool === "note:Text"} disabled={!editable || textInsertion !== null}
              onClick={() => { void openText(cursor).catch((reason) => setError(String(reason))); }}>T</button>
            <span className="separator" />
            <button title="Undo (Ctrl+Z)" aria-label="Undo" disabled={!editable || !document.canUndo} onClick={() => edit({ type: "undo" })}><Icon name="undo" /></button>
            <button title="Redo (Ctrl+Y)" aria-label="Redo" disabled={!editable || !document.canRedo} onClick={() => edit({ type: "redo" })}><Icon name="redo" /></button>
            <button title="Rotate (Space)" aria-label="Rotate clockwise" disabled={!transformable} onClick={() => edit({ type: "rotate" })}><Icon name="rotate" /></button>
            <span className="toolbar-spacer" />
            <button title="Open circuit" aria-label="Open circuit" disabled={!available} onClick={() => { setTool("select"); void perform(() => fileAction(bridge.openDocument)); }}><Icon name="open" /></button>
            <button title="Open library manager" aria-label="Parts library" disabled={!available} onClick={() => manageParts()}>
              <svg width="18" height="18" viewBox="0 0 20 20" fill="none" stroke="currentColor" strokeWidth="1.5" aria-hidden="true">
                <rect x="5" y="4" width="10" height="12" rx="1" /><path d="M2 6h3m-3 4h3m-3 4h3M15 6h3m-3 4h3m-3 4h3M8 7h4" />
              </svg>
            </button>
            <button title="Open Gerber layers, drill files, a Gerber job or a fabrication ZIP" aria-label="Open Gerber" disabled={!available || gerberOpening} onClick={() => { void openGerber(); }}><GerberIcon /></button>
            <button title="Save circuit (Ctrl+S)" aria-label="Save circuit" disabled={!available} onClick={() => { void perform(bridge.saveDocument); }}><Icon name="save" /></button>
            <div className="analysis-tools">
              <button className="run-button" title="DC operating point (Ctrl+Alt+D)" disabled={!canRunDc} onClick={() => { void runAnalysis({ type: "operatingPoint" }); }}><Icon name="run" /><span>Run DC</span></button>
              <button className="run-button" data-reference-control="ToolInteractive" aria-label="Interactive mode On/Off"
                aria-pressed={interactiveActive} aria-busy={interactiveStarting || interactiveStopping} disabled={interactiveDisabled}
                title={interactiveMessage ?? "Interactive mode On/Off"} onClick={() =>
                {
                  setError("");
                  if (interactiveActive)
                  {
                    void interactiveController.stop();
                  }
                  else
                  {
                    startInteractive();
                  }
                }}><Icon name={interactiveActive ? "stop" : "run"} /><span>{interactiveActive ? "Stop" : "Interactive"} {interactiveName}</span></button>
              <fieldset className="interactive-mode-selector" disabled={!available} data-reference-control="ToolInteractModeSelect" title="Select interactive mode">
                <MenuBar label="Interactive mode selector" menus={[interactiveModeMenu(menus)]} />
              </fieldset>
            </div>
          </div>}
          {probePage && <NodalProbe reading={probeReading} locate={!!analysis.result?.nodalTable} sourceCurrent={document.format === "tsc" && analysis.result?.domain === "point"}
            onClose={() => { setTool("select"); schematic.current?.focus(); }} />}
          {steps.panel}
          {liveMeters?.length ? <LiveImpedances readings={liveMeters} /> : null}
          <Schematic onEditSymbol={symbolEditor ? openBlockWizard : undefined}
            onEditProgram={macroSymbol?.hdlSource ? openMacroProperties : editFlowchart}
            key={document.documentId ?? "preview"} document={document} logicMarkers={digitalStates ? steps.markers : undefined} tool={tool} enabled={available} controller={schematic} display={{ ...display, wireIds: wireIds === true }}
            meterValues={liveMeters && new Map(liveMeters.map((reading) => [reading.id, meterValue(reading)]))}
            pendingPicture={tool === "pastePicture" && clipboardPlacement?.type === "pastePicture" && clipboardPlacement.owner === document.interactiveOwner ? clipboardPlacement.preview : undefined}
            pendingMacro={tool === "placeMacro" && pendingMacro?.owner === document.interactiveOwner ? pendingMacro?.preview : undefined}
            pendingSelection={duplicateWireIds.length ? undefined : selectionPreview}
            page={pageInfo}
            autoWire={autoWire}
            initialCamera={cameras.current.get(document.documentId ?? "preview")}
            onCameraChange={(camera) => { cameras.current.set(document.documentId ?? "preview", camera); }}
            onProbe={pickNodalVoltage} located={located?.objects} locatedPins={located?.pins}
            onExamPart={pickExamPart}
            onPinSelect={pickConnectionPin}
            onNetLabel={componentOwner && document.format === "tsm" ? openNetLabel : undefined}
            onTitleBlockProperties={openTitleBlock}
            onPictureProperties={openPictureProperties}
            onTextProperties={openTextProperties}
            onTextLink={followSchematicLink}
            onEdit={(action) => editable || action.type === "select" || action.type === "selectMany" || action.type === "selectNet" ? edit(action) : Promise.resolve()} onCursor={setCursor} onEscape={() => examTool ? armExam(null) : setTool("select")} />
          </DockSpace>
        </main>
        {netlistEditor && <NetlistEditorWindow key={netlistEditor.getSnapshot().info.session} controller={netlistEditor}
          docked={netlistDocked} onToggleDock={toggleNetlistDock}
          onOptions={() => openAnalysisOptions("netlist")}
          onMode={() => openAnalysisMode("netlist")}
          onPrinterSetup={bridge.netlistPrinterSetup}
          onPrint={bridge.netlistPrint}
          onClose={() =>
          {
            setNetlistEditor((current) => current === netlistEditor ? null : current);
            requestAnimationFrame(() => { if (!netlistCurrent.current) { schematic.current?.focus(); } });
            if (netlistEditor.getSnapshot().exitRequested) { void bridge.closeApplication().catch((reason) => setError(String(reason))); }
          }} />}
        {tools.right && separator("right")}
        {exam && <aside className="island" aria-label="Exam Manager" data-exam-manager style={{ gridArea: "properties" }}>
          <ExamManager key={componentOwner} owner={componentOwner} state={exam} parts={document.parts} busy={busy} run={runExam}
            openLessons={() => { armExam(null); setLessonOwner(componentOwner); }}
            tool={examTool} arm={armExam} target={examTarget} clearTarget={() => setExamTarget(null)} />
        </aside>}
        {layout.properties && !exam && <ToolPanel dock={tools.properties}>
          {document.interactiveOwner && <QuickMeters key={document.interactiveOwner} sheet={document}
            request={meterRequest} available={available} dismissOnEscape={tool === "select"} onDismiss={() => schematic.current?.focus()} />}
          <InstrumentRack sheet={document} open={request =>
          {
            setTool("select");
            setPlacedRequest(request);
          }} />
          {selectedGroup ? <section className="annotation-properties" aria-label="Selected group">
            <strong>{selectedGroup.name}</strong>
            <dl><dt>Members</dt><dd>{selectedGroup.members.length}</dd><dt>Virtual ports</dt><dd>{selectedGroup.ports.length}</dd></dl>
            <p className="property-help">Drag a selected component or use the arrow keys to move the group. Port connections follow it.</p>
            <button disabled={!tsmEditable} onClick={() => {
              changeLayout({ groups: true }); void edit({ type: "focusGroup", id: selectedGroup.id });
            }}>Edit group</button>
            <button disabled={!tsmEditable} onClick={() => void edit({ type: "ungroup" })}>Ungroup</button>
          </section> : selected ? <>
            <div className="property-title"><SymbolPreview part={selected} native={document.format === "tsc"}
              symbol={selectedSymbol} /><div><strong>{selected.label}</strong><small>{document.format === "tsc" ? selectedSymbol?.name ?? "Native symbol unavailable" : palette.find((item) => item.kind === selected.kind)?.name ?? selected.kind}</small></div></div>
            <div className="section-label">COMPONENT</div>
            {selectedRail && <RailValueField key={JSON.stringify([componentOwner, selected.id, selected.value])}
              rail={selectedRail} defaultValue={selected.value || selectedRail.label} disabled={!propertiesEditable}
              onKeyDown={event => {
                if (event.key === "Escape") { event.currentTarget.value = selected.value || selectedRail.label; }
                if (event.key === "Escape" || event.key === "Enter") { event.currentTarget.blur(); }
              }}
              onBlur={event => {
                const value = event.currentTarget.value;
                event.currentTarget.value = selected.value || selectedRail.label;
                if (value !== event.currentTarget.value) { void edit({ type: "value", id: selected.id, value }); }
              }} />}
            <ComponentReferenceField key={JSON.stringify([componentOwner, document.documentId, document.selected.length, selected.id, selected.label])}
              label={selected.label} disabled={!propertiesEditable || !componentOwner || nativeGround}
              onRename={(label) =>
              {
                if (componentOwner) { void edit({ type: "componentReference", owner: componentOwner, id: selected.id,
                  previous: selected.label, label }); }
              }} />
            <dl><dt>Pins</dt><dd>{selected.pins.length + (libraryDrawing?.supplies?.length ?? 0)}</dd></dl>
            {document.selected.length === 1 && <ConnectionEditor sheet={document} item={selected}
              pin={pickedPin && pickedPin.owner === componentOwner && pickedPin.id === selected.id ? pickedPin.pin : undefined}
              onPinSelect={pickConnectionPin} disabled={!propertiesEditable} onEdit={edit} onLabel={openNetLabel} />}
            {spiceLink && <section className="spice-link" aria-label="Linked SPICE model">
              <strong>{spiceLink.model}</strong>
              <span>{spiceLink.file}</span>
              {spiceLink.legacy ? <p>This link lacks saved terminal defaults. Rebuild it in New Macro Wizard.</p> : <>
                <p>{spiceLink.resolved ? "Simulation uses the saved copy." : "Choose the library to enable simulation."} The entire file is copied into this draft for this component.</p>
                <button disabled={!propertiesEditable || !tsmEditable || !componentOwner || !!wizardOwner}
                  onClick={() => { if (componentOwner) { void refreshSpiceLink(componentOwner, selected.id); } }}>
                  {spiceLink.resolved ? "Refresh SPICE library…" : "Choose SPICE library…"}
                </button>
              </>}
            </section>}
            <PowerPins pins={libraryDrawing?.supplies} />
            {libraryDrawing?.package && <PackagePads {...libraryDrawing.package} />}
            {libraryDrawing && <PadBonds pins={libraryDrawing.pins} bonds={libraryDrawing.bonds} />}
            {libraryDrawing?.power && libraryDrawing.pins[0]?.electrical === "power_in" &&
              <p className="property-help">Value names the {libraryDrawing.power} power net.</p>}
            {libraryDrawing && <PinFunctions key={JSON.stringify([componentOwner,selected.id])}
                pins={libraryDrawing.pins} disabled={!tsmEditable || !propertiesEditable || !componentOwner}
                onSelect={(pin,choice) =>
                {
                  if (componentOwner) { void edit({ type:"pinFunction", owner:componentOwner, id:selected.id,
                    number:pin.number, previous:pin.function ?? 0, choice }); }
                }} />}
            <ComponentPlacementFields key={JSON.stringify([componentOwner, document.documentId, document.selected.length, selected.id, selected.at, selected.rotation])}
              part={selected} disabled={!propertiesEditable || !componentOwner} rotationDisabled={nativeGround}
              onApply={(at, rotation) =>
              {
                if (componentOwner) { void edit({ type: "componentPlacement", owner: componentOwner, id: selected.id,
                  from: selected.at, fromRotation: selected.rotation, at, rotation }); }
              }} />
            {!selectedRail && (selected.kind !== "GND" || libraryDrawing?.power) && <label className="value-field">Value<input key={`${selected.id}-${selected.value}`} aria-label="Component value" defaultValue={selected.value} disabled={!editable || selected.locked} maxLength={256} onKeyDown={(event) => { if (event.key === "Enter") { event.currentTarget.blur(); } }} onBlur={(event) => { if (event.currentTarget.value !== selected.value) { edit({ type: "value", id: selected.id, value: event.currentTarget.value }); } }} /></label>}
            <button disabled={!propertiesEditable} onClick={() => { void openProperties(selected.id); }}>Edit component properties</button>
            {document.access === "inspect" && <p className="property-help">Read-only native inspection.</p>}
            {nativeGround && <p className="property-help">Native Ground supports position edits only.</p>}
          </> : selectedWire ? <ConnectionEditor sheet={document} item={selectedWire} disabled={!tsmEditable} onEdit={edit} onLabel={openNetLabel} />
          : selectedLabel ? <LabelInspector sheet={document} binding={selectedLabel} disabled={!tsmEditable} onEdit={edit} onLabel={openNetLabel} />
          : selectedTitle ? <div className="annotation-properties"><strong>Title Block</strong>
            <dl><dt>Position</dt><dd>{selectedTitle.x}, {selectedTitle.y}</dd></dl>
            <button disabled={!titleEditable} onClick={() => { void openTitleBlock(selectedTitle.id); }}>Edit title block</button>
          </div> : selectedPicture ? <div className="annotation-properties"><strong>Picture</strong>
            <dl><dt>Position</dt><dd>{selectedPicture.x}, {selectedPicture.y}</dd></dl>
            <button disabled={!picturePropertiesEditable} onClick={() => { void openPictureProperties(selectedPicture.id); }}>Edit picture properties</button>
          </div> : selectedAnnotation ? <div className="annotation-properties">
            <strong>{selectedParameters ? "Global parameters" : "purpose" in selectedAnnotation && selectedAnnotation.purpose === "PythonScript" ? "Python script" : selectedAnnotation.kind}</strong>
            <dl><dt>Position</dt><dd>{"at" in selectedAnnotation ? `${selectedAnnotation.at.x}, ${selectedAnnotation.at.y}` : `${selectedAnnotation.from.x}, ${selectedAnnotation.from.y} → ${selectedAnnotation.to.x}, ${selectedAnnotation.to.y}`}</dd></dl>
            {selectedParameters ? <p style={{ whiteSpace: "pre-wrap" }}>{annotationTextLines(selectedParameters).join("\n") || "No parameters shown."}</p>
              : "text" in selectedAnnotation && (selectedAnnotation.purpose === "PythonScript"
              ? <SourceCode tabIndex={0} aria-label="Script on schematic" language="python">{selectedAnnotation.text}</SourceCode>
              : <p>{selectedAnnotation.text}</p>)}
            {textPropertiesEditable && <button onClick={() => openTextProperties(selectedAnnotation.id)}>
              {selectedParameters ? "Edit parameters" : selectedAnnotation.purpose === "PythonScript" ? "Edit Python" : "Edit text"}
            </button>}
            {selectedMarker && (canSetMarkerLabel(selectedMarker)
              ? <button disabled={!markerEditable} onClick={() => openTextProperties(selectedMarker.id)}>Set Label</button>
              : <p className="property-help">This marker has no editable label.</p>)}
            <p className="property-help">Arrow keys move the selection one grid step.</p>
          </div> : <div className="empty-properties"><Icon name="properties" /><strong>Select a component</strong><p>Its values and position will appear here.</p><span className="section-label">DOCUMENT</span><dl><dt>Components</dt><dd>{document.parts.length}</dd><dt>Wires</dt><dd>{document.wires.length}</dd><dt>Shapes</dt><dd>{document.shapes.length}</dd><dt>Notes</dt><dd>{document.notes.length}</dd></dl></div>}
        </ToolPanel>}
        {results && separator("bottom")}
        {results && <section className="results island" aria-label="Results">
          <div className="results-tabs" role="tablist" aria-label="Results views">
            {["Output", "Netlist", ...(analysis.result?.nodalTable ? ["Table"] : analysis.result ? ["Curves", "Table"] : [])].map((tab) => <button key={tab} role="tab" aria-selected={outputTab === tab} onClick={() => { setOutputTab(tab); if (tab === "Netlist" && tsmEditable) { void perform(bridge.readNetlist, "Netlist"); } }}>{tab === "Output" && <span className="status-dot" />}{tab}</button>)}
            <span className="toolbar-spacer" /><span className="results-engine">{analysis.result?.engine ?? "Built-in solver"}</span><button disabled={analysisResultsAction.disabled} title="Open Analysis results" aria-label="Open Analysis results" onClick={analysisResultsAction.run}>↗</button><button title="Hide results" aria-label="Hide results" onClick={() => changeResultsVisibility(false)}><Icon name="close" /></button>
          </div>
          {analysis.result && (outputTab === "Curves" || outputTab === "Table") ? <RunResults key={analysis.result.id} run={analysis.result}
            location={currentTable && { ...located, onLocate: available && (tool === "select" || probePage) ? locateReading : undefined }}
            session={presentationSession(analysis.result)} mode={outputTab} phasorTools={{ helpAvailable: analysis.helpAvailable }} />
            : <pre role="tabpanel" aria-label={outputTab}>{outputTab === "Netlist" ? (netlist || "Run SPICE netlist from Analysis to inspect the current circuit.") : output}</pre>}
        </section>}
      </div>
      {serial && serial.owner === document.interactiveOwner && <SerialMonitor key={serial.session} info={serial}
        onProjectChange={() => refreshProject(serial.owner)}
        onClose={() => { setSerial(null); schematic.current?.focus(); }} />}
      {componentExplorer && <ComponentExplorerWindow initial={componentExplorer} activation={explorerActivation}
        revision={JSON.stringify([document.documents, document.documentId, document.macroDepth, document.parts, document.wires, document.virtualLabels, document.notes, document.shapes])}
        blocked={busy || !!fpgaProject || !!measurementOwner || !!propertiesDialog || !!markerDialog || !!pictureProperties || !!titleDraft || !!reconciliation || !!wizardOwner || dialog !== null || pageSetupVisible || !!printPreview || !!finderInfo || !!materialsReport || !!spiceExport || !!drawingPreferences || !!analysisParameters || !!analysisOptions || !!globalParameters || !!translation || !!designSession || !!spiceCommands || !!python || !!textInsertion || !!acOptimization || !!steadyState || !!batchSimulation || !!noiseAnalysis || !!ltspiceImport || !!componentBar || !!tinaImport || !!converters || aboutVisible}
        onAction={explorerAction} onFocusSheet={() => schematic.current?.focus()}
        onClose={() => { setComponentExplorer(null); schematic.current?.focus(); }} />}
      <nav className="right-rail" aria-label="Inspector windows"><button title="Properties" aria-label="Properties" aria-pressed={properties && !exam} onClick={toggleProperties}><Icon name="properties" /></button></nav>
    </div>
    {placedRequest && <PlacedInstrument sheet={document} request={placedRequest}
      close={() => { setPlacedRequest(undefined); schematic.current?.focus(); }} />}
    {scopeRequest && scopeRequest.owner === document.interactiveOwner && <Oscilloscope sheet={document}
      focusRequest={scopeRequest} onClose={() => { setScopeRequest(undefined); schematic.current?.focus(); }} />}
    {fpgaProject && <FpgaProjectDialog key={fpgaProject.session} info={fpgaProject}
      onAction={action => rulesOperation(() => bridge.fpgaProject(action))}
      onClose={(files, why) =>
      {
        setFpgaProject(undefined);
        setFpgaFiles(files);
        if (why) { setError(why); }
        schematic.current?.focus();
      }} />}
    {measurementOwner && measurementOwner === document.interactiveOwner &&
      <MeasurementOptionsDialog key={measurementOwner} owner={measurementOwner}
        onHardwareInfo={testcard.onHardwareInfo}
        onHardware={action => rulesOperation(() => bridge.measurementHardware(action))}
        onAction={action => action.type === "read" ? bridge.measurementOptions(action) :
          rulesOperation(() => bridge.measurementOptions(action))}
        onClose={snapshot =>
        {
          if (snapshot)
          {
            setDocument(current => current.interactiveOwner === measurementOwner ? snapshot : current);
          }
          setMeasurementOwner(undefined);
          schematic.current?.focus();
        }} />}
    {generatorRequest && generatorRequest.owner === document.interactiveOwner && <FunctionGenerator sheet={document}
      focusRequest={generatorRequest} onClose={() => { setGeneratorRequest(undefined); schematic.current?.focus(); }} />}
    {multimeterRequest && multimeterRequest.owner === document.interactiveOwner && <Multimeters sheet={document}
      focusRequest={multimeterRequest} onClose={() => { setMultimeterRequest(undefined); schematic.current?.focus(); }} />}
    {supplyRequest && supplyRequest.owner === document.interactiveOwner && <PowerPanel sheet={document} device="supply"
      focusRequest={supplyRequest} onClose={() => { setSupplyRequest(undefined); schematic.current?.focus(); }} />}
    {loadRequest && loadRequest.owner === document.interactiveOwner && <PowerPanel sheet={document} device="load"
      focusRequest={loadRequest} onClose={() => { setLoadRequest(undefined); schematic.current?.focus(); }} />}
    {patternRequest && patternRequest.owner === document.interactiveOwner && <DigitalPanel sheet={document} device="pattern"
      focusRequest={patternRequest} onClose={() => { setPatternRequest(undefined); schematic.current?.focus(); }} />}
    {analyzerRequest && analyzerRequest.owner === document.interactiveOwner && <DigitalPanel sheet={document} device="analyzer"
      focusRequest={analyzerRequest} onClose={() => { setAnalyzerRequest(undefined); schematic.current?.focus(); }} />}
    {rfRequest && rfRequest.owner === document.interactiveOwner && <RFPanel sheet={document}
      focusRequest={rfRequest} onClose={() => { setRfRequest(undefined); schematic.current?.focus(); }} />}
    {xyRequest && xyRequest.owner === document.interactiveOwner && <XYPanel sheet={document}
      focusRequest={xyRequest} onClose={() => { setXyRequest(undefined); schematic.current?.focus(); }} />}
    {signalRequest && signalRequest.owner === document.interactiveOwner && <SignalPanel sheet={document}
      focusRequest={signalRequest} onClose={() => { setSignalRequest(undefined); schematic.current?.focus(); }} />}
    {networkRequest && networkRequest.owner === document.interactiveOwner && <NetworkPanel sheet={document}
      focusRequest={networkRequest} onClose={() => { setNetworkRequest(undefined); schematic.current?.focus(); }} />}
    {spectrumRequest && spectrumRequest.owner === document.interactiveOwner && <SpectrumPanel sheet={document}
      focusRequest={spectrumRequest} onClose={() => { setSpectrumRequest(undefined); schematic.current?.focus(); }} />}
    {propertiesDialog && <ComponentPropertiesDialog key={propertiesDialog.session} properties={propertiesDialog} busy={busy} helpAvailable={analysis.helpAvailable} onSubmit={acceptProperties} onCancel={cancelProperties} onHelp={help} />}
    {recovery && !pcb && document.interactiveOwner && <RecoveryDialog entries={recovery} onClose={() => setRecovery(null)}
      onRecover={entry => rulesOperation(async () =>
      {
        const owner = document.interactiveOwner;
        if (!owner) { throw new Error("Wait for the schematic to open."); }
        const result = await bridge.recoverAutosave(entry.id, owner);
        setRecovery(null);
        if (result.type === "board") { openBoard(result.board); }
        else
        {
          // Recovery has already opened a new native tab. Keep it visible
          // even if refreshing the analysis pane fails.
          try { setDocument(await fileAction(async () => result.document)); }
          catch (reason) { setDocument(result.document); setError(String(reason)); }
        }
      })} />}
    {sources.dialog}
    {pcbComponentWizard && <PcbComponentWizard onChanged={() =>
    {
      if (tool.startsWith("library:")) { choose("select"); }
      setSymbolRevision(revision => revision + 1);
    }} onClose={notice =>
    {
      setPcbComponentWizard(false);
      if (notice) { setDocument(current => ({ ...current, notices: [...current.notices, notice] })); }
      schematic.current?.focus();
    }} />}
    {footprintOwner && footprintOwner === componentOwner && document.footprints && <FootprintNameEditor
      key={footprintOwner} rows={document.footprints} busy={busy} helpAvailable={analysis.helpAvailable} onHelp={help}
      renumber={renumber}
      onLocate={ids => schematic.current?.reveal(ids)}
      onClose={() => { setFootprintOwner(undefined); schematic.current?.focus(); }}
      onEdit={async changes =>
      {
        const snapshot = await rulesOperation(() => bridge.editDocument(changes
          ? { type: "footprints", owner: footprintOwner, changes } : { type: "renumber" }));
        setDocument(snapshot); setNetlist("");
      }} />}
    {markerDialog && <MarkerLabelDialog previous={markerDialog.previous} busy={busy} helpAvailable={analysis.helpAvailable}
      onSubmit={acceptMarkerLabel} onCancel={() => setMarkerDialog(null)} onHelp={help} />}
    {wizardOwner && blockDraft && <BlockWizard editing={blockDraft.editing} initialName={blockDraft.name} onPreview={blockDraft.preview}
      onPlace={finishBlock} onCancel={discardWizard} />}
    {wizardOwner && ibisDraft && <IbisDialog key={ibisDraft.token} draft={ibisDraft} inspect={bridge.inspectIbisReceiver}
      place={placeIbis} cancel={discardWizard} />}
    {wizardOwner && macroDraft && <MacroProperties key={macroDraft.token} draft={macroDraft}
      onPreview={bridge.previewMacroProperties} onApply={applyMacroProperties} onCancel={discardWizard} />}
    {wizardOwner && !macroDraft && !blockDraft && !ibisDraft && <MacroWizard onSource={loadMacroSource} onShapes={bridge.macroShapes}
      onPreview={bridge.previewMacro} onFinish={finishMacro} onCancel={discardWizard} />}
    {reconciliation && <ReconciliationDialog initial={reconciliation.initial} name={document.name}
      stale={reconciliation.owner !== componentOwner} busy={busy} run={rulesOperation} onClose={closeReconciliation} />}
    {titleDraft && <TitleBlockDialog key={titleDraft.token} block={titleDraft.block} busy={busy} error={titleError}
      onCommit={commitTitle} onClose={cancelTitle} />}
    {pictureProperties && <PicturePropertiesDialog key={`${pictureProperties.owner}:${pictureProperties.id}`} info={pictureProperties.info}
      busy={busy} onHelp={bridge.helpPictureProperties}
      onSubmit={acceptPictureProperties} onCancel={() => setPictureProperties(null)} />}
    {dialog === "dc" && <DcTransferDialog settings={dcSettings} initialTab={dcTab} sources={analysis.sources} busy={busy} helpAvailable={analysis.helpAvailable} onSubmit={acceptDc} onCancel={() => setDialog(null)} onHelp={help} />}
    {dialog === "transient" && <TransientDialog settings={transientSettings} busy={busy} helpAvailable={analysis.helpAvailable} onSubmit={acceptTransient} onCancel={() => setDialog(null)} onHelp={help} />}
    {dialog === "temperature" && <TemperatureDialog settings={temperatureSettings} busy={busy} helpAvailable={analysis.helpAvailable} onSubmit={acceptTemperature} onCancel={() => setDialog(null)} onHelp={help} />}
    {steadyState && <SteadyStateDialog initial={steadyState} onRun={(settings) => runAnalysis({ type: "steadyState", settings })} onClose={() => { setSteadyState(null); schematic.current?.focus(); }} />}
    {batchSimulation && <BatchSimulationDialog key={batchSimulation.session} info={batchSimulation} busy={busy}
      onSubmit={(settings) => acceptBatch(batchSimulation.session, settings)}
      onCancel={() =>
      {
        const session = batchSimulation.session;
        setBatchSimulation(null); schematic.current?.focus();
        void bridge.cancelBatchSimulation(session).catch((reason) => setError(String(reason)));
      }}
      onHelp={() => { void bridge.helpBatchSimulation().catch((reason) => setError(String(reason))); }} />}
    {noiseAnalysis && <NoiseAnalysisDialog key={noiseAnalysis.session} info={noiseAnalysis} busy={busy}
      onSubmit={(settings) => acceptNoise(noiseAnalysis.session, settings)}
      onCancel={() =>
      {
        const session = noiseAnalysis.session;
        setNoiseAnalysis(null); schematic.current?.focus();
        void bridge.cancelNoiseAnalysis(session).catch((reason) => setError(String(reason)));
      }}
      onHelp={() => { void bridge.helpNoiseAnalysis().catch((reason) => setError(String(reason))); }} />}
    {interactiveOptions && <InteractiveOptionsDialog key={interactiveOptions.session} initial={interactiveOptions}
      onAction={(action) => rulesOperation(() => bridge.interactiveOptionsDialog(action))}
      onClose={() => { setInteractiveOptions(null); schematic.current?.focus(); }} />}
    {converters && <ConvertersDialog key={converters.context.session} initial={converters} onAction={converterAction} onClose={() => { setConverters(null); schematic.current?.focus(); }} />}
    {ltspiceImport && <LtspiceImportDialog key={ltspiceImport.session} initial={ltspiceImport} onAction={importLtspice} onClose={() => { setLtspiceImport(null); schematic.current?.focus(); }} />}
    {componentBar && <ComponentBarEditor key={componentBar.session} initial={componentBar}
      onAction={(action) => rulesOperation(async () =>
      {
        const reply = await bridge.componentBar(action);
        if (reply.type === "saved") { applyComponentLibrary(reply.reload); }
        return reply;
      })}
      onClose={() => { setComponentBar(null); schematic.current?.focus(); }} />}
    {tinaImport && <TinaImportDialog key={tinaImport.session} initial={tinaImport}
      onAction={(action) => rulesOperation(async () =>
      {
        const reply = await bridge.tinaLibraryImport(action);
        if (reply.type === "copied")
        {
          await refreshComponentLibrary().catch((reason) => setError(String(reason)));
        }
        return reply;
      })}
      onClose={() => { setTinaImport(null); schematic.current?.focus(); }} />}
    {dialog === "ac" && <AcTransferDialog loopGainAvailable={analysis.loopGainAvailable !== false} settings={acSettings} busy={busy} helpAvailable={analysis.helpAvailable} onSubmit={acceptAc} onCancel={() => setDialog(null)} onHelp={help} />}
    {(dialog === "network" || dialog === "multisine") && <FrequencyDialog kind={dialog} initial={frequencySettings[frequencyKey]}
      sources={analysis.sources} analyzers={document.parts.filter(part => !part.hidden && part.kind === "NetworkAnalyzer").map(part => part.label)}
      busy={busy} onCancel={() => setDialog(null)} onSubmit={async settings =>
      {
        const error = await runAnalysis({ type: "frequency", settings });
        if (!error) { setFrequencySettings(previous => ({ ...previous, [frequencyKey]: settings })); setDialog(null); }
        return error;
      }} />}
    {dialog === "acTime" && <AcTimeDialog busy={busy} onCancel={() => setDialog(null)} onSubmit={async cycles =>
    {
      const error = await runAnalysis({ type: "acTimeFunction", cycles });
      if (!error) { setDialog(null); }
      return error;
    }} />}
    {(dialog === "acNodal" || dialog === "acTable") && <AcNodalDialog title={dialog === "acTable" ? "Table of AC results" : undefined} frequency={analysis.acNodalFrequency ?? ""} busy={busy} helpAvailable={analysis.helpAvailable} onSubmit={acceptAcNodal} onCancel={() => setDialog(null)} onHelp={help} />}
    {dialog === "imageImport" && componentOwner && <ImageImportDialog key={componentOwner}
      onClose={() => setDialog(null)} onImport={(name, circuit) => rulesOperation(async () =>
      {
        setDocument(await fileAction(() => bridge.importSchematicImage(componentOwner, name, circuit)));
        setDialog(null);
      })} />}
    {designSession && <DesignToolDialog initial={designSession} busy={busy} onApply={applyDesign}
      onClose={() => setDesignSession(null)} />}
    {dialog === "filterDesign" && <FilterDesignDialog draft={filterDesign} onChange={setFilterDesign} busy={busy}
      onClose={() => setDialog(null)} onCreate={spec => createDesign(() => bridge.createFilterSchematic(spec))} />}
    {dialog === "logicDesign" && <LogicDesignDialog draft={logicDesign} onChange={setLogicDesign} busy={busy}
      onClose={() => setDialog(null)} onCreate={input => createDesign(() => bridge.createLogicSchematic(input))} />}
    {dialog === "systemVerilog" && document.interactiveOwner && <SystemVerilogDialog
      key={document.interactiveOwner} initialSource={counterBench} owner={document.interactiveOwner}
      onClose={() => setDialog(null)} onResult={seriesDrawn} />}
    {dialog === "timing" && timingSetup && <DigitalTimingDialog initialEnd={timingSetup.endTime} helpAvailable={analysis.helpAvailable}
      key={timingSetup.owner} owner={timingSetup.owner} debugOwner={hdlDebuggerEnabled ? timingSetup.owner : undefined}
      onClose={() => setDialog(null)} onResult={seriesDrawn} />}
    {dialog === "series" && <FourierSeriesDialog source={seriesSource} helpAvailable={analysis.helpAvailable} onHelp={bridge.openHelp} onClose={() => setDialog(null)} onDraw={seriesDrawn} />}
    {dialog === "spectrum" && <FrequencySpectrumDialog helpAvailable={analysis.helpAvailable} onHelp={bridge.openHelp} onClose={() => setDialog(null)} onResult={seriesDrawn} />}
    {rulesVisible && rulesReport && <ElectricalRulesWindow report={rulesReport} busy={busy} helpAvailable={analysis.helpAvailable}
      onRecheck={recheckRules} onOptions={changeRules} onSelect={selectRules} onFocusSheet={() => schematic.current?.focus()}
      onHelp={bridge.rulesHelp} onClose={closeRules} />}
    <InterpreterWindow visible={interpreterVisible} activation={interpreterActivation} document={document} analysis={analysis}
      onApplyValues={snapshot => { setDocument(snapshot); setNetlist(""); }}
      generated={generatedProgram} onDraw={showAnalysisCurves}
      helpAvailable={analysis.helpAvailable} onClose={() => { setInterpreterVisible(false); schematic.current?.focus(); }} />
    <EquationEditorWindow visible={equationVisible} activation={equationActivation} resultAvailable={available} result={equationResult}
      onProgram={showInterpreter}
      onHelp={bridge.native ? bridge.helpEquationEditor : undefined}
      onOpenFile={bridge.native ? bridge.openEquationDocument : undefined}
      onSaveFile={bridge.native ? bridge.saveEquationDocument : undefined}
      onReadResult={bridge.currentSymbolicExpression} onFocusSheet={() => schematic.current?.focus()}
      onClose={() => { setEquationVisible(false); schematic.current?.focus(); }} />
    {resultsWindow && <ResultsWindow run={analysis.result} pages={resultPages} onResult={seriesDrawn} onProjectChange={refreshProject} onPageAction={changeResultPage} session={analysis.result ? presentationSession(analysis.result) : emptySession.current} helpAvailable={analysis.helpAvailable} onHelp={bridge.openHelp} onClose={() => setResultsWindow(false)} />}
    {aboutVisible && <AboutDialog onClose={() => setAboutVisible(false)} />}
    {materialsReport && <MaterialsDialog key={materialsReport.session} initial={materialsReport} onClose={() => { setMaterialsReport(null); schematic.current?.focus(); }} />}
    {finderInfo && <FindComponentDialog key={finderInfo.session} initial={finderInfo} onInsert={acceptFinder} onClose={() => { setFinderInfo(null); schematic.current?.focus(); }} />}
    {pageSetupVisible && pageInfo && <PageSetupDialog initial={pageInfo} initialUnit={measurementUnit} onChange={setPageInfo} onClose={() => { setPageSetupVisible(false); schematic.current?.focus(); }} />}
    {printPreview && <PrintPreviewDialog key={printPreview.session} initial={printPreview} display={display} automatic={automaticPrint} onClose={() => { setPrintPreview(null); schematic.current?.focus(); }} />}
    {partsDialog && <PartsLibrary parts={document.parts} {...partsDialog} draft={tsmEditable}
      onClose={() => setPartsDialog(undefined)} onPlace={chooseLibraryPart} />}
    {proteus && <Proteus key={proteus.session} report={proteus} onClose={() =>
    {
      void bridge.closeProteus(proteus.session).catch(reason => setError(String(reason)));
      setProteus(null); schematic.current?.focus();
    }} onConvert={(logicOnly, dcSources, wipers) => rulesOperation(async () =>
    {
      const converted = await bridge.convertProteus(proteus.session, logicOnly, dcSources, wipers);
      setProteus(null);
      setDocument(await fileAction(async () => converted));
    })} />}
    {multisim && <MultisimLive key={multisim.session} report={multisim} onClose={() =>
    {
      void bridge.closeMultisimLive(multisim.session).catch(reason => setError(String(reason)));
      setMultisim(null); schematic.current?.focus();
    }} />}
    {netLabel && netLabel.owner === componentOwner && document.format === "tsm" && document.access === "edit" &&
      <NetLabelDialog sheet={document} target={netLabel.target} busy={busy}
        onClose={() => setNetLabel(undefined)} onApply={applyNetLabel} />}
    {tinaExport && <Dialog title="Export TINA circuit" busy={busy} error={tinaExport.error} showHelp={false} helpAvailable={false}
      onSubmit={() => void exportTinaCircuit()} onCancel={() => setTinaExport(undefined)}>
      <p>Save a new TINA circuit (.tsc) file. The original circuit stays unchanged.</p>
      {document.format === "tsm" && <>
        <p>Draft export supports resistors, capacitors, inductors, voltage and current sources, ground and voltmeters. TIARA refuses unsupported components.</p>
        <p>TIARA routes virtual labels as wires and may reroute wire endpoints. Pin spans can change. TINA grounds have no labels, so TIARA omits generated ground labels.</p>
      </>}
      <p>TIARA refuses the export if the electrical connections would change.</p>
    </Dialog>}
    {spiceExport && <SpiceExportDialog key={spiceExport.session} initial={spiceExport} onClose={() => { setSpiceExport(null); schematic.current?.focus(); }} />}
    {drawingPreferences && <DrawingPreferencesDialog key={drawingPreferences.session} initial={drawingPreferences} onClose={() => { setDrawingPreferences(null); schematic.current?.focus(); }} />}
    {editorOptions && <EditorOptionsDialog initial={editorOptions} helpAvailable={analysis.helpAvailable} onClose={() => { setEditorOptions(null); schematic.current?.focus(); }} />}
    {duplicateWireIds.length > 0 && <Dialog title="Duplicate Wire IDs" busy={false} error="" showHelp={false} helpAvailable={false}
      onSubmit={() => answerWireIdQuestion(true)} submitLabel="Rename Duplicates"
      onCancel={() => { setTool("select"); requestAnimationFrame(() => schematic.current?.focus()); }}
      actions={<button type="button" onClick={() => answerWireIdQuestion(false)}>Keep IDs</button>}>
      <p>These wire IDs already exist in the destination. Rename them in the pasted selection?</p>
      <p style={{ overflowWrap: "anywhere", maxHeight: "10em", overflowY: "auto" }}>{duplicateWireIds.join(", ")}</p>
    </Dialog>}
    {analysisParameters && <AnalysisParametersDialog key={analysisParameters.session} initial={analysisParameters} onClose={(snapshot) =>
    {
      if (snapshot) { setDocument(snapshot); }
      setAnalysisParameters(null);
      schematic.current?.focus();
    }} />}
    {analysisMode && <AnalysisModeDialog key={analysisMode.session} initial={analysisMode}
      onAction={(action) => rulesOperation(() => bridge.analysisModeDialog(action))} onHelp={bridge.helpAnalysisMode}
      onClose={() => closeAnalysisMode(analysisMode.session)} />}
    {analysisOptions && <AnalysisOptionsDialog key={analysisOptions.session} initial={analysisOptions} onAction={analysisOptionsAction}
      onFolder={bridge.selectAnalysisFolder}
      onHelp={bridge.helpAnalysisOptions} onClose={() => closeAnalysisOptions(analysisOptions.session)} />}
    {globalParameters && <GlobalParametersDialog key={globalParameters.session} initial={globalParameters} at={cursor} onAction={globalParameterAction} onClose={() => { setGlobalParameters(null); schematic.current?.focus(); }} />}
    {translation && translation.owner === document.interactiveOwner && <XmlTranslationDialog preview={translation}
      target={document.name} busy={busy} onFinish={finishTranslation} />}
    {spiceCommands && <SpiceCommandEditor key={spiceCommands.session} initial={spiceCommands}
      onAction={spiceCommandAction} onClose={() => { setSpiceCommands(null); schematic.current?.focus(); }} />}
    {textInsertion && <TextDialog key={textInsertion.session} initial={textInsertion} onAction={textInsertionAction}
      onPreview={bridge.previewInsertText}
      onHelp={bridge.helpInsertText}
      onCopy={bridge.copyInsertText}
      onPaste={bridge.pasteInsertText}
      onOpen={bridge.openTextEquation}
      onSelectSaveAs={bridge.selectTextSaveAs}
      onWriteEquation={bridge.writeTextEquation}
      onClose={(accepted) => { setTextInsertion(null); setTool(accepted && !textInsertion.existing ? "note:Text" : "select"); schematic.current?.focus(); }} />}
    {acOptimization && <AcOptimizationDialog key={acOptimization.session} initial={acOptimization} busy={busy} onSubmit={acceptAcOptimization} onCancel={cancelAcOptimization} />}
    {temperatureOptimization && <TemperatureOptimizationDialog key={temperatureOptimization.session} initial={temperatureOptimization}
      onClose={(report) =>
      {
        if (schematic.current?.documentId !== temperatureOptimization.documentId) { return; }
        if (report) { setOutput(report); setOutputTab("Output"); setResults(true); }
        setTemperatureOptimization(null);
        schematic.current?.focus();
      }} />}
    {analysisRunId && <AnalysisProgress key={analysisRunId} runId={analysisRunId} />}
    {fpgaFiles && <FpgaSaved files={fpgaFiles} onDismiss={() => setFpgaFiles(undefined)} />}
    {placementConflict(error) ? <PlacementToast message={error} dismiss={() => setError("")} /> :
      (error || document.notices.length > 0) && <div className="notice" role={error ? "alert" : "status"}><span>{error || document.notices.join(" ")}</span><button aria-label="Dismiss message" onClick={() => { setError(""); setDocument((current) => ({ ...current, notices: [] })); }}>×</button></div>}
    <footer className="status-bar"><span className="status-dot" /><span role="status">{busy ? progress : bridge.native ? interactiveMessage || libraryMessage || "Ready" : "Read-only preview"}</span><span className="status-separator" /><span>{probePage && tableVisible ? "Table locator (Esc to exit)" : toolName(tool) ?? (tool === "placeMacro" ? (pendingMacro?.block ? "Place block " : "Place macro ") + pendingMacro?.preview.part.value : tool === "select" ? "Select" : tool === "pan" ? "Pan" : `Place ${tool.startsWith("library:") || tool.startsWith("model:") || tool.startsWith("component:") ? modelName : palette.find((item) => item.kind === tool)?.name}`)}</span>
      {testcard.active && <output aria-label="Active testcard" title={testcard.active.name}
        className="active-testcard">Testcard · {testcard.active.name}</output>}
      <span className="toolbar-spacer" />
      <button className="schematic-lock" aria-label="Lock Schematic Editor" disabled={lockDisabled}
        aria-pressed={schematicLocked ?? true} onClick={toggleSchematicLock}
        title={schematicLocked === false ? "Keep the schematic behind floating tools" : "Allow the schematic to come in front of floating tools"}>
        <Icon name={schematicLocked === false ? "unlocked" : "locked"} />
      </button>
      <span>Grid 1</span><span className="status-separator" /><span className="coordinates">X {cursor.x} &nbsp; Y {cursor.y}</span>
      <span className="sheet-position" title="Sheet position before print scaling">X {length.grid(cursor.x)} &nbsp; Y {length.grid(cursor.y)} {length.suffix}</span>
      <span className="status-separator" /><span>TIARA draft</span></footer>
  </div></DeviceProvider></InstrumentProvider>;
}
