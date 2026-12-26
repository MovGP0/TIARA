import type { Analyzer, Pattern } from "./digitalTypes";
import type { RFSource } from "./rfTypes";
import type { Spectrum, PeakLimits, SpectrumMask, SpectrumMeasure } from "./spectrumTypes";
import type { XY } from "./xyTypes";
import type { Signal } from "./signalTypes";
import type { Network } from "./networkTypes";

export interface Panels
{
  pattern: Pattern;
  analyzer: Analyzer;
  rf: RFSource;
  spectrum: Spectrum;
  network: Network;
  signal: Signal;
  xy: XY;
}
export type BenchDevice = keyof Panels;
export type Snapshot = Panels[BenchDevice];
export type BenchKey = "run" | "stop" | "single" | "reset" | "sync" | "calibrate" | "sweep" | "clear"
  | { inspect: import("./signalTypes").SignalInspect }
  | import("./networkTypes").NetworkControl
  | { lfOutput: boolean } | { scan: import("./rfTypes").RFScanEvent }
  | { event: import("./rfTypes").RFEvent }
  | { trigger: { source: "manual" | "external"; seconds: number } }
  | "storeReference" | { normalize: boolean } | { selectPair: number } | { limits: PeakLimits } | { search: "left" | "right" | "next" }
  | { mask: SpectrumMask } | "clearStatistics" | { measure: SpectrumMeasure }
  | { zeroSpan: import("./spectrumTypes").ZeroSpan | null }
  | { output: boolean } | { pause: boolean };
export type BenchControl = BenchKey | { settings: Snapshot["settings"] };

export const addCommand = {
  pattern: "addPattern", analyzer: "addAnalyzer", rf: "addRf", spectrum: "addSpectrum",
  network: "addNetwork", signal: "addSignal", xy: "addXy",
} as const;

export interface BenchBinding
{
  device: BenchDevice;
  initial: Snapshot["settings"];
  circuit: string;
}

export function running(panel: Snapshot)
{
  if ("enabled" in panel) { return panel.enabled; }
  return "running" in panel ? panel.running : "mode" in panel && panel.mode === "run";
}

export function needsAcquisition(panel: Snapshot)
{
  if ("paused" in panel) { return !panel.paused; }
  return "mode" in panel && panel.mode !== "stop";
}
