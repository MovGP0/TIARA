import { scope_analysis_command, scope_analysis_panel, scope_analysis_sources } from "../../wasm.ts";
import { names } from "./measurements.ts";
import { Rsx } from "../Rsx";
import { useEffect, useRef, useSyncExternalStore } from "react";
import type { ScopeControl, ScopeSettings, Vertical } from "../scopeTypes";
import { useScopeSession } from "../scopeSession";
import { useUnit } from "../DeviceContext";
import { path } from "../scopeView";
import { tools, results, signals, Session, type Input } from "./session";
import { track } from "./tracking";
import { find } from "./search";

import "./analysis.css";

const sessions = new WeakMap<object, Session>();

function useAnalysis(selected = 0)
{
  const owner = useScopeSession();
  let model = sessions.get(owner);
  if (!model)
  {
    model = new Session(selected);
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
  const enabled = scope_analysis_sources(model);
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

  const panel: Panel = JSON.parse(scope_analysis_panel(model, props, traces, rows, names, stamp));
  function dispatch(command: object, bank?: number)
  {
    let next: ScopeSettings | undefined;
    model.update(() => {
      next = scope_analysis_command(model, props, traces, stamp, bank, JSON.stringify(command));
    });
    if (next) props.change(next);
  }
  return <Rsx view="ScopeAnalysis" snapshot={{ tools, tool: model.tool }} slots={{ panel: mount(panel, dispatch) }}
    send={dispatch} />;
}

interface Panel {
  view: "AnalysisMeasurements" | "AnalysisThresholds" | "AnalysisMonitor" | "AnalysisTracking" |
    "AnalysisSearch" | "AnalysisMask" | "AnalysisHistogram" | "AnalysisSource" | "AnalysisEntry";
  snapshot: object;
  source?: number;
  field?: string;
  slots?: Record<string, Panel | (Panel | null)[] | null>;
}

function mount(panel: Panel, send: (command: object, bank?: number) => void, bank = panel.source, key = ""): React.ReactNode
{
  const slots = panel.slots && Object.fromEntries(Object.entries(panel.slots).map(([name, child]) =>
    [name, Array.isArray(child) ? child.map(item => item && mount(item, send, bank, item.field)) :
      child && mount(child, send, child.source ?? bank)]));
  return <Rsx key={panel.source ?? key} view={panel.view} snapshot={panel.snapshot} slots={slots}
    send={(command: object) => send(panel.field ? { ...command, field: panel.field } : command, bank)} />;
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
