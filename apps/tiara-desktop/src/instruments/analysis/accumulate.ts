import { ScopeHistogram, ScopeMask, ScopeStatistics, scope_envelope } from "../../wasm.ts";
import type { Signal, Summary } from "./measurements.ts";

export interface Statistics {
  readonly result?: Summary & { count: number };
  reset(skip?: number): void;
  push(stamp: number, value: number | undefined, limit: number): void;
}
export const Statistics: new () => Statistics = ScopeStatistics;

export interface Area {
  source: number;
  direction: "horizontal" | "vertical";
  left: number;
  right: number;
  low: number;
  high: number;
  bins: number;
}

export interface Histogram {
  readonly bins: number[];
  readonly width: number;
  readonly start: number;
  readonly count: number;
  readonly peak: number;
  readonly mean: number;
  readonly min: number;
  readonly max: number;
  readonly area: Area;
  readonly deviation: number;
  push(stamp: number, signal?: Signal): void;
}
export const Histogram = ScopeHistogram as unknown as new (area: Area, skip?: number) => Histogram;

interface Band { low: number[]; high: number[] }
export const envelope: (values: number[], radius: number, margin: number) => Band = scope_envelope;

export interface Mask {
  readonly source: number;
  readonly band: Band;
  readonly reference: Signal;
  running: boolean;
  readonly passed: number;
  readonly failed: number;
  readonly failure?: Signal;
  readonly lastResult?: "Pass" | "Fail" | "No matching trace";
  reset(stamp: number): void;
  push(stamp: number, signal: Signal | undefined, stop: boolean): boolean;
}
export const Mask = ScopeMask as unknown as new (
  source: number, signal: Signal, seconds: number, margin: number, stamp: number,
) => Mask;
