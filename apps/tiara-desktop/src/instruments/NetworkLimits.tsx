import { useState } from "react";
import { Rsx } from "./Rsx";
import { parseQuantity, readingText } from "./controls/units";
import { bounds, type Network, type NetworkControl, type NetworkPoint, type NetworkSettings, type NetworkTrace } from "./networkTypes";
import "./NetworkLimits.css";

const axes = {
  magnitude: ["Magnitude", "dB", (p: NetworkPoint) => p.db],
  phase: ["Phase", "°", (p: NetworkPoint) => p.phaseDegrees],
  unwrapped: ["Unwrapped", "°", (p: NetworkPoint) => p.unwrappedDegrees],
  delay: ["Group delay", "s", (p: NetworkPoint) => p.delaySeconds],
  swr: ["SWR", "", (p: NetworkPoint) => p.matching?.swr],
} as const;
type Axis = keyof typeof axes;
type Segment<T> = {
  axis: Axis; kind: "upper" | "lower" | "off"; startHz: T; stopHz: T; start: T; stop: T;
};
export interface Limits { enabled: boolean; visible: boolean; segments: Segment<number>[] }
export interface LimitStatus {
  config: Limits;
  status: "off" | "pending" | "pass" | "fail";
  checked: number;
  violations: { axis: Axis; index: number }[];
}
type Props = { panel?: Network; settings: NetworkSettings; send: (action: NetworkControl) => Promise<void> };
const empty: Limits = { enabled: false, visible: false, segments: [] };

function visibleRows(limits: LimitStatus | undefined, axis: Axis)
{
  return limits?.config.visible ? limits.config.segments.filter(s => s.axis === axis && s.kind !== "off") : [];
}

export function limitRange(limits: LimitStatus | undefined, axis: Axis)
{
  return visibleRows(limits, axis).flatMap(s => [s.start, s.stop]);
}

export function limitOverlay({ limits, settings, mode, trace, min, max }: {
  limits?: LimitStatus; settings: NetworkSettings; mode: Axis; trace: NetworkTrace; min: number; max: number;
})
{
  if (!limits || !(max > min)) { return null; }
  const { startHz, stopHz } = bounds(settings);
  const scale = settings.logarithmic ? Math.log : (v: number) => v;
  const x = (hz: number) => 1000 * (scale(hz) - scale(startHz)) / (scale(stopHz) - scale(startHz));
  const y = (v: number) => 400 * (max - v) / (max - min);
  function line(s: Segment<number>)
  {
    const first = Math.max(startHz, s.startHz);
    const last = Math.min(stopHz, s.stopHz);
    if (first > last) { return ""; }
    // The limit is linear in Hz, even when the frequency axis is logarithmic.
    const steps = settings.logarithmic && s.start !== s.stop ? 128 : 1;
    return Array.from({ length: steps + 1 }, (_, i) =>
    {
      const hz = i === 0 ? first : i === steps ? last : Math.exp(Math.log(first) + (Math.log(last) - Math.log(first)) * i / steps);
      const v = hz === s.stopHz ? s.stop : s.start + (s.stop - s.start) * ((hz - s.startHz) / (s.stopHz - s.startHz));
      return x(hz) + "," + y(v);
    }).join(" ");
  }
  const lines = visibleRows(limits, mode).map(s => [s.kind, line(s)]).filter(([, points]) => points);
  const failures = limits.violations.flatMap(({ axis, index }) =>
  {
    const point = trace.points[index];
    if (axis !== mode || !point) { return []; }
    const [name, unit, value] = axes[mode];
    const response = value(point);
    if (response == null) { return []; }
    const label = name + " failed at " + readingText(point.frequencyHz, "Hz") + " · " + readingText(response, unit);
    return [{index, label, x: x(point.frequencyHz), y: y(response)}];
  });
  return { lines, failures };
}

function draft(s: Segment<number>): Segment<string>
{
  return { ...s, startHz: String(s.startHz), stopHz: String(s.stopHz), start: String(s.start), stop: String(s.stop) };
}

// Preserve all digits of a bare boundary, including values from a saved table.
// The shared unit parser rounds converted engineering quantities to 15 digits.
function limitValue(text: string, unit: string)
{
  const parsed = parseQuantity(text, unit);
  return parsed != null && Number.isFinite(Number(text)) ? Number(text) : parsed;
}

function parse(s: Segment<string>): Segment<number> | undefined
{
  const startHz = limitValue(s.startHz, "Hz");
  const stopHz = limitValue(s.stopHz, "Hz");
  const unit = axes[s.axis][1];
  const start = limitValue(s.start, unit);
  const stop = limitValue(s.stop, unit);
  if (startHz == null || stopHz == null || startHz <= 0 || stopHz <= startHz || stopHz > 4.5e9 ||
      start == null || stop == null || !Number.isFinite(stop - start) ||
      (s.axis === "phase" && (Math.abs(start) > 180 || Math.abs(stop) > 180)) ||
      (s.axis === "swr" && Math.min(start, stop) < 1)) { return undefined; }
  return { ...s, startHz, stopHz, start, stop };
}

function Editor({ settings, panel, send }: Props)
{
  const config = panel?.limits?.config ?? empty;
  const [rows, setRows] = useState(() => config.segments.map(draft));
  const { format } = settings;
  const applies = (axis: Axis) => format === axis || (format === "bode" && (axis === "phase" || axis === "magnitude"));
  const selected = (Object.keys(axes) as Axis[]).find(applies);
  const edit = (index: number, patch: Partial<Segment<string>>) =>
    setRows(prev => prev.map((row, i) => i === index ? { ...row, ...patch } : row));
  const add = () =>
  {
    if (!selected) { return; }
    const { startHz, stopHz } = bounds(settings);
    const value = selected === "swr" ? 2 : 0;
    setRows(prev => [...prev, draft({ kind: "upper", axis: selected, startHz, stopHz, start: value, stop: value })]);
  };
  const segments = rows.map(parse);
  const valid = segments.every((s): s is Segment<number> => !!s);
  const dirty = JSON.stringify(rows) !== JSON.stringify(config.segments.map(draft));
  const active = rows.some(row => row.kind !== "off" && applies(row.axis));
  const submit = (enabled: boolean, visible: boolean) =>
  {
    if (valid) { void send({ networkLimits: { segments, enabled: active && enabled, visible: active && visible } }); }
  };
  type LimitCommand =
    | {type: "enable" | "visible"; value: boolean}
    | {type: "remove"; index: number}
    | {type: "edit"; index: number; field: keyof Segment<string>; value: string}
    | {type: "add" | "apply"};
  function dispatch(command: LimitCommand)
  {
    switch (command.type) {
      case "enable": return submit(command.value, config.visible);
      case "visible": return submit(config.enabled, command.value);
      case "edit": return edit(command.index, {[command.field]: command.value});
      case "remove": return setRows(prev => prev.filter((_, n) => n !== command.index));
      case "add": return add();
      case "apply": return submit(config.enabled, config.visible);
    }
  }
  return <Rsx view="NetworkLimits" snapshot={{
    enabled: config.enabled, visible: config.visible, dirty,
    axes: selected ? Object.entries(axes).map(([id, [label]]) => [id, label]) : [],
    rows: rows.map((row, i) => ({...row, unit: axes[row.axis][1], active: applies(row.axis), valid: !!segments[i]})),
  }} send={dispatch} />;
}

export function NetworkLimits(props: Props)
{
  // Keep the draft during sweeps, but never carry it to a new table or display.
  return <Editor key={JSON.stringify([props.settings.format, props.panel?.limits?.config])} {...props} />;
}
