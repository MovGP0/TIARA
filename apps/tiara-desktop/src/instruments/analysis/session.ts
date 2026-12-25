import { defaults, compare, measure, region, type Analysis, type Edge, type Quantity, type Signal } from "./measurements.ts";
import { Gate, type Dvm, type Counter } from "./monitor.ts";
import { Histogram, Mask, Statistics, type Area } from "./accumulate.ts";
import type { Tracking } from "./tracking";
import type { Search } from "./search";
import type { Scope, ScopeSettings, Vertical } from "../scopeTypes";
import { origin, evaluate, analysisInputs } from "../scopeView.ts";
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

export function signals(input: Input)
{
  const { scope, settings, math, mathUnits } = input;
  const capture = scope?.capture;
  const times = capture?.timesSeconds?.map(t => t - capture.startSeconds - origin(capture, capture.timesSeconds!.length));
  const channels = settings.channels.map((channel, i) => channel.enabled ? capture?.channels[i]?.volts : null);
  return [...channels, ...math].map((values, i): Signal | undefined =>
  {
    if (!values?.length || !capture) { return undefined; }
    const vertical = settings.channels[i];
    return { values, unit: i < 4 ? vertical?.unit ?? "V" : mathUnits?.[i - 4] ?? "U",
      step: capture.stepSeconds, times, zero: origin(capture, values.length) / capture.stepSeconds };
  });
}

interface Choice { key: Quantity; a: number; b: number; first: Edge; second: Edge }
export function paired(key: Quantity) { return key === "delay" || key === "phase"; }

export function results(model: Session, traces: (Signal | undefined)[], zoom?: [number, number])
{
  const cache = new Map<number, Analysis>();
  function get(source: number)
  {
    if (!cache.has(source))
    {
      const record = model.zoom && !zoom ? undefined : region(traces[source], model.zoom ? zoom : undefined);
      cache.set(source, measure(record, model.levels[source]));
    }
    return cache.get(source);
  }
  return model.items.map(({ choice, stats }) =>
  {
    const { key, a, b, first, second } = choice;
    const values = paired(key) ? compare(get(a), get(b), first, second) : get(a)?.values;
    return { choice, stats, value: values?.[key] };
  });
}

export class Session
{
  tool: Tool = "Measurements";
  levels = Array.from({ length: 8 }, () => ({ ...defaults }));
  zoom = false;
  window = 1000;
  choice: Choice = { key: "period", a: 0, b: 1, first: "rising", second: "rising" };
  items: { choice: Choice; stats: Statistics }[] = [];
  tracking: Tracking = { axis: "off", linked: false, cursors: [
    { source: 0, seconds: 0, value: 0 }, { source: 1, seconds: 0, value: 0 },
  ] };
  dvm: Dvm = { source: 0, mode: "mean", limits: "off", low: -1, high: 1 };
  counter: Counter = { source: 0, mode: "frequency", digits: 4, level: 0, edge: "rising" };
  gate = new Gate();
  useDvm = false;
  useCounter = false;
  area: Area = { source: 0, direction: "vertical", left: -0.001, right: 0.001, low: -5, high: 5, bins: 32 };
  height = 2;
  histogram?: Histogram;
  mask?: Mask;
  maskSource = 0;
  seconds = 0;
  margin = 0.1;
  stop = false;
  showFailure = false;
  search: Search = { source: 0, slope: "rising", level: 0 };
  hit = 0;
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
    for (const { stats } of this.items) { stats.reset(skip); }
  }

  accumulate(stamp: number, traces: (Signal | undefined)[], rows: ReturnType<typeof results>)
  {
    for (const { stats, value } of rows) { stats.push(stamp, value, this.window); }
    this.histogram?.push(stamp, traces[this.area.source]);
    return !!this.mask?.push(stamp, traces[this.mask.source], this.stop);
  }

  // The owning runtime can process native batches without retaining any
  // component, capture props, render closures or extra sampling timers.
  background(owner: ScopeSession)
  {
    const active = () => this.mask?.running || this.histogram || this.items.length;
    return {
      label: (scope: Scope) => [
        this.useDvm && "DVM", this.useCounter && "Counter",
        active() && scope.mode !== "stop" && "Analyzing",
        this.mask?.lastResult === "Fail" && "Mask failed",
      ].filter(Boolean).join(" · "),
      consume: (scope: Scope) =>
      {
        if (this.useCounter && scope.monitor) { this.gate.feed(scope.monitor, this.counter); }
        if (!active() || !scope.capture || scope.frames?.selected != null) { return false; }
        const inputs: Input = { scope, settings: scope.settings,
          zoom: scope.capture.timesSeconds ? undefined : zoomRange(scope.capture, owner.view.screen),
          ...analysisInputs(owner.view, evaluate(scope, owner.view.math, owner.view.references)) };
        const traces = signals(inputs);
        return this.accumulate(scope.capture.timesSeconds?.at(-1) ?? scope.capture.startSeconds, traces, results(this, traces, inputs.zoom));
      },
    };
  }
}
