import { meter_references, meter_voltage, meter_unit, meter_limits, meter_derived } from "../wasm.ts";
import type { BenchMeter } from "./types";
import type { MultimeterSettings } from "./preferenceTypes";

type Mode = MultimeterSettings["mode"];
export type Operation = "off" | "relative" | "dBm" | "dB" | "statistics" | "limits" | "sensor";
export interface References {
  mode: Mode;
  operation: Operation;
  lower: string;
  upper: string;
  sensor: string;
  zero: string;
  resistance: string;
  level: string;
}

export function resetReferences(mode: Mode): References {
  return JSON.parse(meter_references(mode));
}

export const voltageMode: (mode: Mode) => boolean = meter_voltage;
export const unit: (mode: Mode) => string = meter_unit;

type Result = { error: string } | { value: number; unit: string } | undefined;

export function derivedReading(refs: References, raw?: BenchMeter["reading"]): Result {
  return meter_derived(JSON.stringify({ refs, raw }));
}

export function compareLimits(refs: References, raw?: BenchMeter["reading"]) {
  return meter_limits(JSON.stringify({ refs, raw }));
}
