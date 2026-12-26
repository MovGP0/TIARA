import { useState } from "react";
import { bounds, type Correction, type Network, type NetworkSettings, type NetworkControl, type Search, type Segment, type Standard } from "./networkTypes";
import { PanelKey } from "./controls/PanelControls";
import { Dial } from "./controls/Dial";

interface Props {
  settings: NetworkSettings;
  change: (fields: Partial<NetworkSettings>) => Promise<void>;
  send: (action: NetworkControl) => Promise<void>;
  panel?: Network;
}

function NumberEntry({ label, value, edit, min, max }: { label: string; value: number; edit: (n: number) => void; min?: number; max?: number })
{
  return <label>{label}<input type="number" step="any" min={min} max={max} key={value} defaultValue={value}
    onKeyDown={e => { if (e.key === "Enter") { e.currentTarget.blur(); } }}
    onBlur={e =>
    {
      const n = e.target.valueAsNumber;
      if (e.target.validity.valid && Number.isFinite(n)) { edit(n); }
      else { e.target.value = String(value); }
    }} /></label>;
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
  return <>
    <div className="network-rows">
      {rows.map((row, index) => <div key={index} role="group" aria-label={"Segment " + (index + 1)}>
        <div className="bench-pair">
          <label><input type="checkbox" checked={row.enabled} onChange={event => edit(index, { enabled: event.target.checked })} /> Band {index + 1}</label>
          <PanelKey onPress={() => setRows(rows.filter((_, i) => i !== index))}>Remove</PanelKey>
          <NumberEntry label="Start Hz" value={row.startHz} edit={startHz => edit(index, { startHz })} />
          <NumberEntry label="Stop Hz" value={row.stopHz} edit={stopHz => edit(index, { stopHz })} />
        </div>
        <NumberEntry label="Points" value={row.points} edit={points => edit(index, { points })} />
      </div>)}
    </div>
    <small>{rows.length} / 32 bands · {count} / 1601 points</small>
    {invalid && <small role="alert">Use ordered, separate bands up to 4.5 GHz with 2–1601 points each.</small>}
    <div className="bench-pair">
      <PanelKey disabled={rows.length >= 32} onPress={add}>Add band</PanelKey>
      <PanelKey disabled={invalid || !count || count > 1601} onPress={() => change({ segments: rows })}>Apply bands</PanelKey>
    </div>
    <PanelKey disabled={!settings.segments?.length} onPress={() => change({ segments: [] })}>Use single span</PanelKey>
  </>;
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
  return <>
    <div className="bench-pair">
      <label>Active<select value={marker} onChange={event => select(Number(event.target.value))}>
        <option value="0">M1</option><option value="1">M2</option>
      </select></label>
      <label>Delta ref<select value={settings.referenceMarker ?? ""} onChange={event =>
        change({ referenceMarker: event.target.value === "" ? null : Number(event.target.value) })}>
        <option value="">Off</option><option value="0">M1</option><option value="1">M2</option>
      </select></label>
    </div>
    <Dial label={"Marker " + (marker + 1)} key={marker} unit="Hz" min={0} max={4.5e9}
      coarse={(stopHz - startHz) / 10} fine={(stopHz - startHz) / points} value={settings.markersHz[marker]}
      onChange={hz => change({ markersHz: marker === 0 ? [hz, settings.markersHz[1]] : [settings.markersHz[0], hz] })} />
    <div className="bench-pair">
      <PanelKey pressed={fixed} disabled={!panel?.trace?.markers[marker]}
        onPress={() => send({ fixMarker: { marker, fixed: !fixed } })}>Fixed</PanelKey>
      <PanelKey pressed={tracking} disabled={!tracking}
        onPress={() => send({ fixMarker: { marker, fixed: false } })}>Stop track</PanelKey>
      <NumberEntry label="From Hz" value={query.startHz} edit={startHz => set(old => ({ ...old, startHz }))} />
      <NumberEntry label="To Hz" value={query.stopHz} edit={stopHz => set(old => ({ ...old, stopHz }))} />
      <label>Search<select value={query.targetDb == null ? "peak" : "target"}
        onChange={event => set({ ...query, targetDb: event.target.value === "peak" ? null : -3 })}>
        <option value="peak">Peak dB</option><option value="target">Target dB</option>
      </select></label>
      <label><input type="checkbox" checked={query.tracking} onChange={event => set({ ...query, tracking: event.target.checked })} /> Track</label>
      {query.targetDb != null && <>
        <NumberEntry label="Target dB" value={query.targetDb} edit={targetDb => set(old => ({ ...old, targetDb }))} />
        <label>Slope<select value={query.slope} onChange={event => set({ ...query, slope: event.target.value as Search["slope"] })}>
          <option value="either">Either</option><option value="rising">Rising</option><option value="falling">Falling</option>
        </select></label>
      </>}
    </div>
    <div className="network-search">
      <PanelKey disabled={!panel?.trace} onPress={() => find("left")}>Left</PanelKey>
      <PanelKey disabled={!panel?.trace} onPress={() => find("all")}>Find</PanelKey>
      <PanelKey disabled={!panel?.trace} onPress={() => find("right")}>Right</PanelKey>
    </div>
  </>;
}

