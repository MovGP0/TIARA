export type NetlistModalKind = "options" | "mode" | "printerSetup" | "print";
export type NetlistPrintRequest = NetlistPrinterSetupRequest;
export interface NetlistPrinterSetupRequest { session: string; revision: number; generation: number; request: string }
export interface NetlistModalRequest { kind: NetlistModalKind; request: string; generation: number }
/** UTF-8 byte offsets in the associated backend source. */
export interface NetlistSelection { start: number; end: number }
export interface NetlistSelectionSource { text: string; generation: number; selection: NetlistSelection }
export interface NetlistFindOptions { query: string; direction: "forward" | "backward"; caseSensitive: boolean; wholeWord: boolean }
export interface NetlistReplaceOptions { query: string; replacement: string; caseSensitive: boolean; wholeWord: boolean }
export interface NetlistFindInfo { open: boolean; replaceOpen: boolean; againEnabled: boolean; options: NetlistFindOptions; replaceOptions: NetlistReplaceOptions; outcome: "found" | "notFound" | "replaced" | null; replacementCount: number | null }

export interface FrequencyResponse { columns: string[]; rows: number[][]; plots: import("../analysis").AnalysisPlot[] }
export type AcTransferReply = { type: "acSettings" } | { type: "acResults"; voltage: FrequencyResponse; current?: FrequencyResponse };
export type TransientReply = { type: "transientSettings" } | { type: "transientResults"; columns: string[]; rows: number[][]; omitted?: number[] };
export interface NoiseReply
{
  type: "noiseResults";
  probe: string;
  source: string;
  columns: string[];
  rows: [number, number, number | null, number, number, ...number[]][];
}
export type TemperatureReply = { type: "temperatureSettings" } | { type: "temperatureResults"; columns: string[]; rows: number[][] };
export type AnalysisRequest =
  | { family: "harmonic"; settings: import("./HarmonicAnalysis").HarmonicSettings }
  | { family: "periodic"; settings: import("./PeriodicAnalysis").PeriodicSettings }
  | { family: "symbolic"; settings: import("./SymbolicAnalysis").SymbolicSettings }
  | { family: "digital"; settings: import("./DigitalAnalysis").DigitalSettings };

export type AnalysisReply =
  | { type: "harmonic"; data: import("./HarmonicAnalysis").HarmonicReport }
  | { type: "periodic"; data: import("./PeriodicAnalysis").PeriodicReport }
  | { type: "symbolic"; data: import("./SymbolicAnalysis").SymbolicReport }
  | { type: "digital"; data: import("./DigitalAnalysis").DigitalReport };

export type TransferReply = AnalysisReply | TemperatureReply | NoiseReply | TransientReply | AcTransferReply | { type: "settings"; sources: string[] } | { type: "results"; columns: string[]; rows: number[][] };
export interface NetlistVoltage { node: string; volts: number; phaseDegrees?: number }
export interface AcFrequency { input: string; hertz: number }
export interface NetlistEditorInfo
{
  session: string;
  revision: number;
  text: string;
  fileName: string;
  modified: boolean;
  readOnly: boolean;
  canUndo: boolean;
  pasteAvailable: boolean | null;
  selection: NetlistSelection;
  selectionMode: "normal" | "line" | "column";
  pendingAction: "close" | "new" | "open" | null;
  openReady: boolean;
  generation: number;
  fileOutcome: "saved" | "opened" | "cancelled" | "failed" | null;
  fileError: string | null;
  compilation?: { findings?: ErcFinding[]; success: boolean; message: string; voltages?: NetlistVoltage[]; ac?: AcFrequency; transfer?: TransferReply } | null;
  search: NetlistFindInfo;
  optionsRequest: string | null;
  parameters?: import("../analysis-parameters/types").AnalysisParametersInfo;
  modalRequest: NetlistModalRequest | null;
  helpAvailable: boolean;
  printerSetupAvailable?: boolean;
  printAvailable?: boolean;
  warningsVisible: boolean;
}
export type NetlistEditorCommand = { type: "analyze"; text: string; generation: number; request: AnalysisRequest }
  | { type: "text"; text: string; selection?: NetlistSelection } | { type: "transient"; text: string; generation: number; settings?: import("../analysis").TransientSettings } | { type: "acTransfer"; text: string; generation: number; settings?: import("../analysis").AcTransferSettings } | { type: "temperature"; text: string; generation: number; settings?: import("../analysis").TemperatureSettings } | { type: "dcTransfer"; text: string; generation: number; settings?: import("../analysis").DcTransferSettings } | { type: "acNodalVoltages"; text: string; generation: number; frequency: string } | { type: "selectAll" | "compile" | "erc" | "noise" | "dcNodalVoltages"; text: string; generation: number } | { type: "find"; source: NetlistSelectionSource; options: NetlistFindOptions } | { type: "findReplacement"; source: NetlistSelectionSource; options: NetlistReplaceOptions } | { type: "replace"; source: NetlistSelectionSource; options: NetlistReplaceOptions; mode: "one" | "all" } | { type: "cut" | "copy" | "paste" | "delete" | "beginParameters" | "searchAgain"; source: NetlistSelectionSource } | { type: "requestClose" | "cancelQuestion" | "discardQuestion" | "saveAs" | "save" | "new" | "openFile" | "readOpen" | "undo" | "openFind" | "openReplace" | "closeFind" | "beginOptions" | "beginMode" | "beginPrinterSetup" | "beginPrint" | "help" | "toggleWarnings" };
export type NetlistEditorAction = { type: "open" } | { type: "finishParameters"; session: string; revision: number; generation: number; request: string; action: import("../analysis-parameters/types").AnalysisParameterAction } | { type: "finishOptions"; session: string; revision: number; request: string } | { type: "finishModal"; session: string; revision: number; generation: number; kind: NetlistModalKind; request: string } | { type: "clipboardStatus"; session: string; revision: number } | { type: "change"; session: string; revision: number; command: NetlistEditorCommand };

export interface ErcFinding {
  severity: "error" | "warning";
  message: string;
  targets: NetlistSelection[];
}
