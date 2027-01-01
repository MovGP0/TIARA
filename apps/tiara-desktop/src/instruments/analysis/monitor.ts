import { monitor_voltage, monitor_gate_seconds, ScopeCounterGate } from "../../wasm.ts";
import type { Edge } from "./measurements.ts";
import type { Scope } from "../scopeTypes.ts";

type Batch = Scope["monitor"];
export interface Dvm
{
  source: number;
  mode: "mean" | "ac" | "rms";
  limits: "off" | "inside" | "outside";
  low: number;
  high: number;
}

export const voltage: (batch: Batch, config: Dvm) => { value: number; alert: boolean } | undefined = monitor_voltage;

export interface Counter
{
  source: number;
  mode: "frequency" | "period" | "total";
  edge: Edge;
  level: number;
  digits: number;
}

export const gateSeconds = monitor_gate_seconds;
export interface Gate {
  readonly count: number;
  readonly period?: number;
  readonly elapsed: number;
  reset(batch?: Batch): void;
  feed(batch: Batch, config: Counter): void;
}
export const Gate: new () => Gate = ScopeCounterGate;
