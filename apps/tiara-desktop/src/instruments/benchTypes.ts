import type { Analyzer, Pattern } from "./digitalTypes";
import type { RFSource } from "./rfTypes";
import type { Spectrum } from "./spectrumTypes";
import type { Signal } from "./signalTypes";
import type { Network } from "./networkTypes";

export interface Panels { pattern: Pattern; analyzer: Analyzer; rf: RFSource; spectrum: Spectrum; network: Network; signal: Signal }
export type BenchDevice = keyof Panels;
export type Snapshot = Panels[BenchDevice];
export type BenchKey = "run" | "stop" | "single" | "reset" | "sync" | "calibrate" | "sweep" | { output: boolean };
export type BenchControl = BenchKey | { settings: Snapshot["settings"] };

export const addCommand = {
  pattern: "addPattern", analyzer: "addAnalyzer", rf: "addRf", spectrum: "addSpectrum",
  signal: "addSignal",
  network: "addNetwork",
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
  return "mode" in panel && panel.mode !== "stop";
}
