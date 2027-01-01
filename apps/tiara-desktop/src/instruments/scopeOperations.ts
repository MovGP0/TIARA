import { filters, type PeakSettings, type WindowName } from "./scopeSpectrum.ts";

export const binary = ["A + B", "A − B", "A × B", "A ÷ B", "AND", "OR", "XOR"] as const;
export const logic = ["AND", "OR", "XOR", "NOT"] as const;
export const operations = ["Copy", ...binary, "NOT", "Absolute", "√A", "ln", "log10", "exp", "10^A",
  "AX + B", "Integral", "Derivative", ...filters, "FFT"] as const;
export type Operation = typeof operations[number];
export interface OperationSettings
{
  operation: Operation;
  other: number;
  a: number;
  b: number;
  low: number;
  high: number;
  integralOffset: number;
  smoothing: number;
  thresholdA: number;
  thresholdB: number;
  peaks: PeakSettings;
  window: WindowName;
  log: boolean;
  start: number;
  stop: number;
}
