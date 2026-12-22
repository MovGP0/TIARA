import type { Analyzer, Pattern } from "./digitalTypes";
import type { RFSource } from "./rfTypes";

export interface Panels { pattern: Pattern; analyzer: Analyzer; rf: RFSource }
export type BenchDevice = keyof Panels;
export type Snapshot = Panels[BenchDevice];
export type BenchKey = "run" | "stop" | "single" | "reset" | "sync" | { output: boolean };
export type BenchControl = BenchKey | { settings: Snapshot["settings"] };

export const addCommand = { pattern: "addPattern", analyzer: "addAnalyzer", rf: "addRf" } as const;

export interface BenchBinding
{
  device: BenchDevice;
  initial: Snapshot["settings"];
  circuit: string;
}

export function running(panel: Snapshot)
{
  if ("enabled" in panel) { return panel.enabled; }
  return "running" in panel ? panel.running : panel.mode === "run";
}

export function needsAcquisition(panel: Snapshot)
{
  return "capture" in panel && panel.mode !== "stop";
}
