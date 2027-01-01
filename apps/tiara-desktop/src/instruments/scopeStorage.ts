import {
  scope_csv, scope_read_reference, scope_read_setup, scope_reference_csv, scope_snapshot,
  scope_write_reference, scope_write_setup
} from "../wasm.ts";
import type { Capture, ScopeSettings } from "./scopeTypes";
import { initialView, type ScopeView } from "./scopeView.ts";
import { operations } from "./scopeOperations.ts";
import { windows } from "./scopeSpectrum.ts";

export interface Reference
{
  label: string;
  enabled: boolean;
  unit: string;
  scale: number;
  offset: number;
  shift: number;
  zero: number;
  step: number;
  values: number[];
}

export const snapshot: (capture: Capture, settings: ScopeSettings, index: number, label: string) => Reference = scope_snapshot;
export const writeReference: (reference: Reference) => string = scope_write_reference;
export const readReference: (text: string) => Reference = scope_read_reference;
export const referenceCsv: (reference: Reference) => string = scope_reference_csv;
export const scopeCsv: (capture: Capture, settings: ScopeSettings, screen: boolean, range?: [number, number]) => string = scope_csv;
export const writeSetup: (name: string, settings: ScopeSettings, view: ScopeView) => string = scope_write_setup;

type SetupView = Omit<ScopeView, "references">;
export function readSetup(text: string): { name: string; settings: ScopeSettings; view: SetupView }
{
  return scope_read_setup(text, initialView(), operations, windows);
}
