import type { Pattern } from "./digitalTypes";

export interface Panels { pattern: Pattern }
export type BenchDevice = keyof Panels;
export type Snapshot = Panels[BenchDevice];
export type BenchControl = "run" | "stop" | "reset" | { settings: Snapshot["settings"] };

export const addCommand = { pattern: "addPattern" } as const;

export interface BenchBinding
{
  device: BenchDevice;
  initial: Snapshot["settings"];
  circuit: string;
}

export function running(panel: Snapshot)
{
  return panel.running;
}
