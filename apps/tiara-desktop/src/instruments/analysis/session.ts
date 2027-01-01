import { scope_analysis_accumulate, scope_analysis_reset, scope_analysis_defaults, scope_analysis_label, scope_analysis_stamp, scope_paired, scope_results, scope_signals } from "../../wasm.ts";
import { defaults, type Edge, type Quantity, type Signal } from "./measurements.ts";
import { Gate, type Dvm, type Counter } from "./monitor.ts";
import { Histogram, Mask, Statistics, type Area } from "./accumulate.ts";
import type { Tracking } from "./tracking";
import type { Search } from "./search";
import type { Scope, ScopeSettings, Vertical } from "../scopeTypes";
import { evaluate, analysisInputs } from "../scopeView.ts";
import type { ScopeSession } from "../scopeSession";
import { zoomRange } from "../scopeProjection.ts";

export interface Input
{
  scope?: Scope;
  settings: ScopeSettings;
  math: (number[] | null)[];
  mathUnits?: string[];
  mathVerticals?: Vertical[];
  zoom?: [number, number];
}

export const tools = ["Measurements", "Track cursors", "DVM & counter", "Histogram", "Mask test", "Search"] as const;
export type Tool = typeof tools[number];

export const signals: (input: Input) => (Signal | undefined)[] = scope_signals;

interface Choice { key: Quantity; a: number; b: number; first: Edge; second: Edge }
type Row = { choice: Choice; stats: Statistics; value: number | undefined };
export const paired: (key: Quantity) => boolean = scope_paired;
export const results: (model: Session, traces: (Signal | undefined)[], zoom?: [number, number]) => Row[] = scope_results;

// The signal settings are mutable objects shared with the controls. Keep the
// same objects across updates so pending subscriptions retain their owners.
export interface Session {
  tool: Tool;
  zoom: boolean;
  window: number;
  choice: Choice;
  tracking: Tracking;
  dvm: Dvm;
  counter: Counter;
  useDvm: boolean;
  useCounter: boolean;
  area: Area;
  height: number;
  histogram?: Histogram;
  mask?: Mask;
  maskSource: number;
  seconds: number;
  margin: number;
  stop: boolean;
  showFailure: boolean;
  search: Search;
  hit: number;
}

export class Session {
  levels = Array.from({ length: 8 }, () => ({ ...defaults }));
  items: { choice: Choice; stats: Statistics }[] = [];
  gate = new Gate();

  constructor(selected = 0) { Object.assign(this, JSON.parse(scope_analysis_defaults(selected))); }

  private listeners = new Set<() => void>();
  private version = 0;

  subscribe = (notify: () => void) =>
  {
    this.listeners.add(notify);
    return () => { this.listeners.delete(notify); };
  };
  snapshot = () => this.version;
  update = (operation: () => void) =>
  {
    operation();
    this.version++;
    this.listeners.forEach(notify => notify());
  };

  reset(skip?: number)
  {
    scope_analysis_reset(this, skip);
  }

  accumulate(stamp: number, traces: (Signal | undefined)[], rows: ReturnType<typeof results>)
  {
    return scope_analysis_accumulate(this, stamp, traces, rows);
  }

  // The owning runtime can process native batches without retaining any
  // component, capture props, render closures or extra sampling timers.
  background(owner: ScopeSession)
  {
    return {
      label: (scope: Scope) => scope_analysis_label(this, scope),
      consume: (scope: Scope) => {
        if (this.useCounter && scope.monitor) this.gate.feed(scope.monitor, this.counter);
        const stamp = scope_analysis_stamp(this, scope);
        if (stamp === undefined) return false;
        const inputs: Input = { scope, settings: scope.settings,
          zoom: zoomRange(scope.capture, owner.view.screen),
          ...analysisInputs(owner.view, evaluate(scope, owner.view.math, owner.view.references)) };
        const traces = signals(inputs);
        return this.accumulate(stamp, traces, results(this, traces, inputs.zoom));
      },
    };
  }
}
