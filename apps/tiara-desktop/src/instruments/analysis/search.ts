import type { Slope, Timing, Trigger } from "../scopeTrigger.ts";
import type { Edge, Signal } from "./measurements.ts";
import { scope_find, scope_from_trigger, scope_to_trigger, scope_valid_timing } from "../../wasm.ts";

export interface Search
{
  source: number;
  level: number;
  slope: Slope;
  pulse?: Timing;
}

export interface Hit
{
  index: number;
  seconds: number;
  edge: Edge;
  width?: number;
  start?: number;
}

export const valid: (timing: Timing, step: number) => boolean = scope_valid_timing;
export const find: (signal: Signal | undefined, query: Search) => Hit[] = scope_find;
export const fromTrigger: (trigger: Trigger, pulse: boolean) => Search | undefined = scope_from_trigger;
export const toTrigger: (search: Search, trigger: Trigger, step: number) => Trigger | undefined = scope_to_trigger;