export function CalibrationControls({ panel, settings, change, send }: Props)
{
  const active = panel?.calibration?.active;
  const methods: Correction[] = ["osl1", "osl2", "solt"];
  const standards: Standard[] = ["open", "short", "load", "through"];
  return <>
    <PanelKey disabled={settings.parameter === "transfer"} pressed={!!settings.fixture}
      onPress={() => change({ fixture: !settings.fixture })}>Simulate fixture</PanelKey>
    {settings.parameter === "transfer" ? <small>Select an S-parameter for calibration.</small> : <>
      <small>Matched receiver with source mismatch, leakage, directivity and tracking errors.</small>
      <div className="bench-pair">
        {[0, 1].map(port => <div className="network-kit" key={port} role="group" aria-label={"Standards port " + (port + 1)}>
          <b>Port {port + 1}</b>
          {standards.map(standard => <PanelKey key={standard} pressed={panel?.calibration?.standards[port].includes(standard) ?? false}
            disabled={!settings.fixture} onPress={() => send({ collect: { port, standard } })}>
            {standard === "through" ? port ? "Thru 2→1" : "Thru 1→2" : standard[0].toUpperCase() + standard.slice(1)}
          </PanelKey>)}
        </div>)}
      </div>
      <div className="network-search">
        {methods.map((method, i) => <PanelKey key={method} pressed={method === active} disabled={!settings.fixture ||
          (i === 0 && settings.parameter !== "s11") || (i === 1 && settings.parameter !== "s22")}
          onPress={() => send({ apply: method === active ? null : method })}>{method.toUpperCase()}</PanelKey>)}
      </div>
      <small>Collect the standards, apply a correction and sweep again. Press an active correction to remove it.</small>
    </>}
  </>;
}

export type MemoryView = "data" | "memory" | "both";
export function TraceControls({ panel, send, view, setView }: Props & { view: MemoryView; setView: (view: MemoryView) => void })
{
  const { extensions, memory, math } = panel?.processing ?? {
    extensions: [{ enabled: false, delaySeconds: 0, lossDb: 0 }, { enabled: false, delaySeconds: 0, lossDb: 0 }],
    memory: null, math: "off",
  };
  return <>
    <PanelKey disabled={!panel?.trace || math !== "off"} onPress={() => send("storeMemory")}>Store data in memory</PanelKey>
    <div className="bench-pair">
      <label>Show trace<select disabled={!memory} value={memory ? view : "data"}
        onChange={event => setView(event.target.value as MemoryView)}>
        <option value="data">Data</option><option value="memory">Memory</option><option value="both">Both</option>
      </select></label>
      <label>Data math<select disabled={!memory} value={math}
        onChange={event => send({ traceMath: event.target.value as import("./networkTypes").TraceMath })}>
        <option value="off">Off</option><option value="sum">D + M</option><option value="difference">D − M</option>
        <option value="product">D × M</option><option value="ratio">D / M</option>
      </select></label>
    </div>
    {extensions.map((port, i) =>
    {
      const edit = (patch: Partial<typeof port>) => send({ extensions: i ?
        [extensions[0], { ...port, ...patch }] : [{ ...port, ...patch }, extensions[1]] });
      return <div key={i} role="group" aria-label={"Extension " + (i + 1)}>
        <label><input type="checkbox" checked={port.enabled} onChange={event => edit({ enabled: event.target.checked })} />
          Extend port {i + 1}</label>
        <div className="bench-pair">
          <NumberEntry label="Delay ns" value={Number((port.delaySeconds * 1e9).toPrecision(12))}
            min={-1e9} max={1e9} edit={ns => edit({ delaySeconds: ns * 1e-9 })} />
          <NumberEntry label="Loss dB" value={port.lossDb} min={-300} max={300} edit={lossDb => edit({ lossDb })} />
        </div>
      </div>;
    })}
    <small>Positive values remove delay and loss. A reflection crosses its port twice.</small>
  </>;
}
