import type { PlotPen } from "./analysis-results/presentation";
import type { AxisFont, AxisFormatting } from "./analysis-results/axes";
import type { NoiseDiagram } from "./noise-analysis/types";

export type AcBaseFunction = "sine" | "cosine";
export interface PhasorVector
{
  name: string; unit: string; real: number; imaginary: number; amplitude: number; phase: number | null;
}
export interface PhasorDiagram
{
  frequency: number; basis: AcBaseFunction; vectors: PhasorVector[];
}

export interface SweepSettings { start: string; end: string; points: string; input: string; sweepType: "linear" | "logarithmic" }
export interface DcTransferSettings { main: SweepSettings; nested: SweepSettings; hysteresis: boolean; fineDc: boolean }
export interface TransientSettings
{
  startDisplay: string; endDisplay: string; maxStep?: string;
  startingPoint: "calculateOperatingPoint" | "useInitialConditions" | "zeroInitialValues";
  drawExcitation: boolean; useSwitchModel: boolean;
  integration?: { method: "trapezoidal" | "gear"; order: number };
}
export interface TemperatureSettings { start: string; end: string; points: string }
export type AcDiagram = "amplitude" | "phase" | "bode" | "nyquist" | "groupDelay";
export interface AcTransferSettings
{
  startFrequency: string; endFrequency: string; points: string;
  sweepType: "linear" | "logarithmic"; diagrams: AcDiagram[]; loopGainOnly: boolean;
}
type SpeakerChannel = "mono" | "left" | "right";

export interface PlotAxesData
{
  xLabel: string; yLabel: string; logarithmic: boolean; logarithmicY?: boolean; decibelsY?: boolean;
  xRange?: [number, number] | null; yRange?: [number, number] | null;
  xFormatting?: AxisFormatting; yFormatting?: AxisFormatting;
  xAxis?: number; yAxis?: number;
  xSuffix?: string; ySuffix?: string;
}
export interface DiagramView
{
  showAxes: boolean;
  showGrid: boolean;
  adjust: [boolean, boolean];
}
export type SavedFigure = import("./analysis-results/phasorGeometry").PhasorDrawing & {
  objectIndex: number; anchor?: number;
};
export interface AnalysisPlot extends PlotAxesData
{
  smith?: boolean;
  /** Bounds reached by horizontal cursor alignment in this view only. */
  shiftLimits?: Record<number, [number, number]>;
  /** TDR coordinate system. Different axis pairs can share the same graph. */
  nativeGroup?: number;
  gridAxes?: [number, number][];
  title: string; harmonicStems?: boolean; transientTime?: boolean; frequencyTicks?: boolean;
  savedView?: DiagramView;
  savedFigures?: SavedFigure[];
  savedHidden?: number[];
  savedText?: import("./analysis-results/resultText").ResultTextAnnotation[];
  savedRows?: (PlotAxesData & { indexes: number[] })[];
  digital?: DigitalLane[];
  curves: { markers?: import("./analysis-results/presentation").Markers; shiftEnabled?: boolean; displayShift?: number; name: string; points: ([number, number] | null)[]; pen?: PlotPen;
    /** Native AC magnitude samples before the saved Y display mode was applied. */
    amplitudePoints?: ([number, number] | null)[];
    speakerAudio?: { channel: SpeakerChannel; sampleRate: number } }[];
}
export interface DigitalEvent { time: number; value: string }
export interface DigitalLane
{
  bus?: import("./analysis-results/digitalBus").DigitalBus;
  name: string; members: string[]; events: DigitalEvent[]; pen?: PlotPen; captionFont?: AxisFont;
  yAxis?: number; yFormatting?: AxisFormatting; caption?: string; unitSuffix?: string;
  sourceName?: string; sharedAxis?: boolean;
}
export interface AnalysisSettings
{
  dcTransfer: DcTransferSettings;
  transient: TransientSettings;
  acTransfer: AcTransferSettings;
  temperature: TemperatureSettings;
}
export type AnalysisRequest = { type: "frequency"; settings: import("./ac-nodal-analysis/FrequencyDialog").FrequencySettings } | { type: "operatingPoint" | "repeat" | "acPhasor" | "dcTable" } | { type: "dcTransfer"; settings: DcTransferSettings } | { type: "transient"; settings: TransientSettings } | { type: "acTransfer"; settings: AcTransferSettings } | { type: "acNodal" | "acTable"; frequency: string } | { type: "acTimeFunction"; cycles: number } | { type: "temperature"; settings: TemperatureSettings } | { type: "steadyState"; settings: import("./steady-state-analysis/types").SteadyStateDraft };
export type ResultCell = number | "+∞" | "−∞" | "Undefined";
type ResultRow = number[] | [number, ...ResultCell[]];
export interface CurveDefinition { name: string; expression: string; xExpression?: string }
export interface PostProcessor
{
  definitions: CurveDefinition[];
  sourceColumns: number;
  errors: string[];
  trajectory?: boolean;
  acSignals?: { name: string; unit: string; complex: boolean }[];
}
export type NodalCategory = "node" | "voltage" | "current" | "output";
export interface NodalRow
{
  category: NodalCategory;
  name: string;
  positive: string;
  negative: string;
  value: number;
  unit: "V" | "A";
  phase?: number;
  part?: number;
  wires: number[];
  pins: import("./types").Point[];
}

