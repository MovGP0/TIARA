import { Rsx } from "../Rsx";
import { useEffect, useRef, useSyncExternalStore } from "react";
import type { ScopeControl, ScopeSettings, Vertical } from "../scopeTypes";
import { useScopeSession } from "../scopeSession";
import { useUnit } from "../DeviceContext";
import { path } from "../scopeView";
import { tools, results, signals, Session, type Input, type Tool } from "./session";
import { Distribution, MaskTest } from "./Checks";
import { Measurements, Tracking } from "./MeasurementControls";
import { Monitor } from "./MonitorControls";
import { track } from "./tracking";
import { find } from "./search";
import { SearchControls } from "./SearchControls";
import "./analysis.css";

const sessions = new WeakMap<object, Session>();

function useAnalysis(selected = 0)
{
  const owner = useScopeSession();
  let model = sessions.get(owner);
  if (!model)
  {
    model = new Session();
    model.choice.a = model.tracking.cursors[0].source = model.maskSource = model.area.source = model.search.source =
      model.counter.source = model.dvm.source = selected;
    model.choice.b = model.tracking.cursors[1].source = (selected + 1) % 4;
    sessions.set(owner, model);
  }
  useSyncExternalStore(model.subscribe, model.snapshot);
  return model;
}

interface Props extends Input
{
  selected: number;
  change: (settings: ScopeSettings) => void;
  send: (command: ScopeControl) => void;
}

export function ScopeAnalysis(props: Props)
{
  const { scope, zoom, selected, send } = props;
  const model = useAnalysis(selected);
  const runtime = useUnit()?.runtime;
  const owner = useScopeSession();
  useEffect(() =>
  {
    if (runtime) { runtime.scopeAnalysis = model.background(owner); }
  }, [model, owner, runtime]);
  const traces = signals(props);
  const { capture, monitor } = scope ?? {};
  const rows = results(model, traces, zoom);
  const stamp = capture?.timesSeconds?.at(-1) ?? capture?.startSeconds;
  const enabled = Array.from({ length: 4 }, (_, i) =>
    (model.useDvm && model.dvm.source === i) || (model.useCounter && model.counter.source === i));
  const sources = enabled.join();
  const actual = monitor?.sources.join() ?? "false,false,false,false";
  useEffect(() =>
  {
    if (scope && actual !== sources) { send({ monitor: enabled }); }
  }, [!!scope, sources, actual]);

  useEffect(() =>
  {
    if (model.useCounter && monitor)
    {
      model.update(() => model.gate.feed(monitor, model.counter));
    }
  }, [monitor, model, model.useCounter]);

  // A repeated status, a presentation change or frame playback must not
  // advance any accumulated result. Each accumulator checks the timestamp.
  const region = model.zoom ? zoom?.join() ?? "none" : "main";
  const previous = useRef(region);
  const replay = scope?.frames?.selected != null;
  useEffect(() =>
  {
    if (stamp === undefined || replay || (!rows.length && !model.histogram && !model.mask)) { return; }
    model.update(() =>
    {
      if (previous.current !== region) { previous.current = region; model.reset(); }
      if (model.accumulate(stamp, traces, rows)) { send("stop"); }
    });
  }, [stamp, replay, model, model.items.length, model.window, model.histogram, model.mask, region,
    JSON.stringify(model.levels)]);

  const panels: Record<Tool, React.ReactNode> = {
    Measurements: <Measurements model={model} traces={traces} rows={rows} zoom={!!zoom} stamp={stamp} />,
    "Track cursors": <Tracking model={model} traces={traces} />,
    "DVM & counter": <Monitor model={model} batch={monitor} />,
    Histogram: <Distribution model={model} traces={traces} stamp={stamp} />,
    "Mask test": <MaskTest model={model} traces={traces} stamp={stamp} />,
    Search: <SearchControls model={model} traces={traces} change={props.change}
      stopped={scope?.mode === "stop"} settings={props.settings} replay={replay} />,
  };
  return <Rsx view="ScopeAnalysis" snapshot={{ tools, tool: model.tool }} slots={{ panel: panels[model.tool] }}
    send={({ tool }: { type: "ToolCommand"; tool: Tool }) => model.update(() => { model.tool = tool; })} />;
}

interface Overlay extends Input
{
  x: (sampleIndex: number) => number;
  row: (value: number, channel: Vertical) => number;
}

export function useAnalysisOverlay(props: Overlay)
{
  const model = useAnalysis();
  if (!props.scope?.capture) { return; }
  const { x, row, settings, mathVerticals } = props;
  const roll = props.scope?.capture?.timesSeconds;
  const screenX = (index: number) => roll ? x(Math.floor(index)) +
    (x(Math.ceil(index)) - x(Math.floor(index))) * (index - Math.floor(index)) : x(index);
  const { mask, tracking, histogram } = model;
  const traces = signals(props);
  const vertical = (i: number) => i < 4 ? settings.channels[i] : mathVerticals?.[i - 4];
  const area = histogram?.area;
  const trace = area && traces[area.source];
  const axis = area && vertical(area.source);
  const boundary = (seconds: number) => trace && roll ?
    100 * (seconds + trace.zero * trace.step) / settings.secondsPerDiv : trace ? x(seconds / trace.step + trace.zero) : 0;
  const scale = mask && vertical(mask.source);
  const hits = model.tool === "Search" && props.scope?.mode === "stop" ? find(traces[model.search.source], model.search) : [];
  const selected = hits[Math.min(model.hit, hits.length - 1)];
  const curve = (data: number[], channel: Vertical) => path(data.length, x, i => row(data[i], channel));
  return {
    search: selected && {
      hits: hits.map(hit => screenX(hit.index)), at: screenX(selected.index),
      start: selected.start !== undefined ? screenX(selected.start) : undefined,
    },
    mask: mask && scale && traces[mask.source]?.values.length === mask.reference.values.length ? {
      low: curve(mask.band.low, scale), high: curve(mask.band.high, scale),
      failure: model.showFailure && mask.failure ? curve(mask.failure.values, scale) : undefined,
    } : undefined,
    histogram: area && trace && axis && model.tool === "Histogram" ? {
      x: boundary(area.left), y: row(area.high, axis),
      width: Math.abs(boundary(area.right) - boundary(area.left)),
      height: Math.abs(row(area.low, axis) - row(area.high, axis)),
    } : undefined,
    cursors: tracking.cursors.flatMap((cursor, i) => {
      const hit = track(traces[cursor.source], tracking.axis, cursor);
      const channel = vertical(cursor.source);
      if (!hit || !channel) { return []; }
      return [{ index: i, x: screenX(hit.index), y: row(hit.value, channel) }];
    }),
  };
}
