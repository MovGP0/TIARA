import { useState } from "react";
import { PanelKey } from "./controls/PanelControls";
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

export function NetworkLimitStatus({ limits }: { limits?: LimitStatus })
{
  if (!limits || limits.status === "off") { return null; }
  return <div role="status" className="receiver-row network-limit-status" data-status={limits.status}>
    <b>Limit test · {limits.status.toUpperCase()}</b>
    <span>{limits.status === "pending" ? "Waiting for samples in each active limit"
      : limits.violations.length + " failed · " + limits.checked + " checked"}</span>
  </div>;
}

export function NetworkLimitOverlay({ limits, settings, mode, trace, min, max }: {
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
  return <g className="network-limit-overlay">
    {visibleRows(limits, mode).map((s, i) =>
    {
      const points = line(s);
      return points && <polyline key={i} data-limit={s.kind} points={points} />;
    })}
    {limits.violations.map(({ axis, index }) =>
    {
      const point = trace.points[index];
      if (axis !== mode || !point) { return null; }
      const [name, unit, value] = axes[mode];
      const response = value(point);
      if (response == null) { return null; }
      const label = name + " failed at " + readingText(point.frequencyHz, "Hz") + " · " + readingText(response, unit);
      return <circle key={index} data-limit-fail={index} cx={x(point.frequencyHz)} cy={y(response)} r={5} aria-label={label}>
        <title>{label}</title>
      </circle>;
    })}
  </g>;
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
  if (!selected) { return <small>Limit testing is off. Select a rectangular display to edit limits.</small>; }
  const edit = (index: number, patch: Partial<Segment<string>>) =>
    setRows(prev => prev.map((row, i) => i === index ? { ...row, ...patch } : row));
  const add = () =>
  {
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
  return <>
    <div className="bench-pair">
      <label><input type="checkbox" checked={config.enabled} disabled={dirty || (!active && !config.enabled)}
        onChange={event => submit(event.target.checked, config.visible)} />Limit test</label>
      <label><input type="checkbox" checked={config.visible} disabled={dirty || (!active && !config.visible)}
        onChange={event => submit(config.enabled, event.target.checked)} />Show lines</label>
    </div>
    <div className="network-rows network-limit-rows">
      {rows.map((row, i) =>
      {
        const unit = axes[row.axis][1];
        const field = (label: string, key: "startHz" | "stopHz" | "start" | "stop") =>
          <label>{label}<input type="text" value={row[key]} onChange={e => edit(i, { [key]: e.target.value })} /></label>;
        return <div role="group" aria-label={"Limit " + (i + 1)} key={i}>
          <div className="receiver-row"><b>Limit {i + 1}{!applies(row.axis) && " · Inactive"}</b>
            <PanelKey onPress={() => setRows(prev => prev.filter((_, n) => n !== i))}>Remove</PanelKey>
          </div>
          <div className="bench-pair">
            <label>Response<select value={row.axis} onChange={e => edit(i, { axis: e.target.value as Axis })}>
              {Object.entries(axes).map(([id, [name]]) => <option key={id} value={id}>{name}</option>)}
            </select></label>
            <label>Bound<select value={row.kind} onChange={e => edit(i, { kind: e.target.value as Segment<string>["kind"] })}>
              <option value="upper">Upper</option><option value="lower">Lower</option><option value="off">Off</option>
            </select></label>
            {field("Start Hz", "startHz")}{field("Stop Hz", "stopHz")}
            {field(("Start " + unit).trim(), "start")}{field(("Stop " + unit).trim(), "stop")}
          </div>
          {!segments[i] && <small role="alert">Use increasing frequencies up to 4.5 GHz and finite limits.
            {row.axis === "phase" && " Phase range is ±180°."}{row.axis === "swr" && " SWR must be at least one."}</small>}
        </div>;
      })}
    </div>
    <div className="bench-pair">
      <PanelKey disabled={rows.length >= 64} onPress={add}>Add limit</PanelKey>
      <PanelKey disabled={!dirty || !valid} onPress={() => submit(config.enabled, config.visible)}>Apply limits</PanelKey>
    </div>
    <small>{dirty ? "Apply edits to update the test." : !active ? "Add an upper or lower limit for this display." :
      "Upper and lower bounds include both endpoints. Red dots mark failed samples."}</small>
  </>;
}

export function NetworkLimits(props: Props)
{
  // Keep the draft during sweeps, but never carry it to a new table or display.
  return <Editor key={JSON.stringify([props.settings.format, props.panel?.limits?.config])} {...props} />;
}