export interface NodalTable { frequency?: number; basis?: AcBaseFunction; rows: NodalRow[] }
export interface AnalysisRun { id?: string; nodalTable?: NodalTable; postProcessor?: PostProcessor; curveGroups?: number[][]; outputGroups?: number[][]; sampleRevision?: string; curveWidth?: number; title: string; engine: string; summary: string; table: { columns: string[]; rows: ResultRow[] }; plots?: AnalysisPlot[]; phasorDiagram?: PhasorDiagram; fourierSeries?: { xLabel: string }; noiseAnalysis?: { diagram: NoiseDiagram }; archive?: { plots: AnalysisPlot[]; figureRevision?: number }; domain?: "point" | "sweep" | "time" | "frequency" | "archive" | "smith"; speakerAudio?: { sampleRate: number; curves: { column: number; channel: SpeakerChannel }[] } }
export interface ResultPageInfo { id: string; name: string; title: string; summary: string }
export type ResultPageAction = { type: "activate" | "delete"; id: string } | { type: "rename"; name: string } | { type: "clear" };
type NativeSetupStatus<T> = { type: "ready"; settings: T } | { type: "unavailable"; message: string };
export type NativeTransientStatus = NativeSetupStatus<TransientSettings>;
export interface AnalysisStatus { loopGainAvailable?: boolean; sources: string[]; canRepeat: boolean; repeatSymbolic?: import("./symbolic-analysis/types").SymbolicResponse; repeatSeries?: { source: { pageId: string; curve: number } | null } | null; repeatSpectrum?: boolean; repeatNoise?: boolean; repeatTiming?: boolean; result: AnalysisRun | null; pages?: ResultPageInfo[]; helpAvailable: boolean; settings?: AnalysisSettings; nativeTransient?: NativeTransientStatus; nativeAcTransfer?: NativeSetupStatus<AcTransferSettings>; acNodalFrequency?: string }
const sweep: SweepSettings = { start: "0", end: "5", points: "100", input: "", sweepType: "linear" };
export const defaultDc: DcTransferSettings = { main: { ...sweep }, nested: { ...sweep }, hysteresis: false, fineDc: false };
export const defaultTransient: TransientSettings = { startDisplay: "0", endDisplay: "1u", startingPoint: "calculateOperatingPoint", drawExcitation: true, useSwitchModel: false };
export const defaultAc: AcTransferSettings = { startFrequency: "10", endFrequency: "1meg", points: "100", sweepType: "logarithmic", diagrams: ["bode"], loopGainOnly: false };
export const defaultTemperature: TemperatureSettings = { start: "27", end: "100", points: "10" };
export const emptyAnalysis: AnalysisStatus = { sources: [], canRepeat: false, result: null, pages: [], helpAvailable: false };

export function runText(run: AnalysisRun): string
{
  if (run.archive || run.table.rows.length > 1) { return `${run.title}\n${run.engine} · ${run.summary}\n\nUse Curves or Table to inspect the result.`; }
  return `${run.title}\n${run.engine} · ${run.summary}\n\n${run.table.rows.map((row) => row.map((value, index) => `${run.table.columns[index]}  ${typeof value === "number" ? value.toFixed(6) : value}`).join("\n")).join("\n")}`;
}
