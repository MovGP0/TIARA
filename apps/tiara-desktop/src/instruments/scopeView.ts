import type { Capture, Scope, Vertical } from "./scopeTypes";

import { binary, calculate, defaults, type OperationSettings } from "./scopeOperations.ts";
import type { Reference } from "./scopeStorage";
import { standardScreen, type Screen } from "./scopeProjection.ts";
import { spectrum } from "./scopeSpectrum.ts";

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
  return {
    references: Array.from({ length: 10 }, () => null),
    screen: { ...standardScreen },
    xy: { enabled: false, x: 0, y: 1, z: -1 },
    math: Array.from({ length: 4 }, (_, i) => ({
      ...defaults(), enabled: false, source: i, scale: 1, offset: 0, invert: false, label: "Math" + (i + 1),
    })),
  };
}

export const palette = ["#ff91df", "#8ef2bb", "#ffae6c", "#bcb2ff"];
export const sources = ["CH1", "CH2", "CH3", "CH4", ...[1, 2, 3, 4].map(i => "Stored CH" + i),
  "Math1", "Math2", "Math3", "Math4"];

export function origin(record: Capture, length: number)
{
  return record.triggerSeconds === null ? (length - 1) * record.stepSeconds / 2 :
    record.triggerSeconds - record.startSeconds;
}

export interface Result { values: number[] | null; unit: string; error?: string; spectrum?: ReturnType<typeof spectrum> }

export function evaluate(scope: Scope | undefined, curves: Curve[], references: (Reference | null)[] = [])
{
  const record = scope?.capture;
  const length = record?.channels.find(Boolean)?.volts.length;
  const results: Result[] = [];
  function read(source: number): Result
  {
    if (!record || !length) { throw Error("Waiting for a capture"); }
    if (record.timesSeconds) { throw Error("Switch off roll for uniformly sampled math"); }
    if (source >= 12)
    {
      const ref = references[source - 12];
      if (!ref) { throw Error("Reference unavailable"); }
      if (ref.values.length !== length || ref.step !== record.stepSeconds ||
        Math.abs(ref.zero - ref.shift - origin(record, length)) > record.stepSeconds * 1e-5)
      {
        throw Error("Reference grid differs from the capture");
      }
      return { values: ref.values, unit: ref.unit };
    }
    if (source >= 8)
    {
      const earlier = results[source - 8];
      if (!earlier) { throw Error("Only earlier math traces can be used"); }
      if (!earlier.values) { throw Error(sources[source] + " unavailable"); }
      return earlier;
    }
    const input = source < 4 ? record : scope?.stored;
    const values = input?.channels[source % 4]?.volts;
    if (!input || !values) { throw Error(sources[source] + " unavailable"); }
    if (input.timesSeconds || values.length !== length || input.stepSeconds !== record.stepSeconds ||
      Math.abs(origin(input, length) - origin(record, length)) > record.stepSeconds * 1e-5)
    {
      throw Error("Source grids differ in spacing, length or trigger position");
    }
    return { values, unit: scope?.settings?.channels[source % 4]?.unit ?? "V" };
  }

  for (const curve of curves)
  {
    try
    {
      if (!curve.enabled) { results.push({ values: null, unit: "" }); continue; }
      const input = read(curve.source);
      const second = binary.some(op => op === curve.operation) ? read(curve.other) : undefined;
      const signal = calculate(curve, { values: input.values!, unit: input.unit },
        second ? { values: second.values!, unit: second.unit } : undefined, record!.stepSeconds);
      const values = signal.values.map(v => Number.isFinite(v) ? (curve.invert ? -v : v) : NaN);
      const error = values.every(Number.isFinite) ? undefined : "Undefined samples omitted";
      if (curve.operation === "FFT")
      {
        const fft = spectrum(values, record!.stepSeconds, curve.window);
        const limit = (fft.amplitudes.length - 1) * fft.spacing;
        if (!(curve.start >= 0 && curve.start < (curve.stop || limit) && curve.stop <= limit))
        {
          throw Error("Frequency range outside record");
        }
        results.push({ values: null, unit: signal.unit, spectrum: fft });
      }
      else { results.push({ values, unit: signal.unit, error }); }
    }
    catch (error) { results.push({ values: null, unit: "", error: (error as Error).message }); }
  }
  return results;
}

export function fit(values: number[])
{
  let min = Infinity, max = -Infinity;
  for (const value of values)
  {
    if (Number.isFinite(value)) { min = Math.min(min, value); max = Math.max(max, value); }
  }
  if (min > max) { return {}; }
  return { offset: -(min / 2 + max / 2), scale: (max / 6 - min / 6) || Math.abs(max / 3) || 1 };
}

// Invalid samples and blanked intervals always start a new subpath.
export function path(length: number, x: (i: number) => number, y: (i: number) => number)
{
  let pen = false, d = "";
  for (let i = 0; i < length; i++)
  {
    const a = x(i), b = y(i);
    if (!Number.isFinite(a) || !Number.isFinite(b)) { pen = false; continue; }
    d += (pen ? "L" : "M") + a.toFixed(2) + "," + b.toFixed(2);
    pen = true;
  }
  return d;
}

export function xyPath(record: Capture | null | undefined, { x, y, z }: ScopeView["xy"], channels: Vertical[])
{
  const a = record?.channels[x]?.volts, b = record?.channels[y]?.volts, gate = record?.channels[z]?.volts;
  if (!a || !b || (z >= 0 && !gate)) { return null; }
  return path(Math.min(a.length, b.length),
    i => gate && !(gate[i] > 0) ? NaN : 500 + 100 * (a[i] + channels[x].offsetVolts) / channels[x].voltsPerDiv,
    i => 400 - 100 * (b[i] + channels[y].offsetVolts) / channels[y].voltsPerDiv);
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
  return (i: number) => times ?
    100 * (times[i] - capture.startSeconds) / settings.secondsPerDiv :
    500 + 100 * (settings.positionDiv + (i * capture.stepSeconds - start) / settings.secondsPerDiv);
}
