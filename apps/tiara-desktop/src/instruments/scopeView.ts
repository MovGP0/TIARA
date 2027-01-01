import type { Capture, Scope } from "./scopeTypes";

import { scope_initial_view, scope_origin, scope_evaluate, scope_fit, scope_path, scope_sample_x } from "../wasm.ts";
import type { OperationSettings } from "./scopeOperations.ts";
import type { Reference } from "./scopeStorage";
import { standardScreen, type Screen } from "./scopeProjection.ts";
import type { spectrum } from "./scopeSpectrum.ts";

export interface Curve extends OperationSettings
{
  enabled: boolean;
  label: string;
  source: number;
  scale: number;
  offset: number;
  invert: boolean;
}

export interface ScopeView
{
  references: (Reference | null)[];
  screen: Screen;
  math: Curve[];
  xy: { enabled: boolean; x: number; y: number; z: number };
}

export function initialView(): ScopeView
{
  return { ...JSON.parse(scope_initial_view()), screen: { ...standardScreen } };
}

export const palette = ["#ff91df", "#8ef2bb", "#ffae6c", "#bcb2ff"];
export const sources = ["CH1", "CH2", "CH3", "CH4", ...[1, 2, 3, 4].map(i => "Stored CH" + i),
  "Math1", "Math2", "Math3", "Math4"];

export function origin(record: Capture, length: number)
{
  return scope_origin(record.triggerSeconds, record.startSeconds, record.stepSeconds, length);
}

export interface Result { values: number[] | null; unit: string; error?: string; spectrum?: ReturnType<typeof spectrum> }

export function evaluate(scope: Scope | undefined, curves: Curve[], references: (Reference | null)[] = [])
{
  const grid = (capture?: Capture | null) => capture && {
    startSeconds: capture.startSeconds, triggerSeconds: capture.triggerSeconds,
    stepSeconds: capture.stepSeconds, roll: !!capture.timesSeconds,
  };
  const query = {
    capture: grid(scope?.capture), stored: grid(scope?.stored), curves,
    units: scope?.settings?.channels.map(channel => channel?.unit) ?? [],
    references: references.map(ref => ref && ({ unit: ref.unit, zero: ref.zero, shift: ref.shift, step: ref.step })),
  };
  // Pass samples outside JSON so gaps and negative zero survive.
  const channels = (capture?: Capture | null) => Array.from({ length: 4 }, (_, i) => capture?.channels[i]?.volts);
  return scope_evaluate(JSON.stringify(query), [...channels(scope?.capture), ...channels(scope?.stored)],
    references.map(ref => ref?.values)) as Result[];
}

export function fit(values: number[])
{
  const [offset, scale] = scope_fit(Float64Array.from(values));
  return scale === undefined ? {} : { offset, scale };
}

export function path(length: number, x: (i: number) => number, y: (i: number) => number)
{
  const points = new Float64Array(2 * length);
  for (let i = 0; i < length; i++) {
    points[2 * i] = x(i);
    points[2 * i + 1] = y(i);
  }
  return scope_path(points);
}

export function analysisInputs(view: ScopeView, results: Result[])
{
  return { math: results.map(r => r.values), mathUnits: results.map(r => r.unit),
    mathVerticals: view.math.map(c => ({ enabled: c.enabled, voltsPerDiv: c.scale, offsetVolts: c.offset })) };
}

export function sampleX(capture: Capture, settings: Scope["settings"])
{
  const length = capture.channels.find(Boolean)?.volts.length ?? 1;
  const start = origin(capture, length);
  const times = capture.timesSeconds;
  return (i: number) => scope_sample_x(i, times?.[i], capture.startSeconds, capture.stepSeconds, start,
    settings.positionDiv, settings.secondsPerDiv);
}
