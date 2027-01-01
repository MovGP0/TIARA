import { scope_spectrum, scope_filtered, scope_peaks } from "../wasm.ts";

export const windows = ["Rectangular", "Blackman-Harris", "Hanning", "Hamming", "Flat top", "Triangular"] as const;
export type WindowName = typeof windows[number];

export const filters = ["Low-pass", "High-pass", "Band-pass", "Band-stop"] as const;
export type Filter = typeof filters[number];

export interface PeakSettings
{
  count: number;
  threshold: number;
  excursion: number;
  order: "amplitude" | "frequency";
}

export function spectrum(data: number[], dt: number, window: WindowName)
{
  return scope_spectrum(Float64Array.from(data), dt, window) as { amplitudes: number[]; spacing: number };
}

export function filtered(data: number[], dt: number, kind: Filter, low: number, high: number)
{
  return Array.from(scope_filtered(Float64Array.from(data), dt, kind, low, high));
}

export function findPeaks(bins: number[], { count, threshold, excursion, order }: PeakSettings)
{
  return Array.from(scope_peaks(Float64Array.from(bins), count, threshold, excursion, order === "frequency"));
}
