import type { Capture, ScopeSettings } from "./scopeTypes";
import { initialView, origin, sampleX, type ScopeView } from "./scopeView.ts";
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

export function snapshot(capture: Capture, settings: ScopeSettings, index: number, label: string): Reference
{
  const trace = capture.channels[index];
  if (!trace || !trace.volts.length || capture.timesSeconds) { throw Error("Choose a uniformly sampled input"); }
  const channel = settings.channels[index];
  return { label, enabled: true, unit: channel.unit ?? "V", scale: channel.voltsPerDiv,
    offset: channel.offsetVolts, shift: 0, zero: origin(capture, trace.volts.length),
    step: capture.stepSeconds, values: trace.volts.slice() };
}

export function writeReference(reference: Reference)
{
  return JSON.stringify({ format: "TIARA reference 1", reference });
}

export function readReference(text: string): Reference
{
  const { format, reference: r } = JSON.parse(text);
  if (format !== "TIARA reference 1" || !r || typeof r.label !== "string" || r.label.length > 48 ||
    typeof r.enabled !== "boolean" || !["V", "A", "W", "U"].includes(r.unit) ||
    ![r.step, r.zero, r.offset, r.shift, r.scale].every(Number.isFinite) || r.step <= 0 || r.scale <= 0 ||
    !Array.isArray(r.values) || !r.values.length || r.values.length > 65536 || !r.values.every(Number.isFinite))
  {
    throw Error("Invalid TIARA reference");
  }
  return r;
}

export function referenceCsv(r: Reference)
{
  return ["Time (s),Signal (" + r.unit + ")", ...r.values.map((value,i) =>
    [i * r.step - r.zero + r.shift, value].join(","))].join("\r\n") + "\r\n";
}

export function scopeCsv(capture: Capture, settings: ScopeSettings, screen: boolean, range?: [number, number])
{
  const x = sampleX(capture, settings);
  const columns = capture.channels.flatMap((trace,i) => {
    if (!trace || (screen && !settings.channels[i].enabled)) { return []; }
    const channel = settings.channels[i];
    const label = channel.label?.replace(/[\r\n]+/g, " ").replaceAll('"','""') ?? "";
    return [{ name: '"CH' + (i + 1) + (label ? " " + label : "") + " (" + (channel.unit ?? "V") + ')"', trace }];
  });
  const count = columns[0]?.trace.volts.length ?? 0;
  if (!count || count > 65536) { throw Error("No exportable samples"); }
  const rows = [["Time (s)", ...columns.map(c => c.name)].join(",")];
  for (let i = 0; i < count; i++)
  {
    if (screen && (range ? i < range[0] || i > range[1] : x(i) < -1e-6 || x(i) > 1000.000001)) { continue; }
    const time = capture.timesSeconds?.[i] ?? capture.startSeconds + i * capture.stepSeconds;
    rows.push([time, ...columns.map(c => c.trace.volts[i])].join(","));
  }
  if (rows.length === 1) { throw Error("The visible interval is empty"); }
  return rows.join("\r\n") + "\r\n";
}

type SetupView = Omit<ScopeView, "references">;
export function writeSetup(name: string, settings: ScopeSettings, view: ScopeView)
{
  const { screen, xy, math } = view;
  return JSON.stringify({ format: "TIARA setup 1", name, settings, view: { screen, xy, math } });
}

// Validate the frontend-only controls before sending the instrument settings
// through native validation. Setups cannot contain wiring, logs or references.
function shape(value: unknown, template: unknown): boolean
{
  if (typeof template === "number") { return Number.isFinite(value); }
  if (Array.isArray(template))
  {
    return Array.isArray(value) && value.length === template.length && template.every((v,i) => shape(value[i], v));
  }
  if (template && typeof template === "object")
  {
    return !!value && typeof value === "object" && Object.keys(value).length === Object.keys(template).length &&
      Object.entries(template).every(([key,v]) => shape((value as Record<string, unknown>)[key], v));
  }
  return typeof value === typeof template;
}

export function readSetup(text: string): { name: string; settings: ScopeSettings; view: SetupView }
{
  const parsed = JSON.parse(text);
  const { screen, xy, math } = initialView();
  if (parsed?.format !== "TIARA setup 1" || !parsed.settings || !shape(parsed.view, { screen, xy, math }) ||
    typeof parsed.name !== "string" || parsed.name.length > 48)
  {
    throw Error("Invalid TIARA setup");
  }
  const view: SetupView = parsed.view;
  const s = view.screen;
  if (![view.xy.x, view.xy.y, view.xy.z].every((v,i) => Number.isInteger(v) && v >= (i === 2 ? -1 : 0) && v <= 3) ||
    !["Left", "Center", "Right", "Trigger"].includes(s.anchor) || !["Full", "Axes", "None"].includes(s.grid) ||
    s.zoom < 1 || s.zoom > 100 || Math.abs(s.pan) > 100 || s.intensity <= 0 || s.intensity > 1 ||
    s.height < 120 || s.height > 600 || s.persistence < -1 ||
    view.math.some((c,i) => !operations.includes(c.operation) || !windows.includes(c.window) ||
      c.label.length > 32 || c.scale <= 0 || !Number.isInteger(c.peaks.count) || c.peaks.count < 0 ||
      c.peaks.count > 50 || !["frequency","amplitude"].includes(c.peaks.order) ||
      ![c.source,c.other].every(n => Number.isInteger(n) && n >= 0 && (n < 8+i || (n >= 12 && n < 22)))))
  {
    throw Error("Invalid display, source or math setting");
  }
  return { name: parsed.name, settings: parsed.settings, view };
}
