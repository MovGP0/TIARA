import type { Slope, Timing, Trigger } from "../scopeTrigger.ts";
import { crosses, time, type Edge, type Signal } from "./measurements.ts";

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

const ps = (seconds: number) => Math.round(seconds * 1e12);

export function valid(timing: Timing, step: number)
{
  const validTime = (n?: number) => n !== undefined && n >= 1e-12 && n <= 10 && ps(n) >= ps(step);
  if (timing.test === "less") { return validTime(timing.upper); }
  if (timing.test === "greater") { return validTime(timing.lower); }
  return validTime(timing.lower) && validTime(timing.upper) && ps(timing.lower!) < ps(timing.upper!);
}

function accepts(timing: Timing, seconds: number)
{
  // Use native trigger resolution for limits. Interpolated hit times may
  // have sub-ps precision. Suppress floating point noise at a strict bound.
  const value = seconds * 1e12;
  const less = (a: number, b: number) => b - a > 8 * Number.EPSILON * Math.max(Math.abs(a), Math.abs(b));
  const lower = ps(timing.lower ?? 0), upper = ps(timing.upper ?? 0);
  switch (timing.test)
  {
    case "less": return less(value, upper);
    case "greater": return less(lower, value);
    case "inside": return less(lower, value) && less(value, upper);
    case "outside": return less(value, lower) || less(upper, value);
  }
}

/** Pulse matches occur at the qualifying trailing edge, like trigger events.
 * Never infer a starting edge at the left boundary or finish at the right. */
export function find(signal: Signal | undefined, query: Search)
{
  const hits: Hit[] = [];
  if (!signal || (query.pulse && (!valid(query.pulse, signal.step) || query.slope === "either"))) { return hits; }
  const { values } = signal;
  const { level, slope, pulse } = query;
  let start: number | undefined;
  for (let i = 1; i < values.length; i++)
  {
    const a = values[i - 1], b = values[i];
    const edge = b > a ? "rising" : "falling";
    if (!crosses(a, b, level, edge)) { continue; }
    const index = i - 1 + (level - a) / (b - a);
    if (!pulse)
    {
      if (slope === "either" || slope === edge) { hits.push({ index, seconds: time(signal, index), edge }); }
    }
    else if (slope === edge) { start = index; }
    else if (start !== undefined)
    {
      const seconds = time(signal, index);
      const width = signal.times ? seconds - time(signal, start) : (index - start) * signal.step;
      if (accepts(pulse, width)) { hits.push({ index, seconds, edge, start, width }); }
      start = undefined;
    }
  }
  return hits;
}

export function fromTrigger(trigger: Trigger, pulse: boolean): Search | undefined
{
  const c = trigger.condition;
  if ((c?.kind ?? "edge") !== (pulse ? "pulse" : "edge") || (pulse && trigger.slope === "either") ||
      (trigger.coupling ?? "dc") !== "dc" || trigger.noiseReject) { return undefined; }
  return { source: trigger.source, level: trigger.levelVolts, slope: trigger.slope,
    pulse: c?.kind === "pulse" ? { ...c.timing } : undefined };
}

export function toTrigger(search: Search, trigger: Trigger, step: number): Trigger | undefined
{
  const { source, slope, pulse, level } = search;
  if ((trigger.condition?.kind ?? "edge") !== (pulse ? "pulse" : "edge") ||
    source < 0 || source >= 4 || !Number.isFinite(level) ||
    (pulse && (slope === "either" || !valid(pulse, step)))) { return undefined; }
  return { ...trigger, source, slope, levelVolts: level, coupling: "dc", noiseReject: false,
    condition: pulse ? { kind: "pulse", timing: { ...pulse } } : { kind: "edge" } };
}
