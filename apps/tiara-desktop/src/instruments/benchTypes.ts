import type { Analyzer, Pattern } from "./digitalTypes";

export interface Panels { pattern: Pattern; analyzer: Analyzer }
export type BenchDevice = keyof Panels;
export type Snapshot = Panels[BenchDevice];
export type BenchControl = "run" | "stop" | "single" | "reset" | { settings: Snapshot["settings"] };

export const addCommand = { pattern: "addPattern", analyzer: "addAnalyzer" } as const;

export interface BenchBinding
{
  device: BenchDevice;
  initial: Snapshot["settings"];
  circuit: string;
}

export function running(panel: Snapshot)
{
  return "running" in panel ? panel.running : panel.mode === "run";
}

export function needsAcquisition(panel: Snapshot)
{
  return "capture" in panel && panel.mode !== "stop";
}
