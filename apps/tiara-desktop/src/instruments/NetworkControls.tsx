import { useState } from "react";
import { bounds, type Correction, type Network, type NetworkSettings, type NetworkControl, type Search, type Segment, type Standard } from "./networkTypes";
import { Rsx } from "./Rsx";
import { Dial } from "./controls/Dial";

interface Props {
  settings: NetworkSettings;
  change: (fields: Partial<NetworkSettings>) => Promise<void>;
  send: (action: NetworkControl) => Promise<void>;
  panel?: Network;
}

export function SegmentTable({ settings, change }: Props)
{
  const { startHz, stopHz, points } = settings;
  const [rows, setRows] = useState<Segment[]>(settings.segments?.length ? settings.segments : [{ startHz, stopHz, points, enabled: true }]);
  const edit = (index: number, patch: Partial<Segment>) => setRows(prev => prev.map((row, i) => index === i ? { ...row, ...patch } : row));
  const count = rows.reduce((n, r) => n + (r.enabled ? r.points : 0), 0);
  const add = () => setRows(prev =>
  {
    const last = prev[prev.length - 1];
    if (!last) { return [{ startHz, stopHz, points, enabled: true }]; }
    return [...prev, { startHz: last.stopHz * 1.1, stopHz: Math.min(4.5e9, last.stopHz * 2), points: last.points, enabled: true }];
  });
  const invalid = rows.some((r, i) => !(r.startHz > (i ? rows[i - 1].stopHz : 0) && r.stopHz > r.startHz &&
    r.stopHz <= 4.5e9 && Number.isInteger(r.points) && r.points >= 2 && r.points <= 1601));
  type BandCommand = "Add" | "Apply" | "Single" | { Remove: number } | { Enable: [number, boolean] }
    | { Start: [number, number] } | { Stop: [number, number] } | { Points: [number, number] };
  return <Rsx view="NetworkBands" snapshot={{ rows, invalid, count, single: !settings.segments?.length }}
    send={(c: BandCommand) => {
      if (c === "Add") return add();
      if (c === "Apply" || c === "Single") return change({ segments: c === "Apply" ? rows : [] });
      if ("Remove" in c) return setRows(prev => prev.filter((_, i) => i !== c.Remove));
      if ("Enable" in c) return edit(c.Enable[0], { enabled: c.Enable[1] });
      if ("Start" in c) return edit(c.Start[0], { startHz: c.Start[1] });
      if ("Stop" in c) return edit(c.Stop[0], { stopHz: c.Stop[1] });
      edit(c.Points[0], { points: c.Points[1] });
    }} />;
}

export function MarkerControls({ panel, settings, change, send }: Props)
{
  const { startHz, stopHz, points } = bounds(settings);
  const [marker, select] = useState(0);
  const [query, set] = useState<Search>({ direction: "all", startHz, stopHz, slope: "either", targetDb: null, tracking: false });
  const selected = panel?.markers?.[marker];
  const fixed = typeof selected === "object" && "fixed" in selected;
  const tracking = typeof selected === "object" && "tracking" in selected;
  const find = (direction: Search["direction"]) => send({ searchMarker: { marker, search: { ...query, direction } } });
  type MarkerCommand = { Select: string } | { Reference: string } | { Fix: boolean }
    | { From: number } | { To: number } | { Search: "peak" | "target" } | { Track: boolean }
    | { Target: number } | { Slope: Search["slope"] } | { Find: Search["direction"] };
  return <Rsx view="NetworkMarkers" snapshot={{ marker: String(marker), reference: String(settings.referenceMarker ?? ""),
    mode: fixed ? "fixed" : tracking ? "tracking" : "normal", available: !!panel?.trace?.markers[marker], trace: !!panel?.trace, query }}
    send={(c: MarkerCommand) => {
      if ("Select" in c) return select(Number(c.Select));
      if ("Reference" in c) return change({ referenceMarker: c.Reference === "" ? null : Number(c.Reference) });
      if ("Fix" in c) return send({ fixMarker: { marker, fixed: c.Fix } });
      if ("Find" in c) return find(c.Find);
      const patch = "From" in c ? { startHz: c.From } : "To" in c ? { stopHz: c.To }
        : "Search" in c ? { targetDb: c.Search === "peak" ? null : -3 } : "Track" in c ? { tracking: c.Track }
        : "Target" in c ? { targetDb: c.Target } : { slope: c.Slope };
      set(old => ({ ...old, ...patch }));
    }} slots={{ dial: <Dial label={"Marker " + (marker + 1)} key={marker} unit="Hz" min={0} max={4.5e9}
      coarse={(stopHz - startHz) / 10} fine={(stopHz - startHz) / points} value={settings.markersHz[marker]}
      onChange={hz => change({ markersHz: marker === 0 ? [hz, settings.markersHz[1]] : [settings.markersHz[0], hz] })} /> }} />;
}

export function CalibrationControls({ panel, settings, change, send }: Props)
{
  type CalibrationCommand = "Fixture" | { Collect: [number, Standard] } | { Apply: Correction | null };
  return <Rsx view="NetworkCalibration" snapshot={{ fixture: !!settings.fixture, parameter: settings.parameter,
    active: panel?.calibration?.active, standards: panel?.calibration?.standards ?? [[], []] }}
    send={(c: CalibrationCommand) => {
      if (c === "Fixture") return change({ fixture: !settings.fixture });
      if ("Apply" in c) return send({ apply: c.Apply });
      const [port, standard] = c.Collect;
      return send({ collect: { port, standard } });
    }} />;
}

export type MemoryView = "data" | "memory" | "both";
export function TraceControls({ panel, send, view, setView }: Props & { view: MemoryView; setView: (view: MemoryView) => void })
{
  const { extensions, memory, math } = panel?.processing ?? {
    extensions: [{ enabled: false, delaySeconds: 0, lossDb: 0 }, { enabled: false, delaySeconds: 0, lossDb: 0 }],
    memory: null, math: "off",
  };
  type TraceCommand = "Store" | { Show: MemoryView } | { Math: import("./networkTypes").TraceMath }
    | { Enable: [number, boolean] } | { Delay: [number, number] } | { Loss: [number, number] };
  return <Rsx view="NetworkTraceControls" snapshot={{ store: !!panel?.trace && math === "off", memory: !!memory,
    view: memory ? view : "data", math, extensions: extensions.map(port => ({ enabled: port.enabled,
      delay: Number((port.delaySeconds * 1e9).toPrecision(12)), loss: port.lossDb })) }}
    send={(c: TraceCommand) => {
      if (c === "Store") return send("storeMemory");
      if ("Show" in c) return setView(c.Show);
      if ("Math" in c) return send({ traceMath: c.Math });
      const [i] = "Enable" in c ? c.Enable : "Delay" in c ? c.Delay : c.Loss;
      const patch = "Enable" in c ? { enabled: c.Enable[1] } : "Delay" in c ? { delaySeconds: c.Delay[1] * 1e-9 } : { lossDb: c.Loss[1] };
      const port = { ...extensions[i], ...patch };
      return send({ extensions: i ? [extensions[0], port] : [port, extensions[1]] });
    }} />;
}
