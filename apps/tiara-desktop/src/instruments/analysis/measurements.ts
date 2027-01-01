import {
  scope_compare, scope_crosses, scope_crossings, scope_measure, scope_ordered, scope_position,
  scope_quantity_unit, scope_region, scope_sample, scope_summary, scope_time,
} from "../../wasm.ts";

/** Values are engineering units, positions are fractional sample indices. */
export interface Signal
{
  values: number[];
  step: number;
  times?: number[]; // explicit relative times in roll mode
  zero: number; // sample at trigger (or centre for free run)
  unit: string;
}

export type Edge = "rising" | "falling";
export interface Thresholds
{
  percent: boolean;
  lower: number;
  middle: number;
  upper: number;
  method: "auto" | "extrema" | "manual";
  top: number;
  base: number;
}
export const defaults: Thresholds = {
  percent: true, lower: 10, middle: 50, upper: 90, method: "auto", top: 1, base: 0,
};

export const ordered: (settings: Thresholds) => boolean = scope_ordered;

export const names = {
  period: "Period", frequency: "Frequency", rise: "Rise time", fall: "Fall time",
  posWidth: "+ Width", negWidth: "− Width", posDuty: "+ Duty", negDuty: "− Duty",
  rising: "Rising edges", falling: "Falling edges", posCount: "+ Pulses", negCount: "− Pulses",
  timeMax: "Time of max", timeMin: "Time of min", riseSlew: "+ Slew", fallSlew: "− Slew",
  top: "Top", base: "Base", amplitude: "Amplitude", upper: "Upper level", middle: "Middle level",
  lower: "Lower level", overshoot: "Overshoot", preshoot: "Preshoot",
  max: "Maximum", min: "Minimum", peak: "Peak-to-peak", mean: "Mean", rms: "RMS",
  ac: "AC RMS", cycle: "Cycle RMS", delay: "Delay", phase: "Phase",
};
export type Quantity = keyof typeof names;
export type Values = Partial<Record<Quantity, number>>;

export interface Summary {
  min: number;
  max: number;
  mean: number;
  rms: number;
  ac: number;
}

interface Transition { edge: Edge; at: number; span: number }
export type Analysis = {
  values: Values;
  rising: Transition[];
  falling: Transition[];
  signal: Signal;
} | undefined;

export const unit: (key: Quantity, source: string) => string = scope_quantity_unit;
export const sample: (values: number[], index: number) => number | undefined = scope_sample;
export const position: (signal: Signal, seconds: number) => number = scope_position;
export const crosses: (a: number, b: number, level: number, edge: Edge) => boolean = scope_crosses;
export const crossings: (values: number[], level: number, edge: Edge) => number[] = scope_crossings;
export const summary: (data: number[]) => Summary | undefined = scope_summary;
export const time = (signal: Signal, index: number) => scope_time(signal, index)!;

export function region(signal: Signal | undefined, zoom?: [number, number]): Signal | undefined
{
  return scope_region(signal, zoom);
}

export function measure(signal: Signal | undefined, levels = defaults): Analysis
{
  return scope_measure(signal, levels);
}

function first(analysis: Analysis, edge: Edge)
{
  const transition = analysis?.[edge][0];
  return analysis && transition ? time(analysis.signal, transition.at) : undefined;
}

export function compare(a: Analysis, b: Analysis, edgeA: Edge, edgeB: Edge): Values
{
  return scope_compare(first(a, edgeA), first(b, edgeB), a?.values.period);
}
